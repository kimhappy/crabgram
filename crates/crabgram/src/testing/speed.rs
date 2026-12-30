use core::{fmt, hint::black_box};
use std::time::{Duration, Instant};

use super::{Block, Rig};
use crate::{
    Plugin,
    anagram::{FRAMES, SAMPLE_RATE},
};

/// In microseconds. Collecting no times panics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    pub mean: f64,
    pub median: f64,
    pub p99: f64,
    pub p999: f64,
    pub max: f64,
}

impl Speed {
    pub const WARMUP: usize = 2_000;
    pub const BLOCKS: usize = 30_000;

    /// The length of a block, in microseconds.
    pub const BUDGET: f64 = FRAMES as f64 / SAMPLE_RATE * 1.0e6;
}

impl FromIterator<Duration> for Speed {
    fn from_iter<I: IntoIterator<Item = Duration>>(times: I) -> Self {
        let mut times: Vec<f64> = times
            .into_iter()
            .map(|time| time.as_secs_f64() * 1.0e6)
            .collect();

        assert!(!times.is_empty(), "no block was timed");
        times.sort_by(f64::total_cmp);

        let at = |per_mille: usize| times[(times.len() - 1) * per_mille / 1000];

        Self {
            mean: times.iter().sum::<f64>() / times.len() as f64,
            median: at(500),
            p99: at(990),
            p999: at(999),
            max: at(1000),
        }
    }
}

impl fmt::Display for Speed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            mean,
            median,
            p99,
            p999,
            max,
        } = self;

        write!(
            formatter,
            "us per {FRAMES}-frame block: mean {mean:.2} median {median:.2} p99 {p99:.2} p99.9 {p999:.2} \
             max {max:.2} ({:.1} % of {:.0} us)",
            100.0 * median / Self::BUDGET,
            Self::BUDGET
        )
    }
}

impl<P: Plugin> Rig<P>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    /// Leaves out the time to make each block. Measure a release build.
    #[track_caller]
    pub fn time(&mut self, blocks: impl IntoIterator<Item = Block<P>>) -> Vec<Duration> {
        let blocks = blocks.into_iter();
        let mut times = Vec::with_capacity(blocks.size_hint().0);

        for block in blocks {
            let block = black_box(block);
            let start = Instant::now();
            let output = black_box(self.process(block));

            times.push(start.elapsed());
            drop(output);
        }

        times
    }

    #[track_caller]
    pub fn speed(&mut self, block: impl Fn(usize) -> Block<P>) -> Speed {
        self.time((0..Speed::WARMUP + Speed::BLOCKS).map(block))
            .into_iter()
            .skip(Speed::WARMUP)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use rstest::rstest;

    use super::Speed;

    #[rstest]
    fn a_speed_ranks_the_times_in_any_order() {
        let speed: Speed = (0..=1000).rev().map(Duration::from_millis).collect();
        let milliseconds = |it: f64| (it / 1000.0).round();

        assert_eq!(
            Speed {
                mean: milliseconds(speed.mean),
                median: milliseconds(speed.median),
                p99: milliseconds(speed.p99),
                p999: milliseconds(speed.p999),
                max: milliseconds(speed.max),
            },
            Speed {
                mean: 500.0,
                median: 500.0,
                p99: 990.0,
                p999: 999.0,
                max: 1000.0
            }
        );
    }

    #[rstest]
    fn a_speed_shows_its_share_of_a_block() {
        let speed = Speed {
            mean: 35.0,
            median: 33.333,
            p99: 40.0,
            p999: 50.0,
            max: 60.0,
        };

        assert_eq!(
            speed.to_string(),
            "us per 16-frame block: mean 35.00 median 33.33 p99 40.00 p99.9 50.00 max 60.00 (10.0 % of 333 us)"
        );
    }
}
