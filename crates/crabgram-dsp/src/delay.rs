//! The input heard so far, read back at any distance.

use core::hint;

use crabgram::anagram::FRAMES;

/// One per page.
const PAGE_SAMPLES: usize = 1024;

/// The last `LONGEST` input samples at least, by the frame they arrived at.
///
/// A type that is generic over `LONGEST` adds the bound `[(); LONGEST.next_power_of_two()]:`.
#[derive(Clone, Debug)]
pub struct DelayLine<const LONGEST: usize>
where
    [(); LONGEST.next_power_of_two()]:,
{
    /// Frame `n` at `n & MASK`.
    samples: Box<[f32; LONGEST.next_power_of_two()]>,
    written: usize,
}

impl<const LONGEST: usize> Default for DelayLine<LONGEST>
where
    [(); LONGEST.next_power_of_two()]:,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<const LONGEST: usize> DelayLine<LONGEST>
where
    [(); LONGEST.next_power_of_two()]:,
{
    const LENGTH: usize = LONGEST.next_power_of_two();

    const MASK: usize = Self::LENGTH - 1;

    /// An empty line, every page of its memory touched already.
    #[must_use]
    #[expect(clippy::missing_panics_doc, reason = "the lengths are the same")]
    pub fn new() -> Self {
        let mut samples: Box<[f32; LONGEST.next_power_of_two()]> = vec![0.0; Self::LENGTH]
            .into_boxed_slice()
            .try_into()
            .expect("the slice has the length of the array");

        if !cfg!(miri) {
            samples
                .iter_mut()
                .step_by(PAGE_SAMPLES)
                .for_each(|sample| *sample = hint::black_box(0.0));
        }

        Self {
            samples,
            written: 0,
        }
    }

    /// Writes one sample and gives the frame it arrived at.
    pub fn push(&mut self, sample: f32) -> usize {
        let frame = self.written;

        self.samples[frame & Self::MASK] = sample;
        self.written += 1;
        frame
    }

    /// Writes `samples` and gives the frame the first of them arrived at. It touches ahead what
    /// the block after next overwrites.
    ///
    /// # Panics
    ///
    /// If the line is shorter than `N`.
    pub fn extend<const N: usize>(&mut self, samples: &[f32; N]) -> usize {
        let frame = self.written;
        let offset = frame & Self::MASK;

        prefetch_for_write(&raw const self.samples[(frame + 2 * N) & Self::MASK]);

        if let Some(slots) = self.samples.get_mut(offset..offset + N) {
            slots.copy_from_slice(samples);
        } else {
            self.wrap(offset, samples);
        }

        self.written += N;
        frame
    }

    /// Writes `samples` from `offset` on, wrapping around.
    #[cold]
    #[inline(never)]
    fn wrap(&mut self, offset: usize, samples: &[f32]) {
        let (tail, head) = samples.split_at(Self::LENGTH - offset);

        self.samples[offset..].copy_from_slice(tail);
        self.samples[..head.len()].copy_from_slice(head);
    }

    /// Asks the cache for `frame` and the block of frames that ends with it.
    pub fn prefetch_back(&self, frame: usize) {
        for frame in [frame, frame.saturating_sub(FRAMES - 1)] {
            prefetch_for_read(&raw const self.samples[frame & Self::MASK]);
        }
    }

    /// The number of samples written, which is the frame of the next one.
    #[must_use]
    pub const fn written(&self) -> usize {
        self.written
    }

    /// The sample that arrived at `frame`: silence when it is not yet written or no longer held.
    #[must_use]
    pub fn at(&self, frame: usize) -> f32 {
        let held = frame < self.written && self.written - frame <= Self::LENGTH;

        if held {
            self.samples[frame & Self::MASK]
        } else {
            0.0
        }
    }
}

/// Asks the cache for the line of `sample`, to be written soon.
#[cfg(target_arch = "aarch64")]
#[inline]
fn prefetch_for_write(sample: *const f32) {
    // SAFETY: a prefetch only hints the cache; it neither reads nor writes `sample`.
    unsafe {
        core::arch::asm!(
            "prfm pstl2keep, [{sample}]",
            sample = in(reg) sample,
            options(nostack, preserves_flags, readonly),
        );
    }
}

#[cfg(not(target_arch = "aarch64"))]
const fn prefetch_for_write(_: *const f32) {}

/// Asks the cache for the line of `sample`, to be read soon.
#[cfg(target_arch = "aarch64")]
#[inline]
fn prefetch_for_read(sample: *const f32) {
    // SAFETY: a prefetch only hints the cache; it neither reads nor writes `sample`.
    unsafe {
        core::arch::asm!(
            "prfm pldl1keep, [{sample}]",
            sample = in(reg) sample,
            options(nostack, preserves_flags, readonly),
        );
    }
}

#[cfg(not(target_arch = "aarch64"))]
const fn prefetch_for_read(_: *const f32) {}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn a_frame_reads_back_until_it_is_overwritten() {
        let mut line = DelayLine::<6>::new();

        (0..8).for_each(|frame| {
            line.push(frame as f32 + 1.0);
        });

        assert_eq!(
            (0..9).map(|frame| line.at(frame)).collect::<Vec<_>>(),
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 0.0]
        );

        line.push(9.0);

        assert_eq!([line.at(0), line.at(1), line.at(8)], [0.0, 2.0, 9.0]);
    }

    #[rstest]
    fn a_block_wraps_around_the_end() {
        let mut line = DelayLine::<8>::new();

        line.extend(&[1.0, 2.0, 3.0]);
        line.extend(&[4.0, 5.0, 6.0]);
        line.extend(&[7.0, 8.0, 9.0]);

        assert_eq!(
            (0..10).map(|frame| line.at(frame)).collect::<Vec<_>>(),
            [0.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 0.0]
        );
    }

    #[rstest]
    fn extend_gives_the_frame_of_the_first_sample() {
        let mut line = DelayLine::<4>::new();

        assert_eq!(line.extend(&[0.5, 0.25, 0.125]), 0);
        assert_eq!([line.at(0), line.at(2)], [0.5, 0.125]);
        assert_eq!(line.extend(&[1.0]), 3);
    }

    #[rstest]
    fn push_gives_the_frame_of_the_sample() {
        let mut line = DelayLine::<4>::new();

        assert_eq!([line.push(0.5), line.push(0.25)], [0, 1]);
        assert_eq!(line.written(), 2);
    }
}
