use core::{fmt, hint::black_box};
use std::time::Instant;

use super::{Block, Rig};
use crate::{
    Plugin,
    anagram::{FRAMES, SAMPLE_RATE},
};

const BUDGET: f64 = FRAMES as f64 / SAMPLE_RATE * 1.0e6;

/// How long a block takes, in microseconds, as [`Rig::speed`] measures it.
///
/// It displays as one line, with the median as a share of the time a block lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    /// Half of the blocks take at most this.
    pub median: f64,
    /// 99 % of the blocks take at most this.
    pub p99: f64,
    /// 99.9 % of the blocks take at most this.
    pub p999: f64,
    /// The slowest block.
    pub max: f64,
}

impl Speed {
    /// How many blocks run before the timed ones.
    pub const WARMUP: usize = 2_000;
    /// How many blocks are timed.
    pub const BLOCKS: usize = 30_000;

    fn of(mut times: Vec<f64>) -> Self {
        times.sort_by(f64::total_cmp);

        let at = |per_mille: usize| times[(times.len() - 1) * per_mille / 1000];

        Self {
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
            median,
            p99,
            p999,
            max,
        } = self;

        write!(
            formatter,
            "us per {FRAMES}-frame block: median {median:.2} p99 {p99:.2} p99.9 {p999:.2} \
             max {max:.2} ({:.1} % of {BUDGET:.0} us)",
            100.0 * median / BUDGET
        )
    }
}

impl<P: Plugin> Rig<P>
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
{
    /// Times [`process`](Self::process) on [`Speed::BLOCKS`] blocks after [`Speed::WARMUP`] others.
    /// `block` makes each from its index, outside the measured time.
    ///
    /// Measure a release build.
    pub fn speed(&mut self, block: impl Fn(usize) -> Block<P>) -> Speed {
        let mut time = |index| {
            let block = black_box(block(index));
            let start = Instant::now();
            let output = black_box(self.process(block));
            let elapsed = start.elapsed();

            drop(output);
            elapsed.as_secs_f64() * 1.0e6
        };

        (0..Speed::WARMUP).for_each(|index| {
            time(index);
        });

        Speed::of(
            (Speed::WARMUP..Speed::WARMUP + Speed::BLOCKS)
                .map(time)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::Speed;

    #[rstest]
    fn a_speed_ranks_the_times_in_any_order() {
        let speed = Speed::of((0..=1000).rev().map(f64::from).collect());

        assert_eq!(
            speed,
            Speed {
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
            median: 33.333,
            p99: 40.0,
            p999: 50.0,
            max: 60.0,
        };

        assert_eq!(
            speed.to_string(),
            "us per 16-frame block: median 33.33 p99 40.00 p99.9 50.00 max 60.00 (10.0 % of 333 us)"
        );
    }
}
