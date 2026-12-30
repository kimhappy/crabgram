#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Unit {
    Cent,
    Decibel,
    Hertz,
    KiloHertz,
    MegaHertz,
    Millisecond,
    OneDecimalPoint,
    Percent,
    Second,
    Semitone,
}

impl Unit {
    #[must_use]
    pub(crate) const fn allows_logarithmic(self) -> bool {
        matches!(self, Self::Hertz | Self::Millisecond | Self::Second)
    }

    #[must_use]
    pub const fn curie(self) -> &'static str {
        match self {
            Self::Cent => "unit:cent",
            Self::Decibel => "unit:db",
            Self::Hertz => "unit:hz",
            Self::KiloHertz => "unit:khz",
            Self::MegaHertz => "unit:mhz",
            Self::Millisecond => "unit:ms",
            Self::OneDecimalPoint => "dg:oneDecimalPoint",
            Self::Percent => "unit:pc",
            Self::Second => "unit:s",
            Self::Semitone => "unit:semitone12TET",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Direction {
    Input,
    Output,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum WidgetKind {
    Knob,
    List,
    Toggle,
    Meter,
}

impl WidgetKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Knob => "knob",
            Self::List => "list",
            Self::Toggle => "toggle",
            Self::Meter => "meter",
        }
    }
}
