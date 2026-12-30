mod allocator;
mod block;
mod claims;
mod cold;
#[cfg(target_os = "linux")]
mod pin;
mod recorder;
mod rig;
mod signal;
mod speed;

#[cfg(target_os = "linux")]
pub use self::pin::pin_to_cpu;
pub use self::{
    allocator::CountingAllocator,
    block::Block,
    claims::{assert_no_click, assert_reset_starts_fresh},
    cold::ColdCaches,
    rig::{Rig, Transition},
    signal::{largest_bend, largest_step, noise, peak, rms_db, sine, swell},
    speed::Speed,
};
