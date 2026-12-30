use core::{any::type_name, array, ffi::c_void, mem, ops::Range, ptr};
use std::sync::Arc;

#[cfg(doc)]
use super::CountingAllocator;
use super::{
    Block,
    allocator::{counts_the_heap, heap_use},
    recorder::Recorder,
    signal::{largest, largest_bend, sine},
};
use crate::{
    Controls, Field, Plugin, Value,
    access::Stateful,
    anagram::{FRAMES, MIN_BPM, SAMPLE_RATE},
    lv2::{self, Handle, HostFeatures},
    port::Layout,
};

/// A requested change moves the control in the returned block.
pub struct Rig<P: Plugin>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    handle: Handle,
    flags: [f32; 2],
    controls: <P::Controls as Controls>::Values,
    bpm: f32,
    played: usize,
    checks_the_heap: bool,
    features: HostFeatures<Recorder<P>>,
}

impl<P: Plugin> Rig<P>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    const LAYOUT: Layout = Layout::of::<P>();

    #[must_use]
    #[allow(
        clippy::new_without_default,
        reason = "a rig instantiates a plugin, which `new` names better than `default`"
    )]
    pub fn new() -> Self {
        let features = HostFeatures::new(Arc::new(Recorder::new()));
        // SAFETY: the descriptor lives through the call, and the features outlive the instance.
        let handle = unsafe {
            lv2::instantiate::<P>(
                ptr::from_ref(&lv2::descriptor::<P>()),
                SAMPLE_RATE,
                c"".as_ptr(),
                features.list(),
            )
        };

        // SAFETY: the handle is live and not in use.
        unsafe { lv2::activate::<P>(handle) };

        Self {
            handle,
            flags: [0.0; 2],
            controls: P::Controls::default().to_ports(),
            bpm: MIN_BPM,
            played: 0,
            checks_the_heap: true,
            features,
        }
    }

    #[must_use]
    pub const fn without_heap_check(mut self) -> Self {
        self.checks_the_heap = false;
        self
    }

    pub fn reactivate(&mut self) {
        // SAFETY: the handle is live and not in use.
        unsafe { lv2::activate::<P>(self.handle) };
    }

    fn recorder(&self) -> &Recorder<P> {
        self.features.host()
    }

    #[must_use]
    pub fn state<A: Stateful, V>(&self, field: Field<P::Controls, A, V>) -> A::State {
        A::state_of(self.recorder().states[field.position()].get())
    }

    /// Panics when `run` touches the heap. Without [`CountingAllocator`] it panics too, unless the
    /// rig has [`Self::without_heap_check`].
    #[track_caller]
    #[allow(
        clippy::must_use_candidate,
        reason = "a test may run a block only to advance the plugin"
    )]
    pub fn process(&mut self, block: Block<P>) -> Block<P>
    where
        [(); P::CHANNELS]:,
    {
        self.run(block, FRAMES)
    }

    /// With `reset` set, what the device sends on a preset change.
    #[track_caller]
    #[allow(
        clippy::must_use_candidate,
        reason = "a test may run a block only to advance the plugin"
    )]
    pub fn process_empty(&mut self, block: Block<P>) -> Block<P>
    where
        [(); P::CHANNELS]:,
    {
        self.run(block, 0)
    }

    /// A requested change does not reach the next block.
    #[track_caller]
    pub fn play(&mut self, blocks: impl IntoIterator<Item = Block<P>>) -> [Vec<f32>; P::CHANNELS] {
        let mut output = array::from_fn(|_| Vec::new());

        for block in blocks {
            let played = self.process(block);

            output
                .iter_mut()
                .zip(&played.audio)
                .for_each(|(whole, channel): (&mut Vec<f32>, _)| whole.extend(channel));
        }

        output
    }

    /// Gives the first channel. `input` takes the frame, counted on from the last call, and only the
    /// first block raises a reset.
    ///
    /// # Panics
    ///
    /// When `frames` is not a whole number of blocks.
    #[track_caller]
    #[allow(
        clippy::must_use_candidate,
        reason = "a test may feed a rig only to advance the plugin"
    )]
    pub fn feed(
        &mut self,
        frames: usize,
        block: &Block<P>,
        input: impl Fn(usize) -> f32,
    ) -> Vec<f32>
    where
        P::Controls: Clone,
    {
        assert!(
            frames.is_multiple_of(FRAMES),
            "{frames} frames are not a whole number of blocks"
        );

        let start = self.played;
        let mut output = self.play((start..start + frames).step_by(FRAMES).map(|first| Block {
            audio: [array::from_fn(|frame| input(first + frame)); P::CHANNELS],
            reset: block.reset && first == start,
            ..block.clone()
        }));

        mem::take(&mut output[0])
    }

    #[track_caller]
    fn run(&mut self, mut block: Block<P>, frames: usize) -> Block<P>
    where
        [(); P::CHANNELS]:,
    {
        self.flags = [block.enabled.to_port(), block.reset.to_port()];
        self.take_inputs(&block.controls);
        self.bpm = block.bpm;
        self.connect(&mut block.audio);
        self.played += frames;

        let heap_use = heap_use(|| {
            // SAFETY: every port is connected to a live buffer of `FRAMES` samples or one value.
            unsafe { lv2::run::<P>(self.handle, frames as u32) };
        });

        if self.checks_the_heap {
            assert!(
                counts_the_heap(),
                "`Rig` needs `CountingAllocator` as the global allocator, or \
                 `Rig::without_heap_check`"
            );
            self.checks_the_heap = false;
        }
        assert!(
            heap_use.operations == 0,
            "`{}::run` {heap_use}",
            type_name::<P>()
        );

        self.features
            .host()
            .requests
            .iter()
            .zip(self.controls.as_mut())
            .for_each(|(request, value)| *value = request.take().unwrap_or(*value));
        block.controls = P::Controls::from_ports(&self.controls);
        block
    }

    fn take_inputs(&mut self, controls: &P::Controls) {
        P::Controls::CONTROLS
            .iter()
            .zip(controls.to_ports().as_ref())
            .zip(self.controls.as_mut())
            .filter(|((control, _), _)| !control.is_output())
            .for_each(|((_, new), port)| *port = *new);
    }

    fn connect(&mut self, audio: &mut [[f32; FRAMES]]) {
        let layout = Self::LAYOUT;
        let audio = audio
            .iter_mut()
            .map(|channel| channel.as_mut_ptr())
            .zip(0..)
            .flat_map(|(data, channel)| {
                [
                    (layout.audio_in(channel), data),
                    (layout.audio_out(channel), data),
                ]
            });
        let values = [layout.enabled(), layout.reset()]
            .into_iter()
            .chain((0..layout.controls()).map(|position| layout.control(position)))
            .zip(
                self.flags
                    .iter_mut()
                    .chain(self.controls.as_mut())
                    .map(ptr::from_mut),
            );
        let tempo = [(layout.tempo(), ptr::from_mut(&mut self.bpm))];

        audio.chain(values).chain(tempo).for_each(|(port, data)| {
            // SAFETY: the handle is live, and the buffer outlives the run that follows.
            unsafe { lv2::connect_port::<P>(self.handle, port, data.cast::<c_void>()) };
        });
    }
}

impl<P: Plugin> Rig<P>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    /// Needs steady output for [`Transition::STEADY`] blocks before `change`, and again from
    /// [`Transition::BLOCKS`] blocks after it.
    ///
    /// # Panics
    ///
    /// When `change` comes before block [`Transition::STEADY`].
    #[track_caller]
    pub fn transition(
        &mut self,
        level: f32,
        change: usize,
        block: impl Fn(usize) -> Block<P>,
    ) -> Transition {
        assert!(
            change >= Transition::STEADY,
            "a change at block {change} leaves no {} steady blocks before it",
            Transition::STEADY
        );

        let settled = change + Transition::BLOCKS;
        let output = &self.play((0..settled + Transition::STEADY).map(|index| Block {
            audio: [array::from_fn(|frame| level * sine(110.0, index * FRAMES + frame));
                P::CHANNELS],
            ..block(index)
        }))[0];
        let bend = |blocks: Range<usize>| {
            largest_bend(&output[blocks.start * FRAMES..blocks.end * FRAMES])
        };

        Transition {
            during: bend(change - 1..settled),
            steady: largest(
                [
                    bend(change - Transition::STEADY..change),
                    bend(settled..settled + Transition::STEADY),
                ]
                .into_iter(),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub during: f32,
    pub steady: f32,
}

impl Transition {
    pub const BLOCKS: usize = 400;
    pub const STEADY: usize = 100;

    /// Whether the change bends the output over twice as far as steady playing, or a sample is NaN.
    #[must_use]
    pub fn clicks(self) -> bool {
        self.during.is_nan() || self.steady.is_nan() || self.during > 2.0 * self.steady
    }
}

impl<P: Plugin> Drop for Rig<P>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    fn drop(&mut self) {
        // SAFETY: the handle is live and never used again.
        unsafe { lv2::cleanup::<P>(self.handle) };
    }
}
