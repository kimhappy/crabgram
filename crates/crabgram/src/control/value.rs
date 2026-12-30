use super::Control;

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a control type",
    note = "a control field is `f32`, `bool`, an integer up to 32 bits or an enum deriving `Choice`",
    note = "the derive knows types by name and takes any other name, a type alias included, for a \
            Choice enum: write the type an alias names"
)]
pub trait Value: Copy + crate::sealed::SealedValue + 'static {
    /// Clamps to the range of `control`.
    fn from_port(raw: f32, control: &Control) -> Self;

    fn to_port(self) -> f32;
}

impl crate::sealed::SealedValue for f32 {}

impl Value for f32 {
    #[inline]
    fn from_port(raw: f32, control: &Control) -> Self {
        control.clamp(raw)
    }

    fn to_port(self) -> f32 {
        self
    }
}

impl crate::sealed::SealedValue for bool {}

impl Value for bool {
    #[inline]
    fn from_port(raw: f32, control: &Control) -> Self {
        control.clamp(raw) > 0.0
    }

    fn to_port(self) -> f32 {
        f32::from(u8::from(self))
    }
}

macro_rules! integer_values {
    ($($integer:ty),*) => {$(
        impl crate::sealed::SealedValue for $integer {}

        impl Value for $integer {
            #[inline]
            fn from_port(raw: f32, control: &Control) -> Self {
                control.clamp(raw).round() as Self
            }

            fn to_port(self) -> f32 {
                f64::from(self) as f32
            }
        }
    )*};
}

integer_values!(i8, i16, i32, u8, u16, u32);

/// Derive it on an enum of two or more variants without fields or discriminants. The derive adds
/// `Clone`, `Copy`, `index`, which is the port value, and `label`.
///
/// `#[choice(label = "...")]` on a variant replaces its name as the label. Labels differ, and none
/// is blank.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a Choice enum",
    note = "a control field is `f32`, `bool`, an integer up to 32 bits or an enum deriving `Choice`",
    note = "the derive knows types by name and takes any other name, a type alias included, for a \
            Choice enum: write the type an alias names"
)]
pub trait Choice: Value {
    const ALL: &'static [Self];

    const LABELS: &'static [&'static str];
}
