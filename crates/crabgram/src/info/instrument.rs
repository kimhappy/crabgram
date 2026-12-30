#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Instrument {
    Bass,
    Guitar,
}

impl Instrument {
    #[must_use]
    pub const fn curie(self) -> &'static str {
        match self {
            Self::Bass => "dg:bass",
            Self::Guitar => "dg:guitar",
        }
    }
}
