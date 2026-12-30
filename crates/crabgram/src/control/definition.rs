use super::{Direction, Kind, Unit, Value, WidgetKind};

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Control {
    symbol: &'static str,
    name: &'static str,
    short_name: Option<&'static str>,
    direction: Direction,
    kind: Kind,
    unit: Option<Unit>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    flags: Flags,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(default)
)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one port property of its own"
)]
pub struct Flags {
    pub expensive: bool,
    pub hidden: bool,
    pub saved: bool,
    pub blockable: bool,
    pub expression_pedal: bool,
}

impl AsRef<Self> for Control {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl Control {
    pub(super) const fn unchecked(
        symbol: &'static str,
        name: &'static str,
        short_name: Option<&'static str>,
        direction: Direction,
        kind: Kind,
        unit: Option<Unit>,
        flags: Flags,
    ) -> Self {
        Self {
            symbol,
            name,
            short_name,
            direction,
            kind,
            unit,
            flags,
        }
    }

    #[must_use]
    pub const fn symbol(&self) -> &'static str {
        self.symbol
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    #[must_use]
    pub const fn short_name(&self) -> Option<&'static str> {
        self.short_name
    }

    pub(crate) const fn direction(&self) -> Direction {
        self.direction
    }

    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    #[must_use]
    pub const fn unit(&self) -> Option<Unit> {
        self.unit
    }

    pub(crate) const fn flags(&self) -> Flags {
        self.flags
    }

    #[must_use]
    pub const fn is_expensive(&self) -> bool {
        self.flags.expensive
    }

    #[must_use]
    pub const fn is_hidden(&self) -> bool {
        self.flags.hidden
    }

    #[must_use]
    pub const fn is_saved(&self) -> bool {
        self.flags.saved
    }

    #[must_use]
    pub const fn is_blockable(&self) -> bool {
        self.flags.blockable
    }

    #[must_use]
    pub const fn is_for_expression_pedal(&self) -> bool {
        self.flags.expression_pedal
    }

    #[must_use]
    pub const fn is_output(&self) -> bool {
        matches!(self.direction, Direction::Output)
    }

    #[must_use]
    pub const fn follows_scenes(&self) -> bool {
        !self.is_output() && !self.is_expensive() && !self.is_blockable()
    }

    pub(crate) const fn is_logarithmic(&self) -> bool {
        matches!(
            self.kind,
            Kind::Float {
                logarithmic: true,
                ..
            }
        )
    }

    #[must_use]
    pub const fn labels(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Choice { labels, .. } => labels,
            _ => &[],
        }
    }

    #[must_use]
    pub const fn widget(&self) -> WidgetKind {
        match (self.kind, self.direction) {
            (Kind::Toggle { .. }, _) => WidgetKind::Toggle,
            (_, Direction::Output) => WidgetKind::Meter,
            (Kind::Choice { .. }, Direction::Input) => WidgetKind::List,
            (Kind::Float { .. } | Kind::Integer { .. }, Direction::Input) => WidgetKind::Knob,
        }
    }

    #[must_use]
    #[inline]
    pub const fn default_value(&self) -> f32 {
        match self.kind {
            Kind::Float { default, .. } => default,
            Kind::Integer { default, .. } => default as f32,
            Kind::Toggle { default } => default as u8 as f32,
            Kind::Choice { default, .. } => default as f32,
        }
    }

    #[must_use]
    #[inline]
    pub const fn min(&self) -> f32 {
        match self.kind {
            Kind::Float { min, .. } => min,
            Kind::Integer { min, .. } => min as f32,
            Kind::Toggle { .. } | Kind::Choice { .. } => 0.0,
        }
    }

    #[must_use]
    #[inline]
    pub const fn max(&self) -> f32 {
        match self.kind {
            Kind::Float { max, .. } => max,
            Kind::Integer { max, .. } => max as f32,
            Kind::Toggle { .. } => 1.0,
            Kind::Choice { labels, .. } => labels.len().saturating_sub(1) as f32,
        }
    }

    /// `None` for `f32`.
    #[must_use]
    pub const fn value_count(&self) -> Option<u32> {
        match self.kind {
            Kind::Float { .. } => None,
            Kind::Integer { min, max, .. } => Some(max.abs_diff(min).saturating_add(1)),
            Kind::Toggle { .. } => Some(2),
            Kind::Choice { labels, .. } => Some(labels.len() as u32),
        }
    }

    /// NaN becomes the default.
    #[must_use]
    #[inline]
    pub const fn clamp(&self, raw: f32) -> f32 {
        if raw.is_nan() {
            self.default_value()
        } else {
            raw.max(self.min()).min(self.max())
        }
    }

    /// Clamps and, unless `f32`, rounds; a toggle is on above 0.
    #[must_use]
    pub fn quantize(&self, raw: f32) -> f32 {
        let value = self.clamp(raw);

        match self.kind {
            Kind::Float { .. } => value,
            Kind::Toggle { .. } => bool::from_port(value, self).to_port(),
            Kind::Integer { .. } | Kind::Choice { .. } => value.round(),
        }
    }

    #[must_use]
    #[inline]
    pub const fn label_index(&self, raw: f32) -> usize {
        self.clamp(raw).round() as usize
    }

    /// From 0 to 1, on the logarithmic scale if there is one.
    #[must_use]
    pub fn normalized(&self, raw: f32) -> f32 {
        let (min, max) = self.scaled_range();
        let span = max - min;

        if span > 0.0 {
            (self.scaled(self.clamp(raw)) - min) / span
        } else {
            0.0
        }
    }

    /// NaN becomes the default.
    #[must_use]
    pub fn denormalized(&self, normalized: f32) -> f32 {
        let (min, max) = self.scaled_range();

        self.clamp(self.unscaled(min + normalized.clamp(0.0, 1.0) * (max - min)))
    }

    fn scaled_range(&self) -> (f32, f32) {
        (self.scaled(self.min()), self.scaled(self.max()))
    }

    fn scaled(&self, raw: f32) -> f32 {
        if self.is_logarithmic() { raw.ln() } else { raw }
    }

    fn unscaled(&self, scaled: f32) -> f32 {
        if self.is_logarithmic() {
            scaled.exp()
        } else {
            scaled
        }
    }
}
