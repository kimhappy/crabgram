//! What a pick in the strip changes.

use crate::{
    audio,
    audio::{DeviceChannel, Dir, Pick, PluginChannel},
    strip::field::Field,
};

pub const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    /// `None` for silence.
    Input(Option<Pick>),
    Output(Pick),
    Rate(Dir, u32),
    Buffer(Dir, Option<u32>),
    Channel {
        dir: Dir,
        plugin: PluginChannel,
        device: DeviceChannel,
    },
    /// An index into the scales.
    Scale(usize),
    Bpm(u16),
}

impl Change {
    /// The scale this picks, if any.
    #[must_use]
    pub const fn scale(&self) -> Option<f32> {
        match *self {
            Self::Scale(index) => Some(SCALES[index]),
            _ => None,
        }
    }

    pub const fn field(&self) -> Field {
        match *self {
            Self::Input(_) => Field::Device(Dir::Input),
            Self::Output(_) => Field::Device(Dir::Output),
            Self::Rate(dir, _) => Field::Rate(dir),
            Self::Buffer(dir, _) => Field::Buffer(dir),
            Self::Channel { dir, plugin, .. } => Field::Channel(dir, plugin),
            Self::Scale(_) => Field::Scale,
            Self::Bpm(_) => Field::Bpm,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Input(None) => "Off".to_owned(),
            Self::Input(Some(pick)) | Self::Output(pick) => pick.to_string(),
            Self::Rate(_, rate) => rate.to_string(),
            Self::Buffer(_, buffer) => audio::buffer_label(*buffer),
            Self::Channel {
                device: DeviceChannel(device),
                ..
            } => (device + 1).to_string(),
            Self::Scale(index) => format!("{}x", SCALES[*index]),
            Self::Bpm(bpm) => bpm.to_string(),
        }
    }

    #[must_use]
    pub const fn restarts_audio(&self) -> bool {
        !matches!(self, Self::Scale(_) | Self::Bpm(_))
    }
}
