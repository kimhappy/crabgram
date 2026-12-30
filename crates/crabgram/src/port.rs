//! Port order: audio inputs, audio outputs, enabled, reset, controls in field order, tempo.

use core::ops::Range;
use std::borrow::Cow;

use crate::{Control, Controls, Plugin};

pub(crate) const ENABLED: &str = "lv2_enabled";
pub(crate) const RESET: &str = "reset";
pub(crate) const TEMPO: &str = "lv2_bpm";
pub(crate) const AUDIO_IN: &str = "lv2_audio_in_";
pub(crate) const AUDIO_OUT: &str = "lv2_audio_out_";

/// Channels count from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    AudioIn(u32),
    AudioOut(u32),
    Enabled,
    Reset,
    Control(Control),
    Tempo,
}

impl Role {
    #[must_use]
    pub fn symbol(self) -> Cow<'static, str> {
        match self {
            Self::AudioIn(channel) => Cow::Owned(format!("{AUDIO_IN}{}", channel + 1)),
            Self::AudioOut(channel) => Cow::Owned(format!("{AUDIO_OUT}{}", channel + 1)),
            Self::Enabled => Cow::Borrowed(ENABLED),
            Self::Reset => Cow::Borrowed(RESET),
            Self::Control(control) => Cow::Borrowed(control.symbol()),
            Self::Tempo => Cow::Borrowed(TEMPO),
        }
    }

    #[must_use]
    pub fn name(self) -> Cow<'static, str> {
        match self {
            Self::AudioIn(channel) => Cow::Owned(format!("Audio Input {}", channel + 1)),
            Self::AudioOut(channel) => Cow::Owned(format!("Audio Output {}", channel + 1)),
            Self::Enabled => Cow::Borrowed("Enabled"),
            Self::Reset => Cow::Borrowed("Reset"),
            Self::Control(control) => Cow::Borrowed(control.name()),
            Self::Tempo => Cow::Borrowed("BPM"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Layout {
    channels: u32,
    controls: u32,
}

impl Layout {
    #[must_use]
    pub const fn new(channels: u32, controls: u32) -> Self {
        Self { channels, controls }
    }

    #[must_use]
    pub const fn channels(self) -> u32 {
        self.channels
    }

    #[cfg(feature = "testing")]
    pub(crate) const fn controls(self) -> u32 {
        self.controls
    }

    #[must_use]
    pub const fn of<P: Plugin>() -> Self {
        Self::new(P::INFO.channels(), P::Controls::CONTROLS.len() as u32)
    }

    #[must_use]
    pub const fn audio_in(self, channel: u32) -> u32 {
        channel
    }

    #[must_use]
    pub const fn audio_out(self, channel: u32) -> u32 {
        self.channels + channel
    }

    #[must_use]
    pub const fn enabled(self) -> u32 {
        2 * self.channels
    }

    #[must_use]
    pub const fn reset(self) -> u32 {
        self.enabled() + 1
    }

    #[must_use]
    pub const fn control(self, position: u32) -> u32 {
        self.reset() + 1 + position
    }

    /// The inverse of [`control`](Self::control).
    #[must_use]
    pub const fn position(self, index: u32) -> Option<u32> {
        match index.checked_sub(self.control(0)) {
            Some(position) if position < self.controls => Some(position),
            _ => None,
        }
    }

    pub(crate) const fn audio_inputs(self) -> Range<u32> {
        self.audio_in(0)..self.audio_out(0)
    }

    pub(crate) const fn audio_outputs(self) -> Range<u32> {
        self.audio_out(0)..self.enabled()
    }

    pub(crate) const fn control_ports(self) -> Range<u32> {
        self.control(0)..self.tempo()
    }

    #[must_use]
    pub const fn tempo(self) -> u32 {
        self.control(self.controls)
    }

    #[must_use]
    pub const fn count(self) -> u32 {
        self.tempo() + 1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    index: u32,
    role: Role,
}

impl Port {
    #[must_use]
    pub const fn index(&self) -> u32 {
        self.index
    }

    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }
}

#[must_use]
pub fn ports<P: Plugin>() -> Vec<Port> {
    let layout = Layout::of::<P>();
    let channels = 0..layout.channels;

    channels
        .clone()
        .map(|channel| (layout.audio_in(channel), Role::AudioIn(channel)))
        .chain(channels.map(|channel| (layout.audio_out(channel), Role::AudioOut(channel))))
        .chain([
            (layout.enabled(), Role::Enabled),
            (layout.reset(), Role::Reset),
        ])
        .chain(
            P::Controls::CONTROLS
                .iter()
                .zip(0..)
                .map(|(control, position)| (layout.control(position), Role::Control(*control))),
        )
        .chain([(layout.tempo(), Role::Tempo)])
        .map(|(index, role)| Port { index, role })
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::Layout;

    #[rstest]
    fn the_layout_places_every_port() {
        let layout = Layout::new(2, 3);

        assert_eq!((layout.audio_in(1), layout.audio_out(1)), (1, 3));
        assert_eq!((layout.reset(), layout.count()), (5, 10));
    }
}
