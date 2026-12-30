use core::ffi::{CStr, c_void};

use crate::{anagram::FRAMES, lv2::Feature};

#[allow(
    missing_docs,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unsafe_op_in_unsafe_fn,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::cargo,
    reason = "generated bindings"
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/nickel.rs"));
}

/// # Safety
///
/// `features` must be a null-terminated array of features, valid as for LV2 `instantiate`.
pub unsafe fn init(sample_rate: f64, features: *const *const Feature, uri: &CStr) -> bool {
    // SAFETY: as this function requires, and `uri` is a C string.
    unsafe { ffi::nickel_init(sample_rate, features, uri.as_ptr()) }
}

pub fn run_begin(run_count: u32) -> u32 {
    // SAFETY: the call takes no pointer.
    unsafe { ffi::nickel_license_run_begin(run_count, FRAMES as u32) }
}

pub fn run_silence(run_count: u32, buffer: &mut [f32; FRAMES], channel: u32) {
    // SAFETY: `buffer` holds `FRAMES` samples and is borrowed exclusively.
    unsafe {
        ffi::nickel_license_run_silence(run_count, buffer.as_mut_ptr(), FRAMES as u32, channel);
    }
}

pub fn interface() -> *const c_void {
    // SAFETY: the URI is a static C string.
    unsafe { ffi::nickel_license_interface(crate::runtime::lv2::LICENSE_INTERFACE_URI.as_ptr()) }
}
