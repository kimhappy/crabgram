use core::marker::PhantomData;

use crate::{
    Field, Plugin, Value,
    access::{Requestable, Stateful, Writable},
    anagram::FRAMES,
    channels::Outputs,
    port::Layout,
    runtime::host::Requests,
};

#[derive(Clone, Copy)]
pub struct Status {
    pub enabled: bool,
    pub reset: bool,
    pub activated: bool,
    pub bpm: f32,
}

pub struct Context<'a, P: Plugin> {
    outputs: Outputs<'a>,
    status: Status,
    requests: &'a Requests,
    values: &'a mut [f32],
    plugin: PhantomData<P>,
}

impl<'a, P: Plugin> Context<'a, P> {
    /// # Safety
    ///
    /// `outputs` must hold [`P::CHANNELS`](crate::Counts::CHANNELS) channels.
    pub(crate) unsafe fn new(
        outputs: Outputs<'a>,
        status: Status,
        requests: &'a Requests,
        values: &'a mut [f32],
    ) -> Self {
        debug_assert_eq!(outputs.len(), P::CHANNELS, "one output per channel");

        Self {
            outputs,
            status,
            requests,
            values,
            plugin: PhantomData,
        }
    }

    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.status.enabled
    }

    /// After activation, a preset change or another reset: clear all state.
    #[must_use]
    pub const fn is_reset(&self) -> bool {
        self.status.reset
    }

    /// The first block since activation, also a reset. Only for skipping a fade.
    #[must_use]
    pub const fn is_activated(&self) -> bool {
        self.status.activated
    }

    /// The host tempo, clamped to 40..=300; NaN reads as [`MIN_BPM`](crate::anagram::MIN_BPM).
    #[must_use]
    pub const fn bpm(&self) -> f32 {
        self.status.bpm
    }

    const fn port(position: usize) -> u32 {
        Layout::of::<P>().control(position as u32)
    }

    /// Clamped to the range of `field`; the next block's `controls` hold it.
    pub fn write<A: Writable, V: Value>(&mut self, field: Field<P::Controls, A, V>, value: V) {
        self.values[field.position()] = field.control().clamp(value.to_port());
    }

    /// Call it on every block: the host gets a state again only after a refusal or a reset.
    pub fn set_state<A: Stateful, V>(&mut self, field: Field<P::Controls, A, V>, state: A::State) {
        let position = field.position();
        let _ = self
            .requests
            .update_state(position, Self::port(position), state.into());
    }

    /// Call it on every block: the host gets a `value`, clamped to range, again only after a
    /// refusal, a move of the input or a reset.
    pub fn request_change<A: Requestable, V: Value>(
        &mut self,
        field: Field<P::Controls, A, V>,
        value: V,
    ) {
        let position = field.position();
        let _ = self.requests.request_change(
            position,
            Self::port(position),
            field.control().quantize(value.to_port()),
            self.values[position],
        );
    }
}

impl<P: Plugin> Context<'_, P>
where
    [(); P::CHANNELS]:,
{
    /// The input, to be overwritten. A sample not finite or over 120 dBFS reads as zero.
    pub fn buffers(&mut self) -> [&mut [f32; FRAMES]; P::CHANNELS] {
        // SAFETY: `new` takes one output per channel.
        unsafe { self.outputs.exact() }
    }
}
