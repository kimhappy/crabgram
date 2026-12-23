//! Signal processing blocks for crabgram plugins, sized for the blocks and the rate of the Anagram.
//!
//! Nothing here allocates after its constructor, so everything may run in `Plugin::run`.
//!
//! - Gains: [`Ramp`], [`Crossfade`], [`smooth_step`], [`amplitude`]
//! - Filters: [`Biquad`], [`Equalizer`]
//! - Time: [`frames`], [`Division`], [`DelayLine`]
#![feature(generic_const_exprs, portable_simd)]
#![allow(clippy::float_cmp, reason = "ramps end exactly on their targets")]

pub mod biquad;
mod delay;
mod division;
pub mod equalizer;
mod gain;
mod ramp;
mod simd;
mod time;

pub use self::{
    biquad::Biquad,
    delay::DelayLine,
    division::Division,
    equalizer::Equalizer,
    gain::{amplitude, smooth_step},
    ramp::{Crossfade, Ramp, Ramped},
    time::{frames, one_at_least},
};
