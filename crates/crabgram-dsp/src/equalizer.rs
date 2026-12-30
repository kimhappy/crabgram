use core::{array, num::NonZero};

use crabgram::anagram::FRAMES;

use crate::{
    Samples,
    biquad::{Biquad, Design, Shape, Tuned},
    ramp::Ramp,
    time::one_at_least,
};

pub const BANDS: usize = 6;

pub const MAX_DB: f32 = 12.0;

const MAX_FILTER_DB: f64 = 20.0;

const REFERENCE_DB: f64 = 10.0;

const SHELF_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

const LAYOUT: [Design; BANDS] = [
    Design {
        shape: Shape::LowShelf,
        hertz: 125.0,
        q: SHELF_Q,
    },
    Design {
        shape: Shape::Peak,
        hertz: 250.0,
        q: 1.0,
    },
    Design {
        shape: Shape::Peak,
        hertz: 500.0,
        q: 1.0,
    },
    Design {
        shape: Shape::Peak,
        hertz: 1500.0,
        q: 1.0,
    },
    Design {
        shape: Shape::Peak,
        hertz: 3000.0,
        q: 1.0,
    },
    Design {
        shape: Shape::HighShelf,
        hertz: 6000.0,
        q: SHELF_Q,
    },
];

fn compensation() -> [[f64; BANDS]; BANDS] {
    let overlap = array::from_fn(|row| {
        let center = LAYOUT[row];

        array::from_fn(|column| {
            if center.shape == Shape::Peak {
                LAYOUT[column].response_db(REFERENCE_DB, center.hertz) / REFERENCE_DB
            } else {
                f64::from(u8::from(row == column))
            }
        })
    });

    invert(overlap)
}

fn invert<const N: usize>(mut matrix: [[f64; N]; N]) -> [[f64; N]; N] {
    let mut inverse: [[f64; N]; N] =
        array::from_fn(|row| array::from_fn(|column| f64::from(u8::from(row == column))));

    for column in 0..N {
        let pivot = (column..N)
            .max_by(|&one, &other| {
                matrix[one][column]
                    .abs()
                    .total_cmp(&matrix[other][column].abs())
            })
            .expect("a column has rows");

        matrix.swap(column, pivot);
        inverse.swap(column, pivot);

        let scale = matrix[column][column].recip();

        matrix[column] = matrix[column].map(|value| value * scale);
        inverse[column] = inverse[column].map(|value| value * scale);

        for row in (0..N).filter(|&row| row != column) {
            let factor = matrix[row][column];

            for index in 0..N {
                matrix[row][index] -= factor * matrix[column][index];
                inverse[row][index] -= factor * inverse[column][index];
            }
        }
    }

    inverse
}

#[derive(Clone, Debug)]
pub struct Equalizer {
    compensation: [[f64; BANDS]; BANDS],
    bands: [Tuned; BANDS],
    sliders: [Ramp; BANDS],
    filters: [Biquad; BANDS],
    stale: bool,
}

impl Equalizer {
    /// Flat. `frames` is rounded up to whole blocks.
    #[must_use]
    pub fn new(frames: NonZero<usize>) -> Self {
        let blocks = one_at_least(frames.get().div_ceil(FRAMES));
        let mut equalizer = Self {
            compensation: compensation(),
            bands: LAYOUT.map(Design::tuned),
            sliders: array::from_fn(|_| Ramp::new(0.0, blocks)),
            filters: array::from_fn(|_| Biquad::default()),
            stale: false,
        };

        equalizer.design();
        equalizer
    }

    /// In decibels, within [`MAX_DB`].
    pub fn follow(&mut self, decibels: [f32; BANDS], at_once: bool) {
        for (slider, target) in self.sliders.iter_mut().zip(decibels) {
            self.stale |= slider.target() != target || !slider.is_settled();

            slider.follow(target, at_once);
        }
    }

    /// Forgets the input, not the gains.
    pub fn clear(&mut self) {
        for filter in &mut self.filters {
            filter.clear();
        }
    }

    pub fn process(&mut self, block: &mut [f32; FRAMES]) {
        if self.stale {
            self.stale = self.sliders.iter().any(|slider| !slider.is_settled());

            for slider in &mut self.sliders {
                let _ = slider.advance();
            }

            self.design();
        }

        *block = self
            .filters
            .iter_mut()
            .fold(Samples::from_array(*block), |frame, filter| {
                filter.process_block(frame)
            })
            .to_array();
    }

    fn design(&mut self) {
        let sliders = self
            .sliders
            .each_ref()
            .map(|slider| f64::from(slider.value()));

        for ((filter, band), row) in self
            .filters
            .iter_mut()
            .zip(self.bands)
            .zip(self.compensation)
        {
            let decibels = row
                .iter()
                .zip(sliders)
                .map(|(weight, slider)| weight * slider)
                .sum::<f64>()
                .clamp(-MAX_FILTER_DB, MAX_FILTER_DB);

            let coefficients = band.coefficients(decibels);

            if self.stale {
                filter.move_to(coefficients);
            } else {
                filter.settle(coefficients);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::{biquad::Coefficients, gain::amplitude};

    #[rstest]
    fn the_shelves_take_their_sliders_as_they_are() {
        let compensation = compensation();

        assert_eq!(compensation[0], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(compensation[5], [0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    }

    #[rstest]
    fn a_flat_band_passes_its_input_exactly() {
        for band in LAYOUT {
            let Coefficients { b, a } = band.coefficients(0.0);

            assert_eq!((b[0], [b[1], b[2]]), (1.0, a), "{band:?}");
        }
    }

    #[rstest]
    fn a_peaking_band_is_at_its_slider_at_its_center(#[values(1, 2, 3, 4)] band: usize) {
        let sliders: [f64; BANDS] = array::from_fn(|it| if it == band { 6.0 } else { 0.0 });
        let level: f64 = LAYOUT
            .iter()
            .zip(compensation())
            .map(|(design, row)| {
                let decibels = row.iter().zip(sliders).map(|(it, slider)| it * slider);

                design.response_db(decibels.sum(), LAYOUT[band].hertz)
            })
            .sum();

        assert!((level - 6.0).abs() < 0.5, "{level}");
    }

    #[rstest]
    fn inverting_swaps_rows_and_eliminates_both_ways() {
        assert_eq!(
            invert([[0.0, 2.0], [4.0, 1.0]]),
            [[-0.125, 0.25], [0.5, 0.0]]
        );
    }

    const LENGTH: NonZero<usize> = one_at_least(20 * FRAMES);

    const LOW_SHELF_UP: [f32; BANDS] = [12.0, 0.0, 0.0, 0.0, 0.0, 0.0];

    fn levels_with_the_low_shelf_up(
        equalizer: &mut Equalizer,
        at_once: bool,
        blocks: usize,
    ) -> Vec<f32> {
        (0..blocks)
            .map(|_| {
                let mut block = [0.1; FRAMES];

                equalizer.follow(LOW_SHELF_UP, at_once);
                equalizer.process(&mut block);
                block[FRAMES - 1]
            })
            .collect()
    }

    #[rstest]
    fn the_filters_settle_on_the_sliders(#[values(false, true)] at_once: bool) {
        let mut equalizer = Equalizer::new(LENGTH);
        let levels = levels_with_the_low_shelf_up(&mut equalizer, at_once, 400);

        assert!((levels[399] - 0.1 * amplitude(12.0)).abs() < 1.0e-5);

        equalizer.follow(LOW_SHELF_UP, at_once);

        assert!(!equalizer.stale, "sliders at rest design no filters");
    }

    #[rstest]
    fn a_reset_equalizer_is_silent_on_silence() {
        let mut equalizer = Equalizer::new(LENGTH);
        let mut silence = [0.0; FRAMES];

        levels_with_the_low_shelf_up(&mut equalizer, true, 10);
        equalizer.clear();
        equalizer.process(&mut silence);

        assert_eq!(silence, [0.0; FRAMES]);
    }
}
