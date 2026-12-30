#![feature(generic_const_exprs)]

use crabgram::{
    Context, Controls, Info, Plugin,
    anagram::FRAMES,
    testing::{Block, Rig, assert_no_click, assert_reset_starts_fresh, noise},
};
use rstest::rstest;

#[global_allocator]
static ALLOCATOR: crabgram::testing::CountingAllocator = crabgram::testing::CountingAllocator;

const SOFT: f32 = 0.5;

const RISE: f32 = 1.0 / 16_384.0;

#[derive(Clone, Controls)]
struct Params {
    loud: bool,
    keeps_the_past: bool,
}

struct Swell {
    gain: f32,
}

impl Plugin for Swell {
    type Controls = Params;

    const INFO: Info = crabgram::info! {
        uri: c"urn:crabgram:test:swell",
        name: "Swell",
        description: "Rises slowly and drops at once.",
        abbreviation: "SWL",
        category: Utility,
        channels: 2,
    };

    fn new() -> Self {
        Self { gain: SOFT }
    }

    fn run(&mut self, controls: &Params, context: &mut Context<'_, Self>) {
        if !controls.loud || (context.is_reset() && !controls.keeps_the_past) {
            self.gain = SOFT;
        }

        let rise = if controls.loud { RISE } else { 0.0 };
        let gains: [f32; FRAMES] =
            core::array::from_fn(|frame| (self.gain + rise * frame as f32).min(1.0));

        self.gain = (self.gain + rise * FRAMES as f32).min(1.0);

        for channel in context.buffers() {
            channel
                .iter_mut()
                .zip(gains)
                .for_each(|(sample, gain)| *sample *= gain);
        }
    }
}

fn swell(loud: bool) -> Block<Swell> {
    Block {
        controls: Params {
            loud,
            ..Params::default()
        },
        ..Block::default()
    }
}

#[rstest]
fn feeding_goes_on_where_it_ended_and_resets_once() {
    let mut rig = Rig::<Swell>::new();
    let resetting = Block {
        reset: true,
        ..swell(true)
    };
    let soft = rig.feed(2 * FRAMES, &swell(false), noise);
    let rising = rig.feed(4 * FRAMES, &resetting, noise);

    assert_eq!(soft.len(), 2 * FRAMES);
    assert!(
        soft.iter()
            .zip((0..).map(noise))
            .all(|(output, input)| output.to_bits() == (SOFT * input).to_bits())
    );
    assert_eq!(rising.len(), 4 * FRAMES);
    assert!(rising.iter().zip(0..).all(|(output, frame)| {
        let expected = (SOFT + RISE * frame as f32) * noise(2 * FRAMES + frame);

        (output - expected).abs() < 1.0e-6
    }));
}

#[rstest]
#[should_panic(expected = "17 frames are not a whole number of blocks")]
fn feeding_part_of_a_block_is_refused() {
    let _ = Rig::<Swell>::new().feed(FRAMES + 1, &swell(false), noise);
}

#[rstest]
#[should_panic(expected = "a change at block 0 leaves no")]
fn a_change_without_steady_blocks_before_it_is_refused() {
    let _ = Rig::<Swell>::new().transition(0.5, 0, |_| swell(false));
}

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_plugin_that_plays_on_and_forgets_keeps_both_claims() {
    assert_no_click(0.5, 200, &swell(false), &swell(false));
    assert_reset_starts_fresh(100, &swell(true), &swell(true));
}

#[rstest]
#[should_panic(expected = "the change to `after` clicks")]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_change_that_clicks_is_refused() {
    assert_no_click(0.5, 1000, &swell(true), &swell(false));
}

#[rstest]
#[should_panic(expected = "the change back from `after` clicks")]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_change_that_clicks_only_on_the_way_back_is_refused() {
    assert_no_click(0.5, 1000, &swell(false), &swell(true));
}

#[rstest]
#[should_panic(expected = "channel 0 differs from a fresh instance from frame 0 on")]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_reset_that_keeps_the_past_is_refused() {
    let swell = Block::<Swell> {
        controls: Params {
            loud: true,
            keeps_the_past: true,
        },
        ..Block::default()
    };

    assert_reset_starts_fresh(100, &swell, &swell);
}
