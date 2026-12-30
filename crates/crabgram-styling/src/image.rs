use core::num::NonZeroU32;

use crate::model::{getters, setters};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Alignment {
    TopLeft,
    TopMid,
    TopRight,
    LeftMid,
    Center,
    RightMid,
    BottomLeft,
    BottomMid,
    BottomRight,
}

impl Alignment {
    pub(crate) const fn curie(self) -> &'static str {
        match self {
            Self::TopLeft => "dgcs:alignTopLeft",
            Self::TopMid => "dgcs:alignTopMid",
            Self::TopRight => "dgcs:alignTopRight",
            Self::LeftMid => "dgcs:alignLeftMid",
            Self::Center => "dgcs:alignCenter",
            Self::RightMid => "dgcs:alignRightMid",
            Self::BottomLeft => "dgcs:alignBottomLeft",
            Self::BottomMid => "dgcs:alignBottomMid",
            Self::BottomRight => "dgcs:alignBottomRight",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Image {
    pub(crate) path: String,
    pub(crate) alignment: Option<Alignment>,
    pub(crate) offset: (i32, i32),
}

impl Image {
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            alignment: None,
            offset: (0, 0),
        }
    }

    getters! {
        /// Relative to the Turtle file.
        const path -> &str = |it| it.path.as_str();

        const alignment -> Option<Alignment> = |it| it.alignment;

        /// Right and down.
        const offset -> (i32, i32) = |it| it.offset;
    }

    setters! {
        with_alignment(alignment: Alignment) => alignment = Some(alignment);

        with_offset(x: i32, y: i32) => offset = (x, y);
    }
}

impl From<&str> for Image {
    fn from(path: &str) -> Self {
        Self::new(path)
    }
}

impl From<String> for Image {
    fn from(path: String) -> Self {
        Self::new(path)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    #[must_use]
    pub(crate) const fn arrangement(self) -> &'static str {
        match self {
            Self::Horizontal => "side by side",
            Self::Vertical => "one above the other",
        }
    }

    #[must_use]
    pub(crate) const fn extent(self) -> &'static str {
        match self {
            Self::Horizontal => "wide",
            Self::Vertical => "high",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Frame {
    pub(crate) axis: Axis,
    pub(crate) size: u32,
}

impl Frame {
    getters! {
        const axis -> Axis = |it| it.axis;

        const size -> u32 = |it| it.size;
    }

    #[must_use]
    pub const fn horizontal(size: NonZeroU32) -> Self {
        Self {
            axis: Axis::Horizontal,
            size: size.get(),
        }
    }

    #[must_use]
    pub const fn vertical(size: NonZeroU32) -> Self {
        Self {
            axis: Axis::Vertical,
            size: size.get(),
        }
    }

    #[must_use]
    pub const fn within(self, (width, height): (u32, u32)) -> (u32, u32) {
        match self.axis {
            Axis::Horizontal => (self.size, height),
            Axis::Vertical => (width, self.size),
        }
    }
}

/// Frames run from minimum to maximum for a control, on then off for the bypass.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Sprite {
    pub(crate) path: String,
    pub(crate) position: (u32, u32),
    pub(crate) frame: Frame,
}

impl Sprite {
    #[must_use]
    pub fn new(path: impl Into<String>, frame: Frame) -> Self {
        Self {
            path: path.into(),
            position: (0, 0),
            frame,
        }
    }

    getters! {
        const path -> &str = |it| it.path.as_str();

        /// The top left corner in the block image.
        const position -> (u32, u32) = |it| it.position;

        const frame -> Frame = |it| it.frame;
    }

    setters! {
        with_position(x: u32, y: u32) => position = (x, y);
    }
}
