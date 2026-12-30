use core::{marker::PhantomData, ops::Range};

use crate::{
    Controls, Plugin,
    anagram::{MAX_BPM, MIN_BPM},
    channels::{Inputs, Outputs},
    port::Layout,
};

#[inline]
fn slice(ports: &[*mut f32], indices: Range<u32>) -> &[*mut f32] {
    &ports[indices.start as usize..indices.end as usize]
}

pub(super) fn inputs<P: Plugin>(ports: &[*mut f32]) -> &[*mut f32] {
    slice(ports, Layout::of::<P>().audio_inputs())
}

pub(super) fn outputs<P: Plugin>(ports: &[*mut f32]) -> &[*mut f32] {
    slice(ports, Layout::of::<P>().audio_outputs())
}

fn controls<P: Plugin>(ports: &[*mut f32]) -> &[*mut f32] {
    slice(ports, Layout::of::<P>().control_ports())
}

pub(super) struct Live<'a, P: Plugin> {
    ports: &'a [*mut f32],
    plugin: PhantomData<fn() -> P>,
}

impl<'a, P: Plugin> Live<'a, P> {
    /// # Safety
    ///
    /// Every port but the audio must point to an `f32` valid for `'a`, an output also for writes.
    pub(super) const unsafe fn new(ports: &'a [*mut f32]) -> Self {
        Self {
            ports,
            plugin: PhantomData,
        }
    }

    /// # Safety
    ///
    /// The audio ports must meet the contracts of [`Inputs::new`] and [`Outputs::new`].
    pub(super) unsafe fn audio(&self) -> (Inputs<'a>, Outputs<'a>) {
        // SAFETY: as this function requires.
        unsafe {
            (
                Inputs::new(inputs::<P>(self.ports)),
                Outputs::new(outputs::<P>(self.ports)),
            )
        }
    }

    const fn read(&self, port: u32) -> f32 {
        // SAFETY: by `new`; no caller asks for an audio port.
        unsafe { self.ports[port as usize].read() }
    }

    pub(super) fn reset_held(&self) -> bool {
        self.read(Layout::of::<P>().reset()) > 0.0
    }

    pub(super) fn enabled(&self) -> bool {
        self.read(Layout::of::<P>().enabled()) > 0.0
    }

    pub(super) const fn bpm(&self) -> f32 {
        self.read(Layout::of::<P>().tempo())
            .max(MIN_BPM)
            .min(MAX_BPM)
    }

    pub(super) fn read_inputs(&self, values: &mut [f32]) {
        P::Controls::CONTROLS
            .iter()
            .zip(values)
            .zip(controls::<P>(self.ports))
            .filter(|((control, _), _)| !control.is_output())
            .for_each(|((_, value), port)| {
                // SAFETY: by `new`.
                *value = unsafe { port.read() };
            });
    }

    pub(super) fn write_outputs(&self, values: &[f32]) {
        P::Controls::CONTROLS
            .iter()
            .zip(values)
            .zip(controls::<P>(self.ports))
            .filter(|((control, _), _)| control.is_output())
            .for_each(|((_, value), port)| {
                // SAFETY: by `new`.
                unsafe { port.write(*value) };
            });
    }
}
