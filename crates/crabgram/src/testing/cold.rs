use core::hint::black_box;

#[cfg(doc)]
use super::Rig;

const LINE: usize = 64;

const EVICTED_BYTES: usize = 1 << 20;

const STACK_BYTES: usize = 32 << 10;

/// Empties the caches of a plugin between the blocks [`Rig::time`] times, as the other work of the
/// device does.
///
/// ```
/// # #![feature(generic_const_exprs)]
/// # use crabgram::{Plugin, testing::{Block, ColdCaches, Rig}};
/// # ColdCaches::new().chill();
/// # fn cold<P: Plugin>(rig: &mut Rig<P>) where [(); P::CHANNELS]:, [(); P::PORTS]: {
/// let mut caches = ColdCaches::new();
/// let times = rig.time((0..1000).map(|_| {
///     caches.chill();
///     Block::default()
/// }));
/// # }
/// ```
pub struct ColdCaches {
    evicted: Vec<u8>,
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    code: core::ops::Range<usize>,
}

impl ColdCaches {
    #[must_use]
    #[allow(
        clippy::new_without_default,
        reason = "it allocates 1 MiB, which `new` tells better than `default`"
    )]
    pub fn new() -> Self {
        Self {
            evicted: vec![0; EVICTED_BYTES],
            #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
            code: executable_code(),
        }
    }

    /// Writes 1 MiB and, on aarch64 Linux, drops this program from the instruction cache.
    pub fn chill(&mut self) {
        self.evicted
            .iter_mut()
            .step_by(LINE)
            .for_each(|byte| *byte = black_box(byte.wrapping_add(1)));
        #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
        forget_code(self.code.clone());
        warm_stack();
    }
}

#[inline(never)]
#[expect(clippy::large_stack_arrays, reason = "the array is the stack it warms")]
const fn warm_stack() {
    black_box(&mut [0_u8; STACK_BYTES]);
}

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
fn executable_code() -> core::ops::Range<usize> {
    let executable = std::env::current_exe().unwrap_or_default();
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();

    maps.lines()
        .filter(|line| line.contains(" r-xp ") && line.ends_with(&*executable.to_string_lossy()))
        .filter_map(|line| line.split_whitespace().next()?.split_once('-'))
        .find_map(|(start, end)| {
            Some(usize::from_str_radix(start, 16).ok()?..usize::from_str_radix(end, 16).ok()?)
        })
        .unwrap_or(0..0)
}

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
fn forget_code(code: core::ops::Range<usize>) {
    code.step_by(LINE).for_each(|line| {
        // SAFETY: it only makes the core fetch the line again, and `line` is mapped, readable code.
        unsafe { core::arch::asm!("ic ivau, {line}", line = in(reg) line, options(nostack)) };
    });
    // SAFETY: the barriers only wait.
    unsafe { core::arch::asm!("dsb ish", "isb", options(nostack)) };
}
