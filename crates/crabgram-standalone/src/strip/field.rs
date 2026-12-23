//! The boxes of the strip and where they sit.

use std::borrow::Cow;

use crate::{
    audio::{Dir, PluginChannel},
    render::look::Area,
    strip::ContentPoint,
};

pub const ROW_HEIGHT_OF_STRIP: f32 = 44.0;
pub const BOX_TOP: f32 = 6.0;
pub const BOX_HEIGHT: f32 = 32.0;
pub const DEVICE_LEFT: f32 = 16.0;
const DEVICE_WIDTH: f32 = 250.0;
const DEVICE_NAME_OFFSET: f32 = 96.0;
pub const RATE_LEFT: f32 = 278.0;
const RATE_WIDTH: f32 = 128.0;
const RATE_NAME_OFFSET: f32 = 64.0;
pub const BUFFER_LEFT: f32 = 418.0;
const BUFFER_WIDTH: f32 = 130.0;
const BUFFER_NAME_OFFSET: f32 = 82.0;
const CHANNELS_LEFT: f32 = 560.0;
const CHANNEL_PITCH: f32 = 102.0;
const CHANNEL_WIDTH: f32 = 90.0;
const CHANNEL_NAME_OFFSET: f32 = 54.0;
const SCALE_WIDTH: f32 = 110.0;
const SCALE_NAME_OFFSET: f32 = 76.0;
const BPM_WIDTH: f32 = 150.0;
const BPM_NAME_OFFSET: f32 = 58.0;

/// Room between the scale and the tempo box.
const BOX_GAP: f32 = 12.0;

/// Distance from a box's right edge to the end of its value.
const VALUE_MARGIN: f32 = 10.0;

/// Width of `-` and `+` in the tempo box.
pub const STEP_WIDTH: f32 = 30.0;

/// A box of the strip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Field {
    Device(Dir),
    Rate(Dir),
    Buffer(Dir),
    Channel(Dir, PluginChannel),
    Scale,
    Bpm,
}

/// Top edge of the boxes of strip row `row`.
pub const fn row_top(row: usize) -> f32 {
    BOX_TOP + ROW_HEIGHT_OF_STRIP * row as f32
}

/// Where a box sits in the strip, and where its value starts.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    /// Distance from `left` to the value, right of the caption.
    pub name_offset: f32,
    /// Width of the value.
    pub room: f32,
}

impl Shape {
    pub fn contains(self, point: ContentPoint) -> bool {
        Area::new(self.left, self.top, self.width, BOX_HEIGHT).contains(point)
    }
}

impl Field {
    /// The box, given the number of channel boxes.
    pub fn shape(self, channel_boxes: usize) -> Shape {
        let right = CHANNELS_LEFT + CHANNEL_PITCH * channel_boxes as f32;
        let (row, left, width, name_offset) = match self {
            Self::Device(dir) => (dir.index(), DEVICE_LEFT, DEVICE_WIDTH, DEVICE_NAME_OFFSET),
            Self::Rate(dir) => (dir.index(), RATE_LEFT, RATE_WIDTH, RATE_NAME_OFFSET),
            Self::Buffer(dir) => (dir.index(), BUFFER_LEFT, BUFFER_WIDTH, BUFFER_NAME_OFFSET),
            Self::Channel(dir, PluginChannel(channel)) => (
                dir.index(),
                CHANNEL_PITCH.mul_add(channel as f32, CHANNELS_LEFT),
                CHANNEL_WIDTH,
                CHANNEL_NAME_OFFSET,
            ),
            Self::Scale => (0, right, SCALE_WIDTH, SCALE_NAME_OFFSET),
            Self::Bpm => (0, right + SCALE_WIDTH + BOX_GAP, BPM_WIDTH, BPM_NAME_OFFSET),
        };
        let right_margin = match self {
            Self::Bpm => 2.0 * STEP_WIDTH,
            _ => VALUE_MARGIN,
        };

        Shape {
            left,
            top: row_top(row),
            width,
            name_offset,
            room: width - name_offset - right_margin,
        }
    }

    pub fn caption(self) -> Cow<'static, str> {
        match self {
            Self::Device(Dir::Input) => "INPUT".into(),
            Self::Device(Dir::Output) => "OUTPUT".into(),
            Self::Rate(_) => "RATE".into(),
            Self::Buffer(_) => "BUFFER".into(),
            Self::Channel(_, PluginChannel(channel)) => format!("CH{}", channel + 1).into(),
            Self::Scale => "SCALE".into(),
            Self::Bpm => "BPM".into(),
        }
    }
}
