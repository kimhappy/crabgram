use super::{Control, Direction, Kind, MAX_SHORT_NAME};
use crate::{
    port::{AUDIO_IN, AUDIO_OUT, ENABLED, RESET, TEMPO},
    text::{char_count, is_blank, same, starts_with},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, thiserror::Error)]
#[error("{}", self.message())]
#[non_exhaustive]
pub enum ControlProblem {
    InvalidSymbol,
    FixedPortSymbol,
    BlankName,
    BlankShortName,
    LongShortName,
    NonFiniteBound,
    EmptyRange,
    DefaultOutsideRange,
    LogarithmicFromZero,
    PastExactIntegers,
    TooFewLabels,
    BlankLabel,
    RepeatedLabel,
    DefaultPastLastLabel,
    UnitOnToggle,
    UnitOnChoice,
    LogarithmicWithoutLogarithmicUnit,
    ExpensiveOutput,
    SavedOutput,
    BlockableOutput,
    SavedWithoutHidden,
    ExpressionPedalOutput,
    HiddenExpressionPedal,
    BlockableExpressionPedal,
}

impl ControlProblem {
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSymbol => {
                "a symbol is ASCII letters, digits and underscores, and does not start with a digit"
            }
            Self::FixedPortSymbol => {
                "the symbol is that of a port every plugin has: reset, lv2_enabled, lv2_bpm, \
                 lv2_audio_in_<n> or lv2_audio_out_<n>"
            }
            Self::BlankName => "the name cannot be blank",
            Self::BlankShortName => "the short name cannot be blank",
            Self::LongShortName => "the short name cannot be longer than 16 characters",
            Self::NonFiniteBound => "a bound is not finite",
            Self::EmptyRange => {
                "the minimum is not below the maximum: an f32 without `min` starts at 0, and one \
                 without `max` ends at 1"
            }
            Self::DefaultOutsideRange => {
                "the default lies outside the range: an f32 without `min` starts at 0, and one \
                 without `max` ends at 1"
            }
            Self::LogarithmicFromZero => "a logarithmic range must start above 0",
            Self::PastExactIntegers => {
                "the range reaches past ±2^24, where an f32 port no longer holds every integer"
            }
            Self::TooFewLabels => "a list needs at least two labels",
            Self::BlankLabel => "a label cannot be blank: leave `label` out for the variant name",
            Self::RepeatedLabel => "two labels are the same: change one",
            Self::DefaultPastLastLabel => "the default is past the last label",
            Self::UnitOnToggle => "a bool control takes no unit",
            Self::UnitOnChoice => "a Choice control takes no unit",
            Self::LogarithmicWithoutLogarithmicUnit => {
                "a logarithmic control needs the unit Hertz, Millisecond or Second"
            }
            Self::ExpensiveOutput => "only an input can be expensive",
            Self::SavedOutput => "only an input can be saved to presets",
            Self::BlockableOutput => "only an input can be blocked",
            Self::SavedWithoutHidden => {
                "`saved` is for a `hidden` input: the host saves a shown one anyway"
            }
            Self::ExpressionPedalOutput => "only an input can be for the expression pedal",
            Self::HiddenExpressionPedal => "the expression pedal cannot move a hidden control",
            Self::BlockableExpressionPedal => {
                "the expression pedal cannot move a blockable control"
            }
        }
    }
}

const fn is_symbol_tail(bytes: &[u8]) -> bool {
    match bytes {
        [] => true,
        [first, rest @ ..] => {
            (first.is_ascii_alphanumeric() || *first == b'_') && is_symbol_tail(rest)
        }
    }
}

const fn is_digits(bytes: &[u8]) -> bool {
    match bytes {
        [] => true,
        [first, rest @ ..] => first.is_ascii_digit() && is_digits(rest),
    }
}

const fn is_numbered(symbol: &[u8], prefix: &[u8]) -> bool {
    starts_with(symbol, prefix)
        && symbol.len() > prefix.len()
        && is_digits(symbol.split_at(prefix.len()).1)
}

impl ControlProblem {
    pub(super) const fn of(control: &Control) -> Option<Self> {
        if let Some(problem) = Self::of_symbol(control.symbol()) {
            return Some(problem);
        }

        if is_blank(control.name()) {
            return Some(Self::BlankName);
        }

        if let Some(short_name) = control.short_name()
            && let Some(problem) = Self::of_short_name(short_name)
        {
            return Some(problem);
        }

        let (kind, unit, flags) = (control.kind(), control.unit(), control.flags());

        match control.direction() {
            Direction::Output if flags.expensive => Some(Self::ExpensiveOutput),
            Direction::Output if flags.saved => Some(Self::SavedOutput),
            Direction::Output if flags.blockable => Some(Self::BlockableOutput),
            Direction::Output if flags.expression_pedal => Some(Self::ExpressionPedalOutput),
            Direction::Input if flags.saved && !flags.hidden => Some(Self::SavedWithoutHidden),
            Direction::Input if flags.expression_pedal && flags.hidden => {
                Some(Self::HiddenExpressionPedal)
            }
            Direction::Input if flags.expression_pedal && flags.blockable => {
                Some(Self::BlockableExpressionPedal)
            }
            _ => match kind.problem() {
                None if unit.is_some() && matches!(kind, Kind::Toggle { .. }) => {
                    Some(Self::UnitOnToggle)
                }
                None if unit.is_some() && matches!(kind, Kind::Choice { .. }) => {
                    Some(Self::UnitOnChoice)
                }
                None if matches!(
                    kind,
                    Kind::Float {
                        logarithmic: true,
                        ..
                    }
                ) && !matches!(unit, Some(unit) if unit.allows_logarithmic()) =>
                {
                    Some(Self::LogarithmicWithoutLogarithmicUnit)
                }
                problem => problem,
            },
        }
    }

    pub(super) const fn of_short_name(short_name: &str) -> Option<Self> {
        if is_blank(short_name) {
            Some(Self::BlankShortName)
        } else if char_count(short_name) > MAX_SHORT_NAME {
            Some(Self::LongShortName)
        } else {
            None
        }
    }

    const fn of_symbol(symbol: &str) -> Option<Self> {
        match symbol.as_bytes() {
            [] | [b'0'..=b'9', ..] => Some(Self::InvalidSymbol),
            bytes if !is_symbol_tail(bytes) => Some(Self::InvalidSymbol),
            bytes
                if same(symbol, RESET)
                    || same(symbol, ENABLED)
                    || same(symbol, TEMPO)
                    || is_numbered(bytes, AUDIO_IN.as_bytes())
                    || is_numbered(bytes, AUDIO_OUT.as_bytes()) =>
            {
                Some(Self::FixedPortSymbol)
            }
            _ => None,
        }
    }
}
