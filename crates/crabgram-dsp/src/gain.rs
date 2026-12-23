//! Linear gains.

/// The linear gain of `decibels`.
#[must_use]
pub fn amplitude(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / 20.0)
}

/// How far a crossfade is at `share` of its length, both from 0 to 1.
///
/// It starts and ends at rest, without slope or curvature, so neither end is heard.
#[must_use]
pub fn smooth_step(share: f32) -> f32 {
    share * share * share * (10.0 + share * (6.0 * share - 15.0))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::unity(0.0, 1.0)]
    #[case::ten_times(20.0, 10.0)]
    #[case::a_tenth(-20.0, 0.1)]
    #[case::silence(f32::NEG_INFINITY, 0.0)]
    fn an_amplitude_is_linear(#[case] decibels: f32, #[case] gain: f32) {
        assert!((amplitude(decibels) - gain).abs() < 1.0e-6);
    }

    #[rstest]
    fn a_smooth_step_runs_from_zero_to_one_and_mirrors_itself() {
        assert_eq!([0.0, 0.5, 1.0].map(smooth_step), [0.0, 0.5, 1.0]);

        for share in (0_u8..=100).map(|it| f32::from(it) / 100.0) {
            assert!((smooth_step(share) + smooth_step(1.0 - share) - 1.0).abs() < 1.0e-5);
        }
    }
}
