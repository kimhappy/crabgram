//! A gain ramp without corners that ends exactly on its target.

use core::{array, num::NonZero};
use std::simd::{Simd, num::SimdUint};

use crabgram::anagram::FRAMES;

use crate::gain::smooth_step;

/// What a ramp has left to go: `u³ (a + b u + c u²)`, where `u` is the share of its frames left.
///
/// The value, the slope and the curvature all reach zero together at the end.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Curve([f32; 3]);

impl Curve {
    const FLAT: Self = Self([0.0; 3]);

    /// The curve that starts `distance` away with the slope and the curvature given, both over `u`.
    fn starting(distance: f32, slope: f32, curvature: f32) -> Self {
        Self([
            10.0 * distance - 4.0 * slope + 0.5 * curvature,
            -15.0 * distance + 7.0 * slope - curvature,
            6.0 * distance - 3.0 * slope + 0.5 * curvature,
        ])
    }

    fn at(self, left: f32) -> f32 {
        let [a, b, c] = self.0;

        left * left * left * (a + left * (b + left * c))
    }

    fn slope(self, left: f32) -> f32 {
        let [a, b, c] = self.0;

        left * left * (3.0 * a + left * (4.0 * b + left * (5.0 * c)))
    }

    fn curvature(self, left: f32) -> f32 {
        let [a, b, c] = self.0;

        left * (6.0 * a + left * (12.0 * b + left * (20.0 * c)))
    }
}

/// A ramp over a block, whose values are worked out where they are needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramped {
    target: f32,
    curve: Curve,
    /// The share of the ramp one frame takes.
    share: f32,
    /// The frames the ramp had left before the block.
    remaining: usize,
}

impl Ramped {
    /// A block that holds `value` throughout.
    #[must_use]
    pub const fn held(value: f32) -> Self {
        Self {
            target: value,
            curve: Curve::FLAT,
            share: 0.0,
            remaining: 0,
        }
    }

    /// Whether the ramp was settled for the whole block, so that every frame has the same value.
    #[must_use]
    pub const fn is_steady(self) -> bool {
        self.remaining == 0
    }

    /// The value of the first frame, which every frame has while the ramp is steady.
    #[must_use]
    pub fn first(self) -> f32 {
        self.target
            - self
                .curve
                .at(self.remaining.saturating_sub(1) as f32 * self.share)
    }

    /// The value of each frame.
    #[must_use]
    pub fn values(self) -> [f32; FRAMES] {
        if self.is_steady() {
            [self.first(); FRAMES]
        } else {
            self.moving_values()
        }
    }

    /// [`values`](Self::values) while the ramp moves.
    #[cold]
    #[inline(never)]
    fn moving_values(self) -> [f32; FRAMES] {
        let ordinals = Simd::from_array(array::from_fn(|frame| frame as u32 + 1));
        let frames = Simd::splat(self.remaining as u32).saturating_sub(ordinals);
        let left = frames.cast::<f32>() * Simd::splat(self.share);
        let [a, b, c] = self.curve.0.map(Simd::splat);

        (Simd::splat(self.target) - left * left * left * (a + left * (b + left * c))).to_array()
    }
}

/// A gain that moves to each new target in a smooth curve over a fixed number of frames.
///
/// The gain starts and ends at rest, and a new target bends its path without a corner: the
/// value, the slope and the curvature all carry on. A corner would be heard as a click. The
/// value is worked out from the target back, so no error builds up and the last frame of a ramp
/// is the target exactly. Turned back halfway, the gain first runs on a little. As an
/// [`Iterator`] it yields the gain of each next frame forever.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    target: f32,
    curve: Curve,
    remaining: usize,
    frames: NonZero<usize>,
}

impl Ramp {
    /// A ramp settled at `value` that moves to each new target in `frames` frames.
    #[must_use]
    pub const fn new(value: f32, frames: NonZero<usize>) -> Self {
        Self {
            target: value,
            curve: Curve::FLAT,
            remaining: 0,
            frames,
        }
    }

    /// A ramp from `from` to `to` over `frames` frames: the first frame yielded is past `from`
    /// already, and the last is `to`.
    #[must_use]
    pub fn fade(from: f32, to: f32, frames: NonZero<usize>) -> Self {
        let mut ramp = Self::new(from, frames);

        ramp.set(to);
        ramp
    }

    /// The gain of the last frame yielded.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.target - self.curve.at(self.left())
    }

    /// The share of one frame.
    const fn share(&self) -> f32 {
        (self.frames.get() as f32).recip()
    }

    /// The share of the ramp left.
    fn left(&self) -> f32 {
        self.remaining as f32 * self.share()
    }

    /// The gain the ramp moves to.
    #[must_use]
    pub const fn target(&self) -> f32 {
        self.target
    }

    /// Whether the ramp has reached its target.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.remaining == 0
    }

    /// Moves to `target` from the current value over the full ramp length. The target the ramp
    /// already has leaves it untouched.
    pub fn set(&mut self, target: f32) {
        if target != self.target {
            self.retarget(target);
        }
    }

    /// Moves to the new `target` from the current value over the full ramp length.
    #[cold]
    #[inline(never)]
    fn retarget(&mut self, target: f32) {
        let left = self.left();

        self.curve = Curve::starting(
            target - self.value(),
            self.curve.slope(left),
            self.curve.curvature(left),
        );
        self.remaining = self.frames.get();
        self.target = target;
    }

    /// Moves one frame on and gives its gain.
    #[must_use]
    pub fn advance(&mut self) -> f32 {
        self.remaining = self.remaining.saturating_sub(1);
        self.value()
    }

    /// The gains of the next `N` frames.
    #[must_use]
    pub fn frames<const N: usize>(&mut self) -> [f32; N] {
        if self.is_settled() {
            [self.target; N]
        } else {
            array::from_fn(|_| self.advance())
        }
    }

    /// The frames left until the ramp reaches its target.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.remaining
    }

    /// Moves a block of [`FRAMES`] frames on and gives the ramp over it, whose values are the ones
    /// [`advance`](Self::advance) gives frame by frame.
    #[must_use]
    pub const fn advance_block(&mut self) -> Ramped {
        let block = Ramped {
            target: self.target,
            curve: self.curve,
            share: self.share(),
            remaining: self.remaining,
        };

        self.remaining = self.remaining.saturating_sub(FRAMES);
        block
    }

    /// Settles at `target` at once.
    pub const fn jump(&mut self, target: f32) {
        self.target = target;
        self.curve = Curve::FLAT;
        self.remaining = 0;
    }
}

impl Iterator for Ramp {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        Some(self.advance())
    }
}

/// The share of the incoming signal in a crossfade, from 0 to 1 over a fixed number of frames.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Crossfade {
    remaining: usize,
    frames: NonZero<usize>,
    eased: bool,
}

impl Crossfade {
    /// A crossfade in a straight line.
    #[must_use]
    pub const fn straight(frames: NonZero<usize>) -> Self {
        Self {
            remaining: frames.get(),
            frames,
            eased: false,
        }
    }

    /// A crossfade along the [smooth step](smooth_step), whose ends are not heard.
    #[must_use]
    pub const fn eased(frames: NonZero<usize>) -> Self {
        Self {
            eased: true,
            ..Self::straight(frames)
        }
    }

    /// Whether the crossfade is along the smooth step.
    #[must_use]
    pub const fn is_eased(&self) -> bool {
        self.eased
    }

    /// The length of the crossfade.
    #[must_use]
    pub const fn frames(&self) -> NonZero<usize> {
        self.frames
    }

    /// The frames left until the incoming signal is alone.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.remaining
    }

    /// Whether the incoming signal is alone.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.remaining == 0
    }

    /// The share of the last frame.
    #[must_use]
    pub fn value(&self) -> f32 {
        let share = 1.0 - (self.frames.get() as f32).recip() * self.remaining as f32;

        if self.eased {
            smooth_step(share)
        } else {
            share
        }
    }

    /// Moves one frame on and gives its share.
    #[must_use]
    pub fn advance(&mut self) -> f32 {
        self.remaining = self.remaining.saturating_sub(1);
        self.value()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::time::one_at_least;

    const FRAMES: usize = 480;

    const LENGTH: NonZero<usize> = one_at_least(FRAMES);

    const ROUNDING: f32 = 1.0e-6;

    fn from(value: f32, target: f32) -> Ramp {
        let mut ramp = Ramp::new(value, LENGTH);

        ramp.set(target);
        ramp
    }

    #[rstest]
    fn a_ramp_ends_exactly_on_its_target_and_stays() {
        let values: Vec<f32> = from(0.0, 1.0).take(2 * FRAMES).collect();

        assert!(
            (values[239] - 0.5).abs() < 1.0e-6,
            "halfway at {}",
            values[239]
        );
        assert!(values[..470].iter().all(|&value| value < 1.0));
        assert!(values[479..].iter().all(|&value| value == 1.0));
    }

    #[rstest]
    #[case::up(0.0, 1.0)]
    #[case::down(1.0, 0.25)]
    #[case::part_of_the_way(0.3, 0.7)]
    fn a_ramp_moves_monotonically_without_overshoot(#[case] value: f32, #[case] target: f32) {
        let values: Vec<f32> = from(value, target).take(FRAMES).collect();
        let (low, high) = (value.min(target), value.max(target));

        assert!(
            values
                .iter()
                .all(|it| (low - ROUNDING..=high + ROUNDING).contains(it))
        );
        assert!(
            values
                .windows(2)
                .all(|pair| (pair[1] - pair[0]) * (target - value).signum() > -ROUNDING)
        );
        assert_eq!(values.last(), Some(&target));
    }

    #[rstest]
    #[case::turned_back(0.0)]
    #[case::sent_further(3.0)]
    #[case::stopped(0.5)]
    fn a_new_target_bends_the_path_without_a_corner(#[case] target: f32) {
        let mut ramp = from(0.0, 1.0);
        let mut values: Vec<f32> = ramp.by_ref().take(240).collect();

        ramp.set(target);
        values.extend(ramp.by_ref().take(FRAMES));

        let bends = values
            .windows(3)
            .map(|it| (it[0] - 2.0 * it[1] + it[2]).abs());

        assert!(bends.fold(0.0, f32::max) < 2.0e-4);
        assert_eq!(values.last(), Some(&target));
        assert!(ramp.is_settled());
    }

    #[rstest]
    fn a_new_target_carries_the_curvature_on(#[values(96, 384)] turned_at: usize) {
        let mut ramp = from(0.0, 1.0);
        let mut values: Vec<f32> = ramp.by_ref().take(turned_at).collect();

        ramp.set(0.0);
        values.extend(ramp.by_ref().take(FRAMES));

        let bends: Vec<f32> = values
            .windows(3)
            .map(|it| it[0] - 2.0 * it[1] + it[2])
            .collect();
        let largest_jump = bends
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max);

        assert!(largest_jump < 5.0e-6, "{largest_jump}");
    }

    #[rstest]
    fn a_target_that_keeps_moving_is_followed_closely() {
        let mut ramp = Ramp::new(0.0, LENGTH);

        for step in 1_u16..=200 {
            ramp.set(f32::from(step.min(100)) / 100.0);

            let values = ramp.advance_block().values();

            assert!(values.iter().all(|it| (-1.0e-6..=1.1).contains(it)));
        }

        assert_eq!(ramp.value(), 1.0);
    }

    #[rstest]
    fn the_same_target_keeps_the_ramp_going() {
        let mut ramp = from(0.0, 1.0);
        let _ = ramp.nth(239);

        ramp.set(1.0);

        let rest: Vec<f32> = ramp.take(240).collect();

        assert!(rest[..230].iter().all(|&value| value < 1.0));
        assert_eq!(rest[239], 1.0);
    }

    #[rstest]
    fn a_jump_settles_at_once() {
        let mut ramp = from(0.0, 1.0);
        let _ = ramp.nth(100);

        ramp.jump(0.25);

        assert!(ramp.is_settled());
        assert_eq!(ramp.target(), 0.25);
        assert_eq!(ramp.value(), 0.25);
        assert!(ramp.take(10).all(|value| value == 0.25));
    }

    #[rstest]
    fn a_new_ramp_is_settled_at_its_value() {
        let ramp = Ramp::new(0.75, LENGTH);

        assert!(ramp.is_settled());
        assert_eq!(ramp.value(), 0.75);
        assert!(ramp.take(1000).all(|value| value == 0.75));
    }

    #[rstest]
    fn a_fade_runs_from_one_value_to_another() {
        let values: Vec<f32> = Ramp::fade(1.0, 0.0, one_at_least(240)).take(241).collect();

        assert!(values[0] <= 1.0 && values[1] < 1.0);
        assert!(values[..239].iter().all(|&value| value > 0.0));
        assert_eq!(values[239..], [0.0, 0.0]);
        assert_eq!(Ramp::fade(0.5, 0.5, one_at_least(240)).next(), Some(0.5));
    }

    #[rstest]
    fn frames_gives_what_advance_would() {
        let (mut by_frames, mut by_advance) = (from(0.0, 1.0), from(0.0, 1.0));

        for _ in 0..=FRAMES / 4 {
            assert_eq!(
                by_frames.frames::<4>(),
                [(); 4].map(|()| by_advance.advance())
            );
        }
    }

    #[rstest]
    fn a_block_ramps_as_its_frames_one_by_one() {
        let mut ramp = Ramp::fade(0.0, 1.0, one_at_least(20));
        let mut frames = ramp.clone();
        let block = ramp.advance_block();

        assert!(
            block
                .values()
                .iter()
                .all(|&value| value == frames.advance())
        );
        assert!(!block.is_steady() && ramp == frames);
    }

    #[rstest]
    fn a_block_starts_at_its_first_value_and_is_steady_once_the_ramp_settled() {
        let mut ramp = Ramp::fade(0.0, 0.5, one_at_least(24));
        let blocks = [(); 3].map(|()| ramp.advance_block());

        assert_eq!(blocks.map(Ramped::is_steady), [false, false, true]);
        assert_eq!(
            blocks.map(Ramped::first),
            blocks.map(|block| block.values()[0])
        );
        assert_eq!(blocks[2].values(), Ramped::held(0.5).values());
    }

    #[rstest]
    fn a_one_frame_ramp_reaches_its_target_at_once() {
        let mut ramp = Ramp::new(0.0, NonZero::<usize>::MIN);

        ramp.set(1.0);

        assert_eq!(ramp.next(), Some(1.0));
    }

    #[rstest]
    #[case::straight(Crossfade::straight(LENGTH))]
    #[case::eased(Crossfade::eased(LENGTH))]
    fn a_crossfade_runs_from_nothing_to_all(#[case] mut crossfade: Crossfade) {
        assert_eq!(crossfade.value(), 0.0);
        assert!(!crossfade.is_settled());

        let shares: Vec<f32> = (0..FRAMES).map(|_| crossfade.advance()).collect();

        assert!((shares[FRAMES / 2 - 1] - 0.5).abs() < ROUNDING);
        assert!(shares.windows(2).all(|pair| pair[1] - pair[0] > -ROUNDING));
        assert_eq!(shares.last(), Some(&1.0));
        assert!(crossfade.is_settled());
        assert_eq!(crossfade.advance(), 1.0);
    }

    #[rstest]
    fn an_eased_crossfade_starts_and_ends_slower_than_a_straight_one() {
        let share_at = |crossfade: Crossfade, frames: usize| {
            let mut crossfade = crossfade;

            (0..frames).fold(0.0, |_, _| crossfade.advance())
        };
        let (straight, eased) = (Crossfade::straight(LENGTH), Crossfade::eased(LENGTH));

        for (frames, share) in [(FRAMES / 8, 0.125), (FRAMES / 8 * 7, 0.875)] {
            assert!((share_at(straight, frames) - share).abs() < ROUNDING);
        }

        assert!(share_at(eased, FRAMES / 8) < 0.1);
        assert!(share_at(eased, FRAMES / 8 * 7) > 0.9);
    }
}
