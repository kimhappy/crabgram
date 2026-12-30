//! Typed Darkglass custom styling (`dgcs:`), written out as Turtle.
//!
//! ```
//! use crabgram::Controls;
//! use crabgram_styling::{BlockSettings, HostStyle, Parameter, Styling, Widget};
//!
//! #[derive(Controls)]
//! struct Params {
//!     rate: f32,
//!     depth: f32,
//! }
//!
//! let styling = Styling::default().with_block_settings(
//!     BlockSettings::default()
//!         .with_knob(Widget::new("asset/knob.png"))
//!         .with_parameter(Parameter::of(Params::DEPTH).with_style(HostStyle::Fader)),
//! );
//!
//! assert!(styling.problems(Params::CONTROLS).is_empty());
//! assert!(styling.turtle("urn:example:tremolo").is_some());
//! ```
//!
//! Images are 8-bit RGBA PNGs. An animated one is a strip of equal frames:
//!
//! | Image | Frames | Order |
//! | - | - | - |
//! | Parameter control | square, one per value, 2 or more for a float | minimum first |
//! | Bypass switch | 2, side by side | on, off |
//! | Block image | 1 or 2, side by side | on, off |
//! | Top bar button | 2, along [`Button::axis`] | |
//! | Templates button | 2, one above the other | |
//! | Background, pagination | one per page | page 1 first |

mod drawing;
mod framing;
pub mod host;
mod image;
mod layout;
mod model;
mod named_images;
mod problems;
pub mod turtle;
#[cfg(feature = "serde")]
pub mod ui;
mod values;

pub use crate::{
    drawing::Drawing,
    framing::{Cut, FrameCount, FrameSize, Framing, Mismatch},
    image::{Alignment, Axis, Frame, Image, Sprite},
    layout::Slot,
    model::{
        Animation, BlockImage, BlockSettings, Button, Bypass, HostStyle, Icons, Overlays,
        Pagination, Parameter, SceneControl, Styling, TopBar, Widget,
    },
    problems::{PathReason, Problem},
    values::{positions, readout},
};
