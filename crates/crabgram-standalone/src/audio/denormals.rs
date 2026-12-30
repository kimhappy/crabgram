#[cfg(target_arch = "x86_64")]
mod control {
    use core::arch::asm;

    pub type Register = u32;

    /// FTZ and DAZ.
    const FLUSH: Register = 1 << 15 | 1 << 6;

    fn read() -> Register {
        let mut register: Register = 0;

        // SAFETY: it writes the four bytes of `register`.
        unsafe {
            asm!("stmxcsr [{}]", in(reg) &raw mut register, options(nostack, preserves_flags));
        }
        register
    }

    pub fn restore(register: Register) {
        // SAFETY: it reads the four bytes of `register`, which sets no reserved bit. For the mode
        // see `FlushDenormals`.
        unsafe {
            asm!(
                "ldmxcsr [{}]",
                in(reg) &raw const register,
                options(nostack, readonly)
            );
        }
    }

    pub fn flush() -> Register {
        let previous = read();

        restore(previous | FLUSH);
        previous
    }
}

#[cfg(target_arch = "aarch64")]
mod control {
    use core::arch::asm;

    pub type Register = u64;

    /// FZ.
    const FLUSH: Register = 1 << 24;

    fn read() -> Register {
        let register;

        // SAFETY: it only reads a register.
        unsafe {
            asm!("mrs {}, fpcr", out(reg) register, options(nomem, nostack, preserves_flags));
        }
        register
    }

    pub fn restore(register: Register) {
        // SAFETY: `register` sets no reserved bit. For the mode see `FlushDenormals`.
        unsafe {
            asm!("msr fpcr, {}", in(reg) register, options(nostack, preserves_flags));
        }
    }

    pub fn flush() -> Register {
        let previous = read();

        restore(previous | FLUSH);
        previous
    }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
mod control {
    pub type Register = ();

    pub const fn restore((): Register) {}

    pub const fn flush() -> Register {}
}

/// Rust assumes the default float mode, so this is formally undefined behavior. In practice only
/// denormal results change.
pub struct FlushDenormals {
    previous: control::Register,
}

impl FlushDenormals {
    #[must_use]
    pub fn begin() -> Self {
        Self {
            previous: control::flush(),
        }
    }
}

impl Drop for FlushDenormals {
    fn drop(&mut self) {
        control::restore(self.previous);
    }
}

#[cfg(all(test, any(target_arch = "x86_64", target_arch = "aarch64")))]
mod tests {
    use core::hint::black_box;

    use rstest::rstest;

    use super::FlushDenormals;

    fn halved_smallest_normal() -> f32 {
        black_box(f32::MIN_POSITIVE) * black_box(0.5)
    }

    #[rstest]
    fn denormals_flush_to_zero_only_while_the_guard_lives() {
        assert!(halved_smallest_normal().is_subnormal());

        {
            let _flushing = FlushDenormals::begin();

            assert_eq!(halved_smallest_normal(), 0.0);
        }

        assert!(halved_smallest_normal().is_subnormal());
    }
}
