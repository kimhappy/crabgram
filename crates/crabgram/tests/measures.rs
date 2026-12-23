//! What `Rig::transition` takes for a click, and `Rig::speed`.

#![feature(generic_const_exprs)]

use crabgram::{
    Choice, Context, Controls, Info, Plugin,
    testing::{Block, Rig, Transition},
};
use rstest::rstest;

#[global_allocator]
static ALLOCATOR: crabgram::testing::CountingAllocator = crabgram::testing::CountingAllocator;

#[derive(Debug, PartialEq, Choice)]
enum Output {
    Input,
    Inverted,
    NotANumber,
}

#[derive(Controls)]
struct Params {
    output: Output,
}

/// Switches its output at once.
struct Switch;

impl Plugin for Switch {
    type Controls = Params;

    const INFO: Info = crabgram::info! {
        uri: c"urn:crabgram:test:switch",
        name: "Switch",
        description: "Switches its output.",
        abbreviation: "SWI",
        category: Utility,
        channels: 1,
    };

    fn new() -> Self {
        Self
    }

    fn run(&mut self, controls: &Params, context: &mut Context<'_, Self>) {
        let factor = match controls.output {
            Output::Input => 1.0,
            Output::Inverted => -1.0,
            Output::NotANumber => f32::NAN,
        };
        let [samples] = context.buffers();

        *samples = samples.map(|sample| sample * factor);
    }
}

const CHANGE: usize = Transition::STEADY + 3;

fn transition(output: impl Fn(usize) -> Output) -> Transition {
    Rig::<Switch>::new().transition(0.5, CHANGE, |index| Block {
        controls: Params {
            output: output(index),
        },
        ..Block::default()
    })
}

fn clicks(output: impl Fn(usize) -> Output) -> bool {
    transition(output).clicks()
}

/// How far a 110 Hz sine at 0.5 bends at its crests.
const SINE_BEND: f32 = 1.04e-4;

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn an_output_that_plays_on_bends_as_the_sine_does() {
    let Transition { during, steady } = transition(|_| Output::Input);

    assert!((during - SINE_BEND).abs() < 5.0e-6, "{during}");
    assert!((steady - SINE_BEND).abs() < 5.0e-6, "{steady}");
}

#[rstest]
#[case::before_the_change(CHANGE - 10)]
#[case::after_it_played_out(CHANGE + Transition::BLOCKS + 10)]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_jump_away_from_the_change_bends_the_steady_output(#[case] jump: usize) {
    let Transition { during, steady } = transition(|index| {
        if index < jump {
            Output::Input
        } else {
            Output::Inverted
        }
    });

    assert!((during - SINE_BEND).abs() < 5.0e-6, "{during}");
    assert!(steady > 10.0 * SINE_BEND, "{steady}");
}

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn an_output_that_plays_on_does_not_click() {
    assert!(!clicks(|_| Output::Input));
}

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn an_output_that_jumps_clicks() {
    assert!(clicks(|index| if index < CHANGE {
        Output::Input
    } else {
        Output::Inverted
    }));
}

#[rstest]
#[case::from_the_change(CHANGE)]
#[case::once_it_settled(CHANGE + Transition::BLOCKS)]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn an_output_that_turns_nan_clicks(#[case] start: usize) {
    assert!(clicks(|index| if index < start {
        Output::Input
    } else {
        Output::NotANumber
    }));
}

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn a_measured_speed_is_positive_and_ranked() {
    let speed = Rig::<Switch>::new().speed(|_| Block::default());

    assert!(speed.median > 0.0);
    assert!([speed.median, speed.p99, speed.p999, speed.max].is_sorted());
}

#[rstest]
#[cfg_attr(miri, ignore = "too slow under miri")]
fn what_happens_before_the_steady_blocks_is_not_measured() {
    let Transition { steady, .. } = transition(|index| {
        if index < CHANGE - Transition::STEADY - 1 {
            Output::Input
        } else {
            Output::Inverted
        }
    });

    assert!((steady - SINE_BEND).abs() < 5.0e-6, "{steady}");
}

#[rstest]
fn silence_throughout_does_not_click() {
    let silence = Transition {
        during: 0.0,
        steady: 0.0,
    };

    assert!(!silence.clicks());
}
