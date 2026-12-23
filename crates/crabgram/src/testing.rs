//! Runs a plugin through its LV2 entry points in tests, failing a `run` that touches the heap.
//!
//! Pass a [`Block`] to [`Rig::process`], then the [`Block`] it returns to the next call. Make
//! [`CountingAllocator`] the global allocator. [`noise`], [`sine`] and [`swell`] make input;
//! [`peak`], [`rms_db`], [`largest_step`] and [`largest_bend`] measure output,
//! [`Rig::transition`] whether a change clicks, and [`Rig::speed`] how long a block takes.

mod allocator;
mod block;
mod recorder;
mod rig;
mod signal;
mod speed;

pub use self::{
    allocator::CountingAllocator,
    block::Block,
    rig::{Rig, Transition},
    signal::{largest_bend, largest_step, noise, peak, rms_db, sine, swell},
    speed::Speed,
};
