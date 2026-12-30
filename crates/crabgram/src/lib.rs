//! Write LV2 plugins for the Darkglass Anagram in Rust.
//!
//! # Setup
//!
//! The project template does this. By hand, on nightly Rust:
//!
//! 1. `.cargo/config.toml`. Without `x86-64-v3` the standalone app can be too slow:
//!    ```toml
//!    [build]
//!    rustflags = ["-Znext-solver=coherence"]
//!    rustdocflags = ["-Znext-solver=coherence"]
//!
//!    [target.'cfg(target_arch = "x86_64")']
//!    rustflags = ["-Znext-solver=coherence", "-Ctarget-cpu=x86-64-v3"]
//!    ```
//! 2. `Cargo.toml`, beside the dependency on `crabgram`:
//!    ```toml
//!    [lib]
//!    crate-type = ["cdylib", "rlib"]
//!
//!    [dev-dependencies]
//!    crabgram = { git = "https://github.com/kimhappy/crabgram", features = ["testing"] }
//!
//!    [lints.rust]
//!    incomplete_features = "allow"
//!    ```
//! 3. `#![feature(generic_const_exprs)]` in every crate that uses [`export!`],
//!    [`Context::buffers`], `Rig` or `Block`. Without it rustc reports an overflow in `export!`, or
//!    that there is no method `buffers`.
//!    A generic helper over a plugin `P` adds the bound `[(); P::CHANNELS]:` or `[(); P::PORTS]:`.
//!
//! # Features
//!
//! | Feature | Adds |
//! | - | - |
//! | `licensing` | The license check of [`Info::licensing`]. The device `bundle` enables it. |
//! | `serde` | `Serialize` and `Deserialize` on the control types. A deserialized [`Control`] is checked and leaks its strings. |
//! | `testing` | The `testing` module: a test harness, test signals and measures. |
//!
//! # A plugin
//!
//! Implement [`Plugin`] and hand it to [`export!`]:
//! ```
//! # #![feature(generic_const_exprs)]
//! use crabgram::prelude::*;
//!
//! #[derive(Debug, PartialEq, Choice)]
//! pub enum Mode {
//!     Boost,
//!     Cut,
//! }
//!
//! #[derive(Controls)]
//! pub struct Params {
//!     /// How far to boost or cut, in decibels.
//!     #[control(default = 6.0, min = 0.0, max = 24.0, unit = Decibel, quick_pot)]
//!     pub amount: f32,
//!     /// Whether to boost or cut.
//!     pub mode: Mode,
//!     /// The output peak, shown as a meter.
//!     #[control(output, default = -60.0, min = -60.0, max = 0.0, unit = Decibel)]
//!     pub peak: f32,
//! }
//!
//! pub struct Gain {
//!     gain: f32,
//! }
//!
//! impl Plugin for Gain {
//!     type Controls = Params;
//!
//!     const INFO: Info = info! {
//!         uri: c"https://example.com/plugins/gain",
//!         name: "Example Gain",
//!         description: "Turns the level up or down.",
//!         abbreviation: "GN",
//!         category: Utility,
//!         channels: 2,
//!     };
//!
//!     fn new() -> Self {
//!         Self { gain: 1.0 }
//!     }
//!
//!     fn run(&mut self, controls: &Params, context: &mut Context<'_, Self>) {
//!         let decibels = match controls.mode {
//!             Mode::Boost => controls.amount,
//!             Mode::Cut => -controls.amount,
//!         };
//!         let target = if context.is_enabled() {
//!             10.0_f32.powf(decibels / 20.0)
//!         } else {
//!             1.0
//!         };
//!         let start = if context.is_activated() {
//!             target
//!         } else {
//!             self.gain
//!         };
//!         let step = (target - start) / FRAMES as f32;
//!
//!         self.gain = target;
//!
//!         let peak = context
//!             .buffers()
//!             .into_iter()
//!             .flat_map(|channel| channel.iter_mut().zip(1..))
//!             .fold(0.0_f32, |peak, (sample, frame)| {
//!                 *sample *= start + step * frame as f32;
//!                 peak.max(sample.abs())
//!             });
//!
//!         context.write(Params::PEAK, (20.0 * peak.max(1.0e-3).log10()).max(-60.0));
//!     }
//! }
//!
//! export!(Gain);
//! ```
#![feature(generic_const_exprs)]

pub mod anagram;
mod channels;
mod context;
mod control;
mod field;
mod info;
mod plugin;
pub mod port;
#[cfg(feature = "testing")]
pub mod testing;
mod text;

mod runtime;
pub use crabgram_macros::{Choice, Controls, info};
pub use runtime::lv2;

mod sealed {
    #[diagnostic::on_unimplemented(
        message = "only `#[derive(Controls)]` implements `Controls`, not one for `{Self}`",
        note = "derive `Controls` instead of implementing the trait"
    )]
    pub trait SealedControls {}

    #[diagnostic::on_unimplemented(
        message = "`{Self}` is not a control type",
        note = "a control field is `f32`, `bool`, an integer up to 32 bits or an enum deriving `Choice`"
    )]
    pub trait SealedValue {}

    pub trait SealedAccess {}
}

#[doc(hidden)]
pub mod __private {
    pub use crate::{
        control::{Direction, Flags, make as control},
        field::make as field,
        info::make as info,
        sealed::{SealedControls, SealedValue},
        text::fits_iri,
    };
}

pub mod prelude {
    pub use crate::{
        Activity, Choice, Context, ControlState, Controls, Counts, Info, Plugin,
        anagram::{FRAMES, MAX_BPM, MIN_BPM, SAMPLE_RATE},
        export, info,
    };
}

pub use crate::{
    context::Context,
    control::{Choice, Control, ControlProblem, Controls, Kind, Unit, Value, WidgetKind},
    field::{Field, access},
    info::{Category, Info, InfoProblem, Instrument, Licensing, Maintainer, Version},
    plugin::{Counts, Plugin},
    runtime::host::{Activity, ControlState},
};

/// Exports the plugin type as `lv2_descriptor`, once per `cdylib`.
#[macro_export]
macro_rules! export {
    ($plugin:ty) => {
        /// The descriptor of plugin `index`, or null past the last one.
        #[unsafe(no_mangle)]
        pub extern "C" fn lv2_descriptor(
            index: ::core::primitive::u32,
        ) -> *const $crate::lv2::Descriptor {
            static DESCRIPTOR: $crate::lv2::Descriptor = $crate::lv2::descriptor::<$plugin>();

            if index == 0 {
                &raw const DESCRIPTOR
            } else {
                ::core::ptr::null()
            }
        }
    };
}
