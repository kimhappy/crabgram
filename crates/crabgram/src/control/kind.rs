#[cfg(doc)]
use super::Control;
use super::{ControlProblem, EXACT_INTEGERS};
use crate::text::{is_blank, same};

/// With `serde`, deserializing leaks the labels and checks nothing; [`Control`] checks them.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Kind {
    Float {
        default: f32,
        min: f32,
        max: f32,
        logarithmic: bool,
    },
    Integer {
        default: i32,
        min: i32,
        max: i32,
    },
    Toggle {
        default: bool,
    },
    Choice {
        default: usize,
        #[cfg_attr(
            feature = "serde",
            serde(deserialize_with = "super::wire::leaked_labels")
        )]
        labels: &'static [&'static str],
    },
}

const fn holds(min: f32, value: f32, max: f32) -> bool {
    min <= value && value <= max
}

impl Kind {
    pub(super) const fn problem(&self) -> Option<ControlProblem> {
        match *self {
            Self::Float {
                default,
                min,
                max,
                logarithmic,
            } => {
                if !min.is_finite() || !max.is_finite() {
                    Some(ControlProblem::NonFiniteBound)
                } else if min >= max {
                    Some(ControlProblem::EmptyRange)
                } else if !holds(min, default, max) {
                    Some(ControlProblem::DefaultOutsideRange)
                } else if logarithmic && min <= 0.0 {
                    Some(ControlProblem::LogarithmicFromZero)
                } else {
                    None
                }
            }
            Self::Integer { default, min, max } => {
                if min < -EXACT_INTEGERS || max > EXACT_INTEGERS {
                    Some(ControlProblem::PastExactIntegers)
                } else if min >= max {
                    Some(ControlProblem::EmptyRange)
                } else if default < min || default > max {
                    Some(ControlProblem::DefaultOutsideRange)
                } else {
                    None
                }
            }
            Self::Toggle { .. } => None,
            Self::Choice { default, labels } => match labels_problem(labels) {
                None if default >= labels.len() => Some(ControlProblem::DefaultPastLastLabel),
                problem => problem,
            },
        }
    }
}

const fn is_repeated(labels: &[&str], position: usize) -> bool {
    let mut earlier = 0;

    while earlier < position {
        if same(labels[earlier], labels[position]) {
            return true;
        }

        earlier += 1;
    }

    false
}

pub(super) const fn labels_problem(labels: &[&str]) -> Option<ControlProblem> {
    if labels.len() < 2 {
        return Some(ControlProblem::TooFewLabels);
    }

    let mut position = 0;

    while position < labels.len() {
        if is_blank(labels[position]) {
            return Some(ControlProblem::BlankLabel);
        }

        if is_repeated(labels, position) {
            return Some(ControlProblem::RepeatedLabel);
        }

        position += 1;
    }

    None
}
