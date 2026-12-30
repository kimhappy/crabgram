use core::f32::consts::TAU;

use crate::anagram::SAMPLE_RATE;

/// In -0.5..0.5, the same for the same `frame`.
#[must_use]
pub const fn noise(frame: usize) -> f32 {
    let mut state = (frame as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);

    state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^= state >> 31;

    (state >> 40) as f32 / (1_u64 << 24) as f32 - 0.5
}

#[must_use]
pub fn sine(hertz: f32, frame: usize) -> f32 {
    (TAU * hertz * frame as f32 / SAMPLE_RATE as f32).sin()
}

/// Loud, then silent, twice a second.
#[must_use]
pub fn swell(hertz: f32, frame: usize) -> f32 {
    let frame = frame % SAMPLE_RATE as usize;
    let level = 0.5 + 0.5 * sine(2.0, frame + SAMPLE_RATE as usize / 8);

    level * (0.4 * sine(hertz, frame) + 0.1 * noise(frame))
}

pub(super) fn largest(values: impl Iterator<Item = f32>) -> f32 {
    values.fold(0.0, |largest, value| {
        if value > largest || value.is_nan() {
            value
        } else {
            largest
        }
    })
}

/// NaN when a sample is.
#[must_use]
pub fn peak(samples: &[f32]) -> f32 {
    largest(samples.iter().map(|sample| sample.abs()))
}

/// NaN when there are no samples.
#[must_use]
pub fn rms_db(samples: &[f32]) -> f32 {
    10.0 * (samples.iter().map(|it| it * it).sum::<f32>() / samples.len() as f32).log10()
}

/// NaN when a sample is.
#[must_use]
pub fn largest_step(samples: &[f32]) -> f32 {
    largest(
        samples
            .array_windows()
            .map(|[before, after]| (after - before).abs()),
    )
}

/// The largest second difference, which finds a corner in a gain; NaN when a sample is.
#[must_use]
pub fn largest_bend(samples: &[f32]) -> f32 {
    largest(
        samples
            .array_windows()
            .map(|[before, here, after]| (before - 2.0 * here + after).abs()),
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn noise_is_the_same_every_time_and_centered() {
        let samples: Vec<f32> = (0..10_000).map(noise).collect();
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;

        assert!(samples.iter().all(|it| (-0.5..0.5).contains(it)));
        assert!(mean.abs() < 0.01, "{mean}");
        assert!((0..100).map(noise).eq(samples[..100].iter().copied()));
        assert!(largest_step(&samples) > 0.9);
    }

    #[rstest]
    fn a_sine_measures_as_one() {
        let samples: Vec<f32> = (0..4800).map(|frame| sine(1000.0, frame)).collect();

        assert!((peak(&samples) - 1.0).abs() < 1.0e-6);
        assert!((rms_db(&samples) + 3.01).abs() < 0.01);
        assert!((largest_step(&samples) - 0.1308).abs() < 0.001);
        assert!((largest_bend(&samples) - 0.0171).abs() < 0.001);
    }

    #[rstest]
    fn a_swell_is_loud_then_silent_twice_a_second() {
        let level = |start: usize| {
            let samples: Vec<f32> = (start..start + 600).map(|it| swell(100.0, it)).collect();

            peak(&samples)
        };

        assert!([0, 24_000, 48_000].into_iter().all(|it| level(it) > 0.35));
        assert!([11_700, 35_700].into_iter().all(|it| level(it) < 0.01));
        assert!(
            (0..100).all(|it| swell(100.0, it).to_bits() == swell(100.0, 48_000 + it).to_bits())
        );
    }

    #[rstest]
    #[case::none(&[], 0.0, 0.0)]
    #[case::one(&[-0.5], 0.5, 0.0)]
    #[case::two(&[-0.5, 0.25], 0.5, 0.75)]
    fn short_signals_measure(#[case] samples: &[f32], #[case] top: f32, #[case] step: f32) {
        assert_eq!((peak(samples), largest_step(samples)), (top, step));
        assert_eq!(largest_bend(samples), 0.0);
    }

    #[rstest]
    #[case::first(&[f32::NAN, 0.5, 0.25, 0.5])]
    #[case::last(&[0.5, 0.25, 0.5, f32::NAN])]
    fn a_nan_sample_makes_every_measure_nan(#[case] samples: &[f32]) {
        assert!(
            [peak, rms_db, largest_step, largest_bend]
                .iter()
                .all(|measure| measure(samples).is_nan())
        );
    }

    #[rstest]
    fn a_corner_bends_and_a_line_does_not() {
        assert_eq!(largest_bend(&[0.0, 0.25, 0.5, 0.75]), 0.0);
        assert_eq!(largest_bend(&[0.0, 0.25, 0.5, 0.5]), 0.25);
    }
}
