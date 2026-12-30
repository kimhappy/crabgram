use crate::anagram::FRAMES;

/// Its fourth power, summed over any window, still fits an `f32`.
const LOUDEST: f32 = 1.0e6;

fn audible(samples: [f32; FRAMES]) -> [f32; FRAMES] {
    samples.map(|sample| if sample.abs() <= LOUDEST { sample } else { 0.0 })
}

pub fn crossed(inputs: &[*mut f32], outputs: &[*mut f32]) -> bool {
    inputs
        .iter()
        .zip(outputs)
        .any(|(input, output)| input != output && outputs.contains(input))
}

#[derive(Clone, Copy)]
pub struct Inputs<'a>(&'a [*mut f32]);

impl<'a> Inputs<'a> {
    /// # Safety
    ///
    /// Every pointer must be to [`FRAMES`] samples valid for `'a`.
    pub const unsafe fn new(pointers: &'a [*mut f32]) -> Self {
        Self(pointers)
    }
}

pub struct Outputs<'a>(&'a [*mut f32]);

#[allow(
    clippy::needless_pass_by_ref_mut,
    reason = "the pointers are shared, so `&mut self` is what keeps the references exclusive"
)]
impl<'a> Outputs<'a> {
    /// # Safety
    ///
    /// Every pointer must be to [`FRAMES`] samples valid for reads and writes for `'a`, apart from
    /// one another and used by nothing else but the [`Inputs`] of [`copy_from`](Self::copy_from).
    pub const unsafe fn new(pointers: &'a [*mut f32]) -> Self {
        Self(pointers)
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn reborrow(&mut self) -> Outputs<'_> {
        Outputs(self.0)
    }

    /// # Safety
    ///
    /// There must be `N` channels.
    pub unsafe fn exact<const N: usize>(&mut self) -> [&mut [f32; FRAMES]; N] {
        debug_assert_eq!(self.len(), N, "`N` is the channel count");

        // SAFETY: the caller makes `N` the channel count.
        let pointers: [*mut f32; N] = unsafe { self.0.try_into().unwrap_unchecked() };

        pointers.map(|pointer| {
            // SAFETY: by `new`, valid and apart, and `&mut self` is borrowed as long as they are.
            unsafe { &mut *pointer.cast() }
        })
    }

    pub fn iter_mut(&mut self) -> impl ExactSizeIterator<Item = &mut [f32; FRAMES]> {
        self.0.iter().map(|&pointer| {
            // SAFETY: by `new`, valid and apart, and `&mut self` is borrowed as long as they are.
            unsafe { &mut *pointer.cast() }
        })
    }

    pub fn copy_from(&mut self, inputs: &Inputs<'_>, crossed: bool, scratch: &mut [[f32; FRAMES]]) {
        let outputs = self.0;
        let read = |channel: usize| {
            // SAFETY: by `Inputs::new`, valid.
            audible(unsafe { inputs.0[channel].cast::<[f32; FRAMES]>().read() })
        };
        let write = |channel: usize, samples: [f32; FRAMES]| {
            // SAFETY: by `new`, valid, and `&mut self` leaves no reference to it.
            unsafe { outputs[channel].cast::<[f32; FRAMES]>().write(samples) };
        };

        debug_assert_eq!(
            crossed,
            self::crossed(inputs.0, outputs),
            "`crossed` is that of `inputs`"
        );

        if crossed {
            (0..outputs.len()).for_each(|channel| scratch[channel] = read(channel));
            (0..outputs.len()).for_each(|channel| write(channel, scratch[channel]));
        } else {
            (0..outputs.len()).for_each(|channel| write(channel, read(channel)));
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{FRAMES, Inputs, LOUDEST, Outputs};

    type Buffer = [f32; FRAMES];

    fn ramp(offset: f32) -> Buffer {
        core::array::from_fn(|index| offset + index as f32)
    }

    fn pointers<const N: usize>(buffers: &mut [Buffer; N]) -> [*mut f32; N] {
        buffers.each_mut().map(|buffer| buffer.as_mut_ptr())
    }

    fn copy<const N: usize>(buffers: &mut [Buffer; N], inputs: &[usize], outputs: &[usize]) {
        let pointers = pointers(buffers);
        let pick = |channels: &[usize]| channels.iter().map(|&it| pointers[it]).collect::<Vec<_>>();
        let (inputs, outputs) = (pick(inputs), pick(outputs));
        let mut scratch = vec![[0.0; FRAMES]; outputs.len()];

        // SAFETY: the buffers are live, and the outputs distinct.
        let (inputs, mut outputs) = unsafe { (Inputs::new(&inputs), Outputs::new(&outputs)) };
        outputs.copy_from(&inputs, super::crossed(inputs.0, outputs.0), &mut scratch);
    }

    #[rstest]
    fn disjoint_buffers_are_copied() {
        let mut buffers = [ramp(0.0), ramp(100.0), [0.0; FRAMES], [0.0; FRAMES]];

        copy(&mut buffers, &[0, 1], &[2, 3]);

        assert_eq!(buffers[2..], [ramp(0.0), ramp(100.0)]);
    }

    #[rstest]
    fn an_input_that_is_its_output_stays() {
        let mut buffers = [ramp(5.0)];

        copy(&mut buffers, &[0], &[0]);

        assert_eq!(buffers, [ramp(5.0)]);
    }

    #[rstest]
    fn swapped_buffers_are_read_before_they_are_written() {
        let mut buffers = [ramp(0.0), ramp(100.0)];

        copy(&mut buffers, &[0, 1], &[1, 0]);

        assert_eq!(buffers, [ramp(100.0), ramp(0.0)]);
    }

    #[rstest]
    fn a_chain_of_shared_buffers_keeps_every_input_intact() {
        let mut buffers = [ramp(0.0), ramp(100.0), ramp(200.0)];

        copy(&mut buffers, &[0, 1], &[1, 2]);

        assert_eq!(buffers, [ramp(0.0), ramp(0.0), ramp(100.0)]);
    }

    #[rstest]
    fn a_sample_that_is_not_finite_becomes_silence() {
        let mut buffers = [ramp(0.0), ramp(100.0)];

        buffers[0][3] = f32::NAN;
        buffers[1][5] = f32::INFINITY;
        buffers[1][7] = f32::NEG_INFINITY;

        let mut expected = [ramp(0.0), ramp(100.0)];

        expected[0][3] = 0.0;
        expected[1][5] = 0.0;
        expected[1][7] = 0.0;

        copy(&mut buffers, &[0, 1], &[0, 1]);

        assert_eq!(buffers, expected);
    }

    #[rstest]
    #[case::the_loudest(LOUDEST, LOUDEST)]
    #[case::past_the_loudest(LOUDEST.next_up(), 0.0)]
    #[case::the_largest_number(f32::MAX, 0.0)]
    fn a_sample_too_loud_to_be_audio_becomes_silence(#[case] sample: f32, #[case] heard: f32) {
        let mut buffers = [[sample, -sample].repeat(FRAMES / 2).try_into().unwrap()];

        copy(&mut buffers, &[0], &[0]);

        assert_eq!(buffers[0].map(f32::abs), [heard; FRAMES]);
    }

    #[rstest]
    fn a_copied_sample_that_is_not_finite_becomes_silence() {
        let mut buffers = [ramp(0.0), [0.0; FRAMES]];

        buffers[0][0] = f32::NAN;
        copy(&mut buffers, &[0], &[1]);

        assert_eq!(buffers[1][0], 0.0);
        assert_eq!(buffers[1][1..], ramp(0.0)[1..]);
    }

    #[rstest]
    fn buffers_are_the_outputs_in_order() {
        let mut buffers = [ramp(0.0), ramp(100.0)];
        let pointers = pointers(&mut buffers);

        // SAFETY: two distinct live buffers.
        let mut outputs = unsafe { Outputs::new(&pointers) };
        // SAFETY: there are two channels.
        let [left, right] = unsafe { outputs.exact() };

        left[0] = -1.0;
        right[0] = -2.0;

        assert_eq!(outputs.len(), 2);
        assert_eq!((buffers[0][0], buffers[1][0]), (-1.0, -2.0));
    }

    #[rstest]
    fn iterating_visits_each_channel_once() {
        let mut buffers = [ramp(0.0), ramp(100.0)];
        let pointers = pointers(&mut buffers);

        // SAFETY: two distinct live buffers.
        let mut outputs = unsafe { Outputs::new(&pointers) };

        outputs
            .iter_mut()
            .enumerate()
            .for_each(|(channel, buffer)| buffer.fill(channel as f32));

        assert_eq!(buffers, [[0.0; FRAMES], [1.0; FRAMES]]);
    }
}
