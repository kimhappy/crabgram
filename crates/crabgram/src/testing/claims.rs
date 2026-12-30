use core::array;

use super::{Block, Rig, noise};
use crate::{Plugin, anagram::FRAMES};

/// # Panics
///
/// When the change from `before` to `after` clicks, or the one back.
#[track_caller]
pub fn assert_no_click<P: Plugin>(level: f32, change: usize, before: &Block<P>, after: &Block<P>)
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
    P::Controls: Clone,
{
    for (direction, first, second) in [("to", before, after), ("back from", after, before)] {
        let transition = Rig::<P>::new().transition(level, change, |index| {
            if index < change { first } else { second }.clone()
        });

        assert!(
            !transition.clicks(),
            "the change {direction} `after` clicks: {transition:?}"
        );
    }
}

fn noisy<P: Plugin>(block: &Block<P>, first: usize, blocks: usize) -> impl Iterator<Item = Block<P>>
where
    [(); P::CHANNELS]:,
    P::Controls: Clone,
{
    (first..first + blocks).map(move |index| Block {
        audio: array::from_fn(|channel| {
            array::from_fn(|frame| noise((index * FRAMES + frame) * P::CHANNELS + channel))
        }),
        reset: block.reset && index == first,
        ..block.clone()
    })
}

/// A gain that glides after a reset needs the same value in both blocks.
///
/// # Panics
///
/// When a used instance plays on after a reset unlike a fresh one.
#[track_caller]
#[allow(
    clippy::float_cmp,
    reason = "nothing of the past may be left, not even a rounding"
)]
pub fn assert_reset_starts_fresh<P: Plugin>(blocks: usize, before: &Block<P>, after: &Block<P>)
where
    [(); P::CHANNELS]:,
    [(); P::PORTS]:,
    P::Controls: Clone,
{
    let reset = Block {
        reset: true,
        ..after.clone()
    };
    let mut used = Rig::<P>::new();

    used.play(noisy(before, blocks, blocks));

    let used = used.play(noisy(&reset, 0, blocks));
    let fresh = Rig::<P>::new().play(noisy(after, 0, blocks));

    for (channel, (used, fresh)) in used.iter().zip(&fresh).enumerate() {
        let differs = used
            .iter()
            .zip(fresh)
            .position(|(used, fresh)| used != fresh);

        assert!(
            differs.is_none(),
            "after the reset, channel {channel} differs from a fresh instance from frame {} on",
            differs.unwrap_or_default()
        );
    }
}
