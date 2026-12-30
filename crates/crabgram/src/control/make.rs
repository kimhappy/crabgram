#![allow(
    clippy::must_use_candidate,
    reason = "the module is hidden: only the derive macros call it"
)]

use super::{Control, ControlProblem, Direction, Flags, Kind, Unit};
use crate::text::is_blank;

pub const fn control(
    symbol: &'static str,
    name: &'static str,
    short_name: Option<&'static str>,
    direction: Direction,
    kind: Kind,
    unit: Option<Unit>,
    flags: Flags,
) -> Control {
    let control = Control::unchecked(symbol, name, short_name, direction, kind, unit, flags);

    if let Some(problem) = ControlProblem::of(&control) {
        panic!("{}", problem.message());
    }

    control
}

pub const fn name(name: &'static str) -> &'static str {
    assert!(!is_blank(name), "{}", ControlProblem::BlankName.message());

    name
}

pub const fn short_name(short_name: &'static str) -> &'static str {
    if let Some(problem) = ControlProblem::of_short_name(short_name) {
        panic!("{}", problem.message());
    }

    short_name
}

pub const fn float(default: f32, min: f32, max: f32, logarithmic: bool) -> Kind {
    Kind::Float {
        default,
        min,
        max,
        logarithmic,
    }
}

/// A `u32` past `i32` is capped, which keeps it out of range.
pub const fn integer(default: i64, min: i64, max: i64) -> Kind {
    Kind::Integer {
        default: capped(default),
        min: capped(min),
        max: capped(max),
    }
}

const fn capped(value: i64) -> i32 {
    if value > i32::MAX as i64 {
        i32::MAX
    } else {
        value as i32
    }
}

pub const fn toggle(default: bool) -> Kind {
    Kind::Toggle { default }
}

pub const fn choice(default: usize, labels: &'static [&'static str]) -> Kind {
    Kind::Choice { default, labels }
}

pub const fn labels(labels: &'static [&'static str]) -> &'static [&'static str] {
    if let Some(problem) = super::kind::labels_problem(labels) {
        panic!("{}", problem.message());
    }

    labels
}
