use crabgram::{Control, Kind, Unit};

/// The frames of a float control: one per percent.
const FLOAT_FRAMES: usize = 101;

/// What each frame of a number control shows, minimum first: the value and its share of the range.
///
/// A float control has a frame per percent of its range, an integer one a frame per value, and any
/// other control none.
///
/// ```
/// use crabgram::Controls;
/// use crabgram_styling::positions;
///
/// #[derive(Controls)]
/// struct Params {
///     #[control(min = 1, max = 3)]
///     repeats: i32,
/// }
///
/// assert_eq!(
///     positions(Params::REPEATS),
///     [(1.0, 0.0), (2.0, 0.5), (3.0, 1.0)]
/// );
/// ```
#[must_use]
pub fn positions(control: impl AsRef<Control>) -> Vec<(f32, f32)> {
    let control = control.as_ref();

    match control.kind() {
        Kind::Float { .. } => (0..FLOAT_FRAMES)
            .map(|index| index as f32 / (FLOAT_FRAMES - 1) as f32)
            .map(|share| (control.denormalized(share), share))
            .collect(),
        Kind::Integer { min, max, .. } => (min..=max)
            .map(|value| value as f32)
            .map(|value| (value, control.normalized(value)))
            .collect(),
        Kind::Toggle { .. } | Kind::Choice { .. } => Vec::new(),
    }
}

/// `value` with its unit in lower case, for a pixel font: one decimal for
/// [`Unit::OneDecimalPoint`], else two below 10, one below 100 and none from 100 on.
///
/// ```
/// use crabgram::Unit;
/// use crabgram_styling::readout;
///
/// assert_eq!(readout(8.333, Some(Unit::Millisecond)), "8.33 ms");
/// assert_eq!(readout(523.4, Some(Unit::Hertz)), "523 hz");
/// ```
#[must_use]
pub fn readout(value: f32, unit: Option<Unit>) -> String {
    let decimals = match unit {
        Some(Unit::OneDecimalPoint) => 1,
        _ if value == 0.0 => 2,
        _ => (2 - value.abs().log10().floor() as i32).clamp(0, 2) as usize,
    };
    let suffix = unit.map_or("", suffix);

    format!("{value:.decimals$}{suffix}")
}

const fn suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Cent => " ct",
        Unit::Decibel => " db",
        Unit::Hertz => " hz",
        Unit::KiloHertz => " khz",
        Unit::MegaHertz => " mhz",
        Unit::Millisecond => " ms",
        Unit::OneDecimalPoint => "",
        Unit::Percent => "%",
        Unit::Second => " s",
        Unit::Semitone => " st",
    }
}

#[cfg(test)]
mod tests {
    use crabgram::Controls;
    use rstest::rstest;

    use super::*;

    #[derive(Controls)]
    struct Params {
        #[control(min = -20.0, max = 20.0, default = 0.0)]
        gain: f32,
        on: bool,
    }

    #[rstest]
    fn a_float_control_has_a_frame_per_percent() {
        let positions = positions(Params::GAIN);

        assert_eq!(positions.len(), 101);
        assert_eq!(
            [positions[0], positions[50], positions[100]],
            [(-20.0, 0.0), (0.0, 0.5), (20.0, 1.0)]
        );
    }

    #[rstest]
    fn a_toggle_has_no_positions() {
        assert_eq!(positions(Params::ON), []);
    }

    #[rstest]
    #[case::zero(0.0, None, "0.00")]
    #[case::below_ten(-9.5, Some(Unit::Decibel), "-9.50 db")]
    #[case::from_ten(10.0, Some(Unit::Percent), "10.0%")]
    #[case::from_a_hundred(5000.0, Some(Unit::Hertz), "5000 hz")]
    #[case::one_decimal(3.25, Some(Unit::OneDecimalPoint), "3.2")]
    fn a_readout_keeps_three_digits(
        #[case] value: f32,
        #[case] unit: Option<Unit>,
        #[case] shown: &str,
    ) {
        assert_eq!(readout(value, unit), shown);
    }
}
