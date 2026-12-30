/// Checked only with the `licensing` feature.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Licensing {
    #[default]
    Off,
    /// Falls back to the free license.
    Free,
    Commercial,
}

impl Licensing {
    #[must_use]
    pub const fn checks(self) -> bool {
        !matches!(self, Self::Off)
    }
}
