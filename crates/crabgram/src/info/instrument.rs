/// The instrument a plugin suits better.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Instrument {
    /// `dg:bass`.
    Bass,
    /// `dg:guitar`.
    Guitar,
}

impl Instrument {
    /// The instrument as a Turtle prefixed name.
    ///
    /// ```
    /// assert_eq!(crabgram::Instrument::Bass.curie(), "dg:bass");
    /// ```
    #[must_use]
    pub const fn curie(self) -> &'static str {
        match self {
            Self::Bass => "dg:bass",
            Self::Guitar => "dg:guitar",
        }
    }
}
