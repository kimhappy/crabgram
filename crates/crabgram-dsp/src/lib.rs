//! Signal processing at the block size and sample rate of the Anagram. Only constructors allocate.
#![feature(generic_const_exprs, portable_simd)]
#![allow(clippy::float_cmp, reason = "ramps end exactly on their targets")]

pub mod biquad;
mod delay;
mod division;
pub mod equalizer;
mod gain;
mod gather;
mod ramp;
mod simd;
mod time;

pub use self::{
    biquad::Biquad,
    delay::DelayLine,
    division::Division,
    equalizer::Equalizer,
    gain::{amplitude, decibels, smooth_step},
    gather::Gather,
    ramp::{Crossfade, Ramp, Ramped},
    simd::Samples,
    time::{blocks, frames, one_at_least},
};
