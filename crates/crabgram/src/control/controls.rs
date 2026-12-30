use super::Control;
#[cfg(doc)]
use super::{Choice, Unit};

/// The control ports of a plugin: a struct with one field per port, in port order.
///
/// Derive it. `#[control(...)]` takes these options:
///
/// | Field type | Options |
/// | - | - |
/// | `f32` | `min` (0), `max` (1), `default` (`min`), `unit`, `logarithmic` |
/// | `i8` to `i32`, `u8` to `u32` | `min` and `max` (required, within ±2^24), `default` (`min`), `unit` |
/// | `bool` | `default` (`false`) |
/// | a [`Choice`] enum | `default` (the first variant) |
///
/// | Option | Means |
/// | - | - |
/// | `unit` | a [`Unit`] variant, as `unit = Hertz` |
/// | `logarithmic` | needs `Hertz`, `Millisecond` or `Second`, and a minimum above 0 |
/// | `name` | the display name, by default the field name in title case; no two shown inputs and no two shown outputs may show the same one |
/// | `short_name` | shown instead of `name`, at most 16 characters |
/// | `output` | the plugin writes the field |
/// | `quick_pot` | `dg:quickPot`, on one input that is not `hidden` |
/// | `expression_pedal` | `dg:expressionPedalControl`, on one input that is neither `hidden` nor `blockable` |
/// | `hidden` | `pprops:notOnGUI` |
/// | `expensive` | `pprops:expensive`, on an input |
/// | `saved` | `dg:savedToPreset`, on a `hidden` input; a shown one is saved anyway |
/// | `blockable` | `dg:mayUpdateBlockedState`, on an input; [`Context::set_state`](crate::Context::set_state) may then block it |
///
/// Scenes hold the inputs that are neither `expensive` nor `blockable`.
///
/// The field name is the port symbol: ASCII, and not `reset`, `lv2_enabled`, `lv2_bpm`,
/// `lv2_audio_in_<n>` or `lv2_audio_out_<n>`. A type alias is taken for a [`Choice`] enum.
///
/// The derive adds `Default` and an upper-case [`Field`](crate::Field) constant per field.
pub trait Controls: Default + crate::sealed::SealedControls + 'static {
    /// In port order.
    const CONTROLS: &'static [Control];

    const QUICK_POT: Option<&'static Control>;

    /// One port value per control: `[f32; N]`.
    type Values: Copy + AsRef<[f32]> + AsMut<[f32]> + 'static;

    /// Clamps each value to its range.
    fn from_ports(raw: &Self::Values) -> Self;

    fn to_ports(&self) -> Self::Values;
}
