#![feature(generic_const_exprs)]

use std::{env, process::Command};

use crabgram::{
    Context, Controls, Info, Plugin,
    anagram::FRAMES,
    testing::{Block, Rig},
};
use rstest::rstest;

#[derive(Controls)]
struct Params {
    hoard: bool,
}

struct Hoarder {
    hoard: Vec<f32>,
}

impl Plugin for Hoarder {
    type Controls = Params;

    const INFO: Info = crabgram::info! {
        uri: c"urn:crabgram:test:hoarder",
        name: "Hoarder",
        description: "Copies blocks onto the heap.",
        abbreviation: "HRD",
        category: Utility,
        channels: 1,
    };

    fn new() -> Self {
        Self {
            hoard: vec![0.0; FRAMES],
        }
    }

    fn run(&mut self, controls: &Params, context: &mut Context<'_, Self>) {
        let [samples] = context.buffers();

        if controls.hoard {
            self.hoard = samples.to_vec();
        } else {
            self.hoard.copy_from_slice(samples);
        }
    }
}

crabgram::export!(Hoarder);

#[global_allocator]
static ALLOCATOR: crabgram::testing::CountingAllocator = crabgram::testing::CountingAllocator;

fn hoarding(hoard: bool) -> Block<Hoarder> {
    Block {
        controls: Params { hoard },
        ..Block::default()
    }
}

#[rstest]
#[should_panic(
    expected = "`heap_guard::Hoarder::run` allocated, reallocated or freed 2 times; it must not touch the heap: allocate in `Plugin::new`"
)]
fn a_run_that_touches_the_heap_fails_the_test() {
    let mut rig = Rig::<Hoarder>::new();
    let quiet = rig.process(hoarding(false));

    rig.process(Block {
        controls: Params { hoard: true },
        ..quiet
    });
}

#[rstest]
#[should_panic(expected = "allocated, reallocated or freed 2 times")]
fn a_timed_run_that_touches_the_heap_fails_the_test() {
    let _ = Rig::<Hoarder>::new().time([hoarding(true)]);
}

#[rstest]
#[cfg_attr(miri, ignore = "starts a process")]
fn a_timed_run_fails_at_the_line_of_the_test() {
    let failed = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "--nocapture",
            "a_timed_run_that_touches_the_heap_fails_the_test",
        ])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&failed.stderr);

    assert!(report.contains("tests/heap_guard.rs:"), "{report}");
}

#[rstest]
#[cfg_attr(miri, ignore = "starts a process")]
fn a_failed_test_shows_where_the_run_first_touched_the_heap() {
    let failed = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "--nocapture",
            "a_run_that_touches_the_heap_fails_the_test",
        ])
        .env("RUST_BACKTRACE", "1")
        .env_remove("RUST_LIB_BACKTRACE")
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&failed.stderr);
    let (_, first) = report.split_once("The first time was at:").unwrap();

    assert!(
        first.contains("<heap_guard::Hoarder as crabgram::plugin::Plugin>::run"),
        "{report}"
    );
}

#[rstest]
fn a_run_that_leaves_the_heap_alone_passes() {
    let mut rig = Rig::<Hoarder>::new();

    rig.process(Block::default());
}
