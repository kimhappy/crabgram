//! A six-band equalizer that compensates the overlap of its bands.
//!
//! The peaking bands overlap, so a band's filter at the gain of its slider would also move its
//! neighbors' centers. The filters' gains are the sliders' gains through the inverse of the
//! overlap at 10 dB, so every peaking band's center sits near its slider. The shelves
//! take their sliders' gains as they are.

use core::{array, num::NonZero};

use crabgram::anagram::FRAMES;

use crate::{
    biquad::{Biquad, Design, Frame, Shape, Tuned},
    ramp::Ramp,
};

/// The number of bands: a low shelf, four peaks and a high shelf.
pub const BANDS: usize = 6;

/// How far a slider goes up and down, in decibels.
pub const MAX_DB: f32 = 12.0;

/// After the compensation.
const MAX_FILTER_DB: f64 = 20.0;

/// The gain the overlap of the bands is computed at.
const REFERENCE_DB: f64 = 10.0;

/// The Q of the shelves: a slope of one.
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

/// The matrix from the sliders' gains to the filters' gains: the inverse of the overlap, each
/// peaking band's row the gains of every filter at its center, each shelf's row its own gain.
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

/// The inverse of `matrix`, by Gauss-Jordan elimination with partial pivoting.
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

/// Six bands whose centers follow their sliders: 125, 250, 500, 1500, 3000 and 6000 Hz.
#[derive(Clone, Debug)]
pub struct Equalizer {
    compensation: [[f64; BANDS]; BANDS],
    bands: [Tuned; BANDS],
    sliders: [Ramp; BANDS],
    filters: [Biquad; BANDS],
    /// Whether the filters lag behind the sliders.
    stale: bool,
}

impl Equalizer {
    /// Flat; the gains move to each new slider in `blocks` blocks.
    #[must_use]
    pub fn new(blocks: NonZero<usize>) -> Self {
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

    /// Moves the sliders to `decibels`, at once if `at_once`.
    pub fn follow(&mut self, decibels: [f32; BANDS], at_once: bool) {
        for (slider, target) in self.sliders.iter_mut().zip(decibels) {
            self.stale |= slider.target() != target || !slider.is_settled();

            if at_once {
                slider.jump(target);
            } else {
                slider.set(target);
            }
        }
    }

    /// Forgets the input so far.
    pub fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.clear();
        }
    }

    /// Filters `block` in place, the gains one block further on.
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
            .fold(Frame::from_array(*block), |frame, filter| {
                filter.process_frame(frame)
            })
            .to_array();
    }

    /// Designs the filters for the sliders' current gains, reached over the block if they move.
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
    use crate::{biquad::Coefficients, gain::amplitude, time::one_at_least};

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

    const BLOCKS: NonZero<usize> = one_at_least(20);

    const LOW_SHELF_UP: [f32; BANDS] = [12.0, 0.0, 0.0, 0.0, 0.0, 0.0];

    /// The last sample of each of `blocks` blocks of a constant 0.1 with the low shelf turned up.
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
        let mut equalizer = Equalizer::new(BLOCKS);
        let levels = levels_with_the_low_shelf_up(&mut equalizer, at_once, 400);

        assert!((levels[399] - 0.1 * amplitude(12.0)).abs() < 1.0e-5);

        equalizer.follow(LOW_SHELF_UP, at_once);

        assert!(!equalizer.stale, "sliders at rest design no filters");
    }

    #[rstest]
    fn a_reset_equalizer_is_silent_on_silence() {
        let mut equalizer = Equalizer::new(BLOCKS);
        let mut silence = [0.0; FRAMES];

        levels_with_the_low_shelf_up(&mut equalizer, true, 10);
        equalizer.reset();
        equalizer.process(&mut silence);

        assert_eq!(silence, [0.0; FRAMES]);
    }
}
