use std::{
    io, iter,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
    vec,
};

use super::{AudioError, Caps, Dir, Engine, EngineStatus, Io, PerDir, Pick, device_names};
use crate::plugin::{Host, Shelf};

enum Request {
    Start {
        seq: u64,
        io: Io,
        reread: PerDir<bool>,
    },
    List,
}

pub enum Reply {
    Fitted {
        seq: u64,
        caps: PerDir<Caps>,
        io: Io,
    },
    Started {
        seq: u64,
        result: Result<EngineStatus, AudioError>,
    },
    Listed(PerDir<Vec<String>>),
}

pub struct Audio {
    requests: Sender<Request>,
    replies: Receiver<Reply>,
    received: Vec<Reply>,
    sent: u64,
    answered: u64,
    thread: Option<JoinHandle<()>>,
}

impl Audio {
    pub fn spawn(host: Arc<Host>, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::serving(wake, move |inbox, outbox| serve(&host, inbox, outbox))
    }

    fn serving<W: Fn() + Send + 'static>(
        wake: W,
        serve: impl FnOnce(&Receiver<Request>, &Outbox<W>) + Send + 'static,
    ) -> io::Result<Self> {
        let (requests, inbox) = mpsc::channel();
        let (outbox, replies) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("audio control".to_owned())
            .spawn(move || {
                let outbox = Outbox {
                    replies: outbox,
                    wake,
                };

                serve(&inbox, &outbox);
                (outbox.wake)();
            })?;

        Ok(Self {
            requests,
            replies,
            received: Vec::new(),
            sent: 0,
            answered: 0,
            thread: Some(thread),
        })
    }

    fn send(&self, request: Request) {
        self.requests.send(request).ok();
    }

    pub fn start(&mut self, io: Io, reread: PerDir<bool>) {
        self.sent += 1;
        self.send(Request::Start {
            seq: self.sent,
            io,
            reread,
        });
    }

    pub fn list(&self) {
        self.send(Request::List);
    }

    #[must_use]
    pub const fn is_busy(&self) -> bool {
        self.sent != self.answered
    }

    pub fn replies(&mut self) -> vec::Drain<'_, Reply> {
        let replies = &mut self.received;
        let stopped = loop {
            match self.replies.try_recv() {
                Ok(reply) => replies.push(reply),
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };

        self.answered = replies
            .iter()
            .filter_map(|it| match it {
                Reply::Started { seq, .. } => Some(*seq),
                Reply::Fitted { .. } | Reply::Listed(_) => None,
            })
            .fold(self.answered, u64::max);
        replies.retain(|it| match it {
            Reply::Fitted { seq, .. } | Reply::Started { seq, .. } => *seq == self.sent,
            Reply::Listed(_) => true,
        });

        if stopped && self.sent != self.answered {
            self.answered = self.sent;
            replies.push(Reply::Started {
                seq: self.sent,
                result: Err(AudioError::ThreadStopped),
            });
        }

        replies.drain(..)
    }
}

impl Drop for Audio {
    /// The replies close first, so that a queued start never plays.
    fn drop(&mut self) {
        self.replies = mpsc::channel().1;
        self.requests = mpsc::channel().0;

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

#[derive(Default)]
struct Known(PerDir<Option<(Pick, Caps)>>);

impl Known {
    fn read(&mut self, dir: Dir, pick: &Pick, again: bool, probe: impl FnOnce() -> Caps) -> &Caps {
        let known = &mut self.0[dir];

        if again
            || known
                .as_ref()
                .is_none_or(|(read, caps)| read != pick || caps.is_empty())
        {
            *known = None;
        }

        &known.get_or_insert_with(|| (pick.clone(), probe())).1
    }

    fn listed(&self) -> PerDir<Vec<String>> {
        PerDir::from_fn(|dir| {
            let mut names = device_names(dir);

            if let Some((Pick::Device(name), _)) = &self.0[dir]
                && !names.contains(name)
            {
                names.push(name.clone());
            }

            names
        })
    }
}

struct Outbox<W> {
    replies: Sender<Reply>,
    wake: W,
}

impl<W: Fn()> Outbox<W> {
    fn send(&self, reply: Reply) -> bool {
        let sent = self.replies.send(reply).is_ok();

        if sent {
            (self.wake)();
        }

        sent
    }
}

fn serve(host: &Host, requests: &Receiver<Request>, replies: &Outbox<impl Fn()>) {
    // Dropped after the engine, so that the instance cleans up on this thread.
    let shelf = Shelf::default();
    let mut engine = None;
    let mut known = Known::default();

    while let Ok(first) = requests.recv() {
        let (list, start) = iter::once(first).chain(requests.try_iter()).fold(
            (false, None::<(u64, Io, PerDir<bool>)>),
            |(list, start), request| match request {
                Request::Start { seq, io, reread } => {
                    let earlier = start.map_or_default(|(_, _, earlier)| earlier);

                    (
                        list,
                        Some((seq, io, PerDir::from_fn(|dir| reread[dir] || earlier[dir]))),
                    )
                }
                Request::List => (true, start),
            },
        );

        if let Some((seq, io, reread)) = start {
            drop(engine.take());

            let caps = PerDir::from_fn(|dir| {
                io.get(dir).map_or_default(|settings| {
                    let pick = settings.pick();

                    known
                        .read(dir, pick, reread[dir], || Caps::probe(dir, pick))
                        .clone()
                })
            });
            let io = io.fitted(&caps);
            let fitted = Reply::Fitted {
                seq,
                caps: caps.clone(),
                io: io.clone(),
            };

            if !replies.send(fitted) {
                return;
            }

            let result = Engine::start(host, &shelf, &io, &caps).map(|(started, status)| {
                engine = Some(started);
                status
            });

            if !replies.send(Reply::Started { seq, result }) {
                return;
            }
        }

        if list && !replies.send(Reply::Listed(known.listed())) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use rstest::rstest;

    use super::*;

    fn silent_io() -> Io {
        Io {
            input: None,
            output: super::super::Settings::unread(Pick::Default, 1),
        }
    }

    fn next_replies(audio: &mut Audio) -> Vec<Reply> {
        iter::repeat_with(|| {
            thread::yield_now();
            audio.replies().collect::<Vec<_>>()
        })
        .find(|replies| !replies.is_empty())
        .unwrap()
    }

    #[rstest]
    fn a_thread_that_stops_with_a_start_under_way_fails_each_start_once() {
        let mut audio = Audio::serving(|| (), |inbox, _| drop(inbox.recv())).unwrap();

        for _ in 0..2 {
            audio.start(silent_io(), PerDir::default());
            assert!(audio.is_busy());
            assert!(matches!(
                next_replies(&mut audio)[..],
                [Reply::Started {
                    result: Err(AudioError::ThreadStopped),
                    ..
                }]
            ));
            assert!(!audio.is_busy());
            assert_eq!(audio.replies().count(), 0);
        }
    }

    #[rstest]
    fn the_reply_to_a_start_sent_over_since_is_dropped() {
        let failed = |request| match request {
            Request::Start { seq, .. } => Reply::Started {
                seq,
                result: Err(AudioError::NoDefaultDevice { dir: Dir::Output }),
            },
            Request::List => Reply::Listed(PerDir::default()),
        };
        let mut audio = Audio::serving(
            || (),
            move |inbox, outbox| {
                let starts = [inbox.recv().unwrap(), inbox.recv().unwrap()];

                for request in starts.into_iter().chain(inbox.iter()) {
                    outbox.send(failed(request));
                }
            },
        )
        .unwrap();

        audio.start(silent_io(), PerDir::default());
        audio.start(silent_io(), PerDir::default());
        audio.list();

        let replies: Vec<_> = iter::repeat_with(|| next_replies(&mut audio))
            .flatten()
            .take(2)
            .collect();

        assert!(matches!(
            replies[..],
            [Reply::Started { seq: 2, .. }, Reply::Listed(_)]
        ));
        assert!(!audio.is_busy());
    }

    #[rstest]
    fn a_start_still_queued_when_the_window_closes_cannot_reply() {
        let (seen, sent) = mpsc::channel();
        let mut audio = Audio::serving(
            || (),
            move |inbox, outbox| {
                let queued = inbox.iter().count();

                seen.send((queued, outbox.send(Reply::Listed(PerDir::default()))))
                    .unwrap();
            },
        )
        .unwrap();

        audio.start(silent_io(), PerDir::default());
        drop(audio);

        assert_eq!(sent.recv(), Ok((1, false)));
    }

    #[rstest]
    fn a_device_is_read_again_only_when_another_was_read_or_a_retry_asks() {
        let reads = Cell::new(0);
        let probe = || {
            reads.set(reads.get() + 1);
            Caps::of_ranges(&[cpal::SupportedStreamConfigRange::new(
                2,
                48_000,
                48_000,
                cpal::SupportedBufferSize::Unknown,
                cpal::SampleFormat::F32,
            )])
        };
        let other = Pick::Device("other".to_owned());
        let mut known = Known::default();

        known.read(Dir::Input, &Pick::Default, false, probe);
        known.read(Dir::Input, &Pick::Default, false, probe);
        known.read(Dir::Output, &Pick::Default, false, probe);
        assert_eq!(reads.get(), 2);

        known.read(Dir::Output, &other, false, probe);
        known.read(Dir::Output, &other, false, probe);
        assert_eq!(reads.get(), 3);

        known.read(Dir::Output, &other, true, probe);
        assert_eq!(reads.get(), 4);
    }

    #[rstest]
    fn a_device_that_was_missing_is_read_again() {
        let mut known = Known::default();
        let mut read = false;

        known.read(Dir::Input, &Pick::Default, false, Caps::default);

        known.read(Dir::Input, &Pick::Default, false, || {
            read = true;
            Caps::default()
        });
        assert!(read);
    }
}
