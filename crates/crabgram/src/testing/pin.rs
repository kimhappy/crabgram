use core::mem;

#[cfg(doc)]
use super::Rig;

/// Pins only the calling thread, for steady times of [`Rig::speed`].
///
/// # Panics
///
/// When it cannot run on `cpu`.
pub fn pin_to_cpu(cpu: usize) {
    // SAFETY: zeros are an empty set, which outlives the calls.
    let pinned = unsafe {
        let mut set: libc::cpu_set_t = mem::zeroed();

        libc::CPU_SET(cpu, &mut set);
        libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &raw const set)
    };

    assert_eq!(pinned, 0, "this process cannot run on CPU {cpu}");
}
