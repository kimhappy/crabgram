//! Lengths in frames.

use core::num::NonZero;

/// The frames that `seconds` last at `sample_rate`, one at least.
#[must_use]
pub const fn frames(seconds: f64, sample_rate: f64) -> NonZero<usize> {
    one_at_least((seconds * sample_rate).round() as usize)
}

/// `frames`, one at least.
#[must_use]
pub const fn one_at_least(frames: usize) -> NonZero<usize> {
    match NonZero::new(frames) {
        Some(frames) => frames,
        None => NonZero::<usize>::MIN,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(0.003, 144)]
    #[case(0.000_03, 1)]
    #[case(0.0, 1)]
    fn a_length_rounds_to_frames_one_at_least(#[case] seconds: f64, #[case] length: usize) {
        assert_eq!(frames(seconds, 48_000.0).get(), length);
    }

    #[rstest]
    #[case(0, 1)]
    #[case(1, 1)]
    #[case(7, 7)]
    fn no_frames_become_one(#[case] length: usize, #[case] expected: usize) {
        assert_eq!(one_at_least(length).get(), expected);
    }
}
