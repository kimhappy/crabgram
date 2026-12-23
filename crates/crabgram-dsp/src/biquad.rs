//! Second-order filters of the audio EQ cookbook, designed in `f64` and run in `f32`.

use core::{array, f64::consts::TAU};
use std::simd::{Simd, StdFloat, num::SimdFloat};

use crabgram::anagram::{FRAMES, SAMPLE_RATE};

use crate::simd::tree_sum;

/// What a filter does around its frequency.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shape {
    /// Turns the lows up or down.
    LowShelf,
    /// Turns a band up or down.
    ///
    /// With `α = tan(ω₀ / 2) / Q` in place of the cookbook's `sin(ω₀) / 2Q`.
    Peak,
    /// Turns the highs up or down.
    HighShelf,
    /// Removes the lows.
    HighPass,
    /// Removes the highs.
    LowPass,
}

/// A filter before its gain is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Design {
    /// What the filter does.
    pub shape: Shape,
    /// The frequency it does it at.
    pub hertz: f64,
    /// Its quality factor.
    pub q: f64,
}

/// Normalized by `a0`: `y = b0 x + b1 x₁ + b2 x₂ - a1 y₁ - a2 y₂`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefficients {
    /// The weights of the input and the two before it.
    pub b: [f64; 3],
    /// The weights of the two outputs before.
    pub a: [f64; 2],
}

impl Coefficients {
    /// The coefficients `share` of the way to `end`. Between two stable filters every one is stable.
    fn towards(self, end: Self, share: f64) -> Self {
        let between = |from: f64, to: f64| from + share * (to - from);

        Self {
            b: array::from_fn(|index| between(self.b[index], end.b[index])),
            a: array::from_fn(|index| between(self.a[index], end.a[index])),
        }
    }
}

/// A design whose frequency and quality factor are worked out, so that only its gain is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tuned {
    shape: Shape,
    cos: f64,
    alpha: f64,
}

impl Tuned {
    /// The coefficients at `decibels`, which only the shelves and the peak take.
    pub(crate) fn coefficients(self, decibels: f64) -> Coefficients {
        let Self { shape, cos, alpha } = self;
        let gain = 10.0_f64.powf(decibels / 40.0);

        let (b, a) = match shape {
            Shape::Peak => (
                [1.0 + alpha * gain, -2.0 * cos, 1.0 - alpha * gain],
                [1.0 + alpha / gain, -2.0 * cos, 1.0 - alpha / gain],
            ),
            Shape::LowShelf | Shape::HighShelf => {
                let slope = 2.0 * gain.sqrt() * alpha;
                let (plus, minus) = (gain + 1.0, gain - 1.0);
                let direction = if shape == Shape::LowShelf { 1.0 } else { -1.0 };
                let tilted = |side: f64| plus - side * minus * cos;

                (
                    [
                        gain * (tilted(direction) + slope),
                        direction * 2.0 * gain * (minus - direction * plus * cos),
                        gain * (tilted(direction) - slope),
                    ],
                    [
                        tilted(-direction) + slope,
                        -direction * 2.0 * (minus + direction * plus * cos),
                        tilted(-direction) - slope,
                    ],
                )
            }
            Shape::HighPass | Shape::LowPass => {
                let direction = if shape == Shape::HighPass { 1.0 } else { -1.0 };
                let edge = f64::midpoint(1.0, direction * cos);

                (
                    [edge, -direction * 2.0 * edge, edge],
                    [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
                )
            }
        };

        Coefficients {
            b: b.map(|value| value / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
        }
    }
}

impl Design {
    /// The design with all but its gain worked out.
    pub(crate) fn tuned(self) -> Tuned {
        let omega = TAU * self.hertz / SAMPLE_RATE;
        let (sin, cos) = omega.sin_cos();

        Tuned {
            shape: self.shape,
            cos,
            alpha: if self.shape == Shape::Peak {
                (omega / 2.0).tan() / self.q
            } else {
                sin / (2.0 * self.q)
            },
        }
    }

    /// The coefficients at `decibels`, which only the shelves and the peak take.
    #[must_use]
    pub fn coefficients(self, decibels: f64) -> Coefficients {
        self.tuned().coefficients(decibels)
    }

    /// The gain at `decibels` at `hertz`, in decibels.
    pub(crate) fn response_db(self, decibels: f64, hertz: f64) -> f64 {
        let Coefficients { b, a } = self.coefficients(decibels);
        let omega = TAU * hertz / SAMPLE_RATE;
        let magnitude = |coefficients: [f64; 3]| {
            let (re, im) = coefficients.iter().enumerate().fold(
                (0.0, 0.0),
                |(re, im), (power, coefficient)| {
                    let (sin, cos) = (omega * power as f64).sin_cos();

                    (re + coefficient * cos, im - coefficient * sin)
                },
            );

            re.hypot(im)
        };

        20.0 * (magnitude(b) / magnitude([1.0, a[0], a[1]])).log10()
    }
}

/// One block of one channel as a vector.
pub type Frame = Simd<f32, FRAMES>;

type WideFrame = Simd<f64, FRAMES>;

/// The outputs a [`BlockForm`] works out at a time.
const LANES: usize = 4;

type Lanes = Simd<f32, LANES>;

/// A biquad in transposed direct form II.
///
/// Its state stays in `f64`, since a pole near the unit circle amplifies whatever rounds the
/// state. Settled, it also holds a block form, which runs a whole block as vector products
/// instead of one sample after another.
#[derive(Clone, Debug, Default)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [f64; 2],
    form: Option<BlockForm>,
    /// The coefficients the next block starts from, if it moves.
    start: Option<Coefficients>,
}

impl Biquad {
    /// A settled filter without a past.
    #[must_use]
    pub fn new(coefficients: Coefficients) -> Self {
        let mut biquad = Self::default();

        biquad.settle(coefficients);
        biquad
    }

    /// Moves to `coefficients` sample by sample over the next block, keeping the state. Of several
    /// moves before that block, the last one counts.
    ///
    /// Coefficients that changed at once would be heard as a click.
    pub const fn move_to(&mut self, coefficients: Coefficients) {
        if self.start.is_none() {
            self.start = Some(Coefficients {
                b: self.b,
                a: self.a,
            });
        }

        self.take(coefficients);
    }

    /// Takes `coefficients` at once, keeping the state, for good: it runs block by block.
    pub fn settle(&mut self, coefficients: Coefficients) {
        self.start = None;
        self.take(coefficients);
        self.form = Some(BlockForm::new(coefficients));
    }

    const fn take(&mut self, Coefficients { b, a }: Coefficients) {
        (self.b, self.a) = (b, a);
        self.form = None;
    }

    /// Forgets the past.
    pub const fn clear(&mut self) {
        self.state = [0.0; 2];
    }

    /// Unit coefficients and no state, which filtering leaves at none.
    #[must_use]
    fn passes_through(&self) -> bool {
        self.b == [1.0, self.a[0], self.a[1]] && self.state == [0.0; 2]
    }

    /// Filters one block. A flat filter without a past gives the inputs themselves.
    pub fn process_frame(&mut self, inputs: Frame) -> Frame {
        if let Some(start) = self.start.take() {
            return self.process_moving(inputs, start);
        }

        if self.passes_through() {
            return inputs;
        }

        if let Some(form) = &self.form {
            let outputs = form.outputs(inputs, self.state);

            self.state = form.next_state(inputs, self.state);
            outputs
        } else {
            Frame::from_array(inputs.to_array().map(|input| self.process(input)))
        }
    }

    /// Filters one block while the coefficients move on from `start`.
    fn process_moving(&mut self, inputs: Frame, start: Coefficients) -> Frame {
        let end = Coefficients {
            b: self.b,
            a: self.a,
        };
        let outputs = array::from_fn(|sample| {
            let share = (sample + 1) as f64 / FRAMES as f64;

            self.take(start.towards(end, share));
            self.process(inputs[sample])
        });

        self.take(end);
        Frame::from_array(outputs)
    }

    /// Takes `block` into the state without giving the outputs.
    pub fn track(&mut self, block: &[f32; FRAMES]) {
        if self.start.is_some() {
            let _ = self.process_frame(Frame::from_array(*block));
        } else if let Some(form) = &self.form {
            self.state = form.next_state(Frame::from_array(*block), self.state);
        } else {
            for &sample in block {
                let _ = self.process(sample);
            }
        }
    }

    /// Filters one sample.
    pub fn process(&mut self, input: f32) -> f32 {
        let input = f64::from(input);
        let output = self.b[0] * input + self.state[0];

        self.state[0] = self.b[1] * input - self.a[0] * output + self.state[1];
        self.state[1] = self.b[2] * input - self.a[1] * output;
        output as f32
    }
}

/// A biquad over one block as matrix products: the block's outputs and the state after it, each
/// a sum of the block's inputs and the state before it, weighted. What feeds the state back runs
/// in `f64`.
#[derive(Clone, Debug)]
struct BlockForm {
    /// The outputs for a unit input, after `LANES - 1` samples of silence.
    impulse: [f32; FRAMES + LANES - 1],
    /// Row `j`: the block's outputs for a unit state `j` before it.
    outputs_by_state: [[f64; FRAMES]; 2],
    /// Row `j`: state `j` after the block for a unit input at each sample.
    states_by_input: [[f64; FRAMES]; 2],
    /// Row `j`: state `j` after the block for a unit state before it, first then second.
    states_by_state: [[f64; 2]; 2],
}

impl BlockForm {
    fn new(Coefficients { b, a }: Coefficients) -> Self {
        let step = |state: [f64; 2], input: f64| {
            let output = b[0] * input + state[0];

            (
                output,
                [
                    b[1] * input - a[0] * output + state[1],
                    b[2] * input - a[1] * output,
                ],
            )
        };
        let mut impulse = ([0.0; FRAMES], [[0.0; 2]; FRAMES]);
        let mut state = [0.0; 2];

        for sample in 0..FRAMES {
            let output;

            (output, state) = step(state, f64::from(u8::from(sample == 0)));
            impulse.0[sample] = output;
            impulse.1[sample] = state;
        }

        let free = |unit: usize| {
            let mut state = [0.0, 0.0];
            let mut outputs = [0.0; FRAMES];

            state[unit] = 1.0;

            for output in &mut outputs {
                (*output, state) = step(state, 0.0);
            }

            (outputs, state)
        };
        let frees = [free(0), free(1)];

        Self {
            impulse: array::from_fn(|sample| {
                sample
                    .checked_sub(LANES - 1)
                    .map_or(0.0, |lag| impulse.0[lag] as f32)
            }),
            outputs_by_state: frees.map(|(outputs, _)| outputs),
            states_by_input: array::from_fn(|unit| {
                array::from_fn(|input| impulse.1[FRAMES - 1 - input][unit])
            }),
            states_by_state: array::from_fn(|unit| array::from_fn(|from| frees[from].1[unit])),
        }
    }

    fn outputs(&self, inputs: Frame, [first, second]: [f64; 2]) -> Frame {
        let wide = |row: &[f64; FRAMES]| WideFrame::from_array(*row);
        let inputs = inputs.to_array();
        let mut from_inputs = [0.0; FRAMES];

        for (group, outputs) in from_inputs
            .as_chunks_mut::<LANES>()
            .0
            .iter_mut()
            .enumerate()
        {
            *outputs = self.outputs_by_input(&inputs, group * LANES).to_array();
        }

        let from_state = WideFrame::splat(first).mul_add(
            wide(&self.outputs_by_state[0]),
            WideFrame::splat(second) * wide(&self.outputs_by_state[1]),
        );

        Frame::from_array(from_inputs) + from_state.cast()
    }

    /// What the inputs up to each of the [`LANES`] samples from `start` on add to its output.
    ///
    /// Four sums run side by side, so that the additions need not wait on one another.
    #[inline]
    fn outputs_by_input(&self, inputs: &[f32; FRAMES], start: usize) -> Lanes {
        let mut sums = [Lanes::splat(0.0); 4];

        for (quad, inputs) in inputs[..start + LANES]
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            for (index, (sum, &input)) in sums.iter_mut().zip(inputs).enumerate() {
                let lag = start + LANES - 1 - (4 * quad + index);
                let weights = Lanes::from_slice(&self.impulse[lag..lag + LANES]);

                *sum = Lanes::splat(input).mul_add(weights, *sum);
            }
        }

        sums[0] + sums[1] + (sums[2] + sums[3])
    }

    fn next_state(&self, inputs: Frame, [first, second]: [f64; 2]) -> [f64; 2] {
        let inputs: WideFrame = inputs.cast();

        array::from_fn(|unit| {
            let [by_first, by_second] = self.states_by_state[unit];

            tree_sum(inputs * WideFrame::from_array(self.states_by_input[unit]))
                + (by_first * first + by_second * second)
        })
    }
}

#[cfg(test)]
mod tests {
    use crabgram::testing::noise;
    use rstest::rstest;

    use super::*;

    /// `shape` at `hertz` with a Q of `1 / √2`.
    const fn butterworth(shape: Shape, hertz: f64) -> Design {
        Design {
            shape,
            hertz,
            q: core::f64::consts::FRAC_1_SQRT_2,
        }
    }

    /// The power of the error of `design` at `decibels`, block by block if `settled` and sample by
    /// sample if not, against the same filter in `f64` throughout, on noise, in decibels of its
    /// output.
    fn error_db(design: Design, decibels: f64, settled: bool) -> f64 {
        let coefficients = design.coefficients(decibels);
        let Coefficients { b, a } = coefficients;
        let mut biquad = Biquad::default();
        let mut state = [0.0; 2];
        let (mut error, mut power) = (0.0, 0.0);

        if settled {
            biquad.settle(coefficients);
        } else {
            biquad.take(coefficients);
        }

        for block in 0..3000 {
            let input: [f32; FRAMES] = array::from_fn(|frame| noise(block * FRAMES + frame));
            let mut output = input;

            if settled {
                output = biquad.process_frame(Frame::from_array(output)).to_array();
            } else {
                output = output.map(|sample| biquad.process(sample));
            }

            for (&input, output) in input.iter().zip(output) {
                let input = f64::from(input);
                let exact = b[0] * input + state[0];

                state = [
                    b[1] * input - a[0] * exact + state[1],
                    b[2] * input - a[1] * exact,
                ];
                error += (f64::from(output) - exact).powi(2);
                power += exact.powi(2);
            }
        }

        10.0 * (error / power).log10()
    }

    #[rstest]
    #[case::low_cut(butterworth(Shape::HighPass, 20.0), 0.0)]
    #[case::higher_low_cut(butterworth(Shape::HighPass, 80.0), 0.0)]
    #[case::high_cut(butterworth(Shape::LowPass, 1000.0), 0.0)]
    #[case::higher_high_cut(butterworth(Shape::LowPass, 20_000.0), 0.0)]
    #[case::low_shelf(butterworth(Shape::LowShelf, 125.0), 12.0)]
    #[case::peak(Design { shape: Shape::Peak, hertz: 250.0, q: 1.0 }, 12.0)]
    #[case::high_shelf(butterworth(Shape::HighShelf, 6000.0), -12.0)]
    #[cfg_attr(miri, ignore = "too slow under miri")]
    fn every_filter_rounds_no_more_than_its_output_does(
        #[case] design: Design,
        #[case] decibels: f64,
        #[values(true, false)] settled: bool,
    ) {
        let error = error_db(design, decibels, settled);

        assert!(error < -135.0, "{error:.1} dB");
    }

    #[rstest]
    #[case::high_pass(Shape::HighPass, 100.0, 25.0)]
    #[case::low_pass(Shape::LowPass, 1000.0, 4000.0)]
    fn a_pass_filter_falls_three_decibels_at_its_frequency_and_twelve_an_octave_past_it(
        #[case] shape: Shape,
        #[case] hertz: f64,
        #[case] past: f64,
    ) {
        let design = butterworth(shape, hertz);

        assert!((design.response_db(0.0, hertz) + 3.01).abs() < 0.01);
        assert!((design.response_db(0.0, past) + 24.0).abs() < 0.5);
    }

    #[rstest]
    fn tracking_leaves_the_state_that_filtering_does(#[values(true, false)] settled: bool) {
        let coefficients = butterworth(Shape::LowPass, 1000.0).coefficients(0.0);
        let mut filtered = Biquad::new(coefficients);

        if !settled {
            filtered.take(coefficients);
        }

        let mut tracked = filtered.clone();
        let input = array::from_fn(noise);
        let _ = filtered.process_frame(Frame::from_array(input));

        tracked.track(&input);

        assert_eq!(tracked.state, filtered.state);
    }

    #[rstest]
    fn a_second_move_before_a_block_still_starts_from_the_filter_heard_last() {
        let design = butterworth(Shape::HighShelf, 6000.0);
        let [heard, skipped, target] = [0.0, 12.0, 1.0].map(|it| design.coefficients(it));
        let mut once = Biquad::new(heard);
        let mut twice = once.clone();
        let input = Frame::from_array(array::from_fn(noise));

        once.move_to(target);
        twice.move_to(skipped);
        twice.move_to(target);

        assert_eq!(twice.process_frame(input), once.process_frame(input));
    }

    #[rstest]
    #[case::high_shelf(Shape::HighShelf, 6000.0)]
    #[case::low_pass(Shape::LowPass, 1000.0)]
    fn moving_leaves_no_step_in_the_output(#[case] shape: Shape, #[case] hertz: f64) {
        let design = butterworth(shape, hertz);
        let mut biquad = Biquad::new(design.coefficients(0.0));
        let mut outputs = Vec::new();

        for block in 0..40 {
            if (10..20).contains(&block) {
                biquad.move_to(design.coefficients(f64::from(block - 9)));
            }

            outputs.extend(biquad.process_frame(Frame::splat(0.5)).to_array());
        }

        let largest = outputs[160..]
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max);

        assert!(largest < 0.01, "{largest}");
        assert!((outputs[outputs.len() - 1] - 0.5).abs() < 1.0e-6);
    }

    #[rstest]
    #[case::low(Shape::LowShelf, [11.10, 6.0, 0.90])]
    #[case::high(Shape::HighShelf, [0.90, 6.0, 11.10])]
    fn a_shelf_rises_as_its_analog_prototype(#[case] shape: Shape, #[case] expected: [f64; 3]) {
        let design = butterworth(shape, 100.0);

        for (hertz, decibels) in [50.0, 100.0, 200.0].into_iter().zip(expected) {
            let level = design.response_db(12.0, hertz);

            assert!((level - decibels).abs() < 0.02, "{level} dB at {hertz} Hz");
        }
    }

    #[rstest]
    #[case(0.5)]
    #[case(2.0)]
    fn a_peak_is_at_half_its_gain_at_the_edges_of_its_band(#[case] q: f64) {
        let design = Design {
            shape: Shape::Peak,
            hertz: 100.0,
            q,
        };
        let half_band = 0.5 / q;
        let middle = half_band.hypot(1.0);

        for (ratio, decibels) in [
            (middle - half_band, 6.0),
            (1.0, 12.0),
            (middle + half_band, 6.0),
        ] {
            let level = design.response_db(12.0, 100.0 * ratio);

            assert!((level - decibels).abs() < 0.02, "{level} dB at {ratio}");
        }
    }

    #[rstest]
    fn a_move_arrives_on_the_last_sample_of_the_block() {
        let design = butterworth(Shape::HighShelf, 6000.0);
        let [start, target] = [0.0, 12.0].map(|decibels| design.coefficients(decibels));
        let mut biquad = Biquad::new(start);
        let last_sample =
            Frame::from_array(array::from_fn(
                |frame| {
                    if frame == FRAMES - 1 { 1.0 } else { 0.0 }
                },
            ));

        biquad.move_to(target);

        assert_eq!(
            biquad.process_frame(last_sample)[FRAMES - 1],
            target.b[0] as f32
        );
    }

    #[rstest]
    fn a_filter_turned_flat_rings_out_until_it_is_cleared() {
        let design = butterworth(Shape::LowShelf, 125.0);
        let silence = Frame::splat(0.0);
        let mut biquad = Biquad::new(design.coefficients(12.0));
        let _ = biquad.process_frame(Frame::splat(0.5));

        biquad.settle(design.coefficients(0.0));

        assert_ne!(biquad.process_frame(silence), silence);

        biquad.clear();

        assert_eq!(biquad.process_frame(silence), silence);
    }
}
