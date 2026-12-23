//! How an image is cut into frames, and why one does not fit.

use core::fmt;

use crate::{Axis, Button, Bypass, Frame, host, model::getters};

/// How an image is cut into frames.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Framing {
    /// Any image.
    Free,
    /// Exactly these frames.
    #[non_exhaustive]
    Exact {
        /// The frames.
        cut: Cut,
    },
    /// This many equal frames that split the image along an axis.
    #[non_exhaustive]
    Split {
        /// The axis the frames run along; `None` for the long side of the image.
        axis: Option<Axis>,
        /// How many frames there are.
        frames: u32,
    },
    /// Frames in a row whose size and number follow from the image.
    #[non_exhaustive]
    Strip {
        /// How big one frame is.
        frame: FrameSize,
        /// How many frames there are.
        frames: FrameCount,
    },
}

/// The size of one frame of a [`Framing::Strip`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum FrameSize {
    /// Square frames up to this size, along the long side of the image.
    Square(u32),
    /// Frames of this size along its axis.
    Along(Frame),
    /// Frames of exactly this size, side by side.
    Fixed((u32, u32)),
}

/// The number of frames of a [`Framing::Strip`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum FrameCount {
    /// Any number.
    Any,
    /// Exactly this many.
    Exactly(u32),
    /// This many or more.
    AtLeast(u32),
    /// One up to this many.
    AtMost(u32),
}

impl FrameCount {
    /// One frame per value of a control with `values`, at least two for `None`.
    pub(crate) const fn of(values: Option<u32>) -> Self {
        match values {
            Some(values) => Self::Exactly(values),
            None => Self::AtLeast(2),
        }
    }

    const fn admits(self, frames: u32) -> bool {
        match self {
            Self::Any => true,
            Self::Exactly(count) => frames == count,
            Self::AtLeast(count) => frames >= count,
            Self::AtMost(count) => frames <= count,
        }
    }
}

impl fmt::Display for FrameCount {
    /// The number before `frames`, as in "at least 2".
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Any => write!(formatter, "any number of"),
            Self::Exactly(count) => write!(formatter, "{count}"),
            Self::AtLeast(count) => write!(formatter, "at least {count}"),
            Self::AtMost(count) => write!(formatter, "1 to {count}"),
        }
    }
}

/// Frames an image is cut into.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Cut {
    frame: (u32, u32),
    frames: u32,
    axis: Axis,
}

const fn length(axis: Axis, (width, height): (u32, u32)) -> u32 {
    match axis {
        Axis::Horizontal => width,
        Axis::Vertical => height,
    }
}

const fn long_axis((width, height): (u32, u32)) -> Axis {
    if width >= height {
        Axis::Horizontal
    } else {
        Axis::Vertical
    }
}

impl Cut {
    getters! {
        /// Size of one frame.
        const frame -> (u32, u32) = |it| it.frame;

        /// Number of frames.
        const frames -> u32 = |it| it.frames;

        /// Direction the frames run.
        const axis -> Axis = |it| it.axis;
    }

    /// As many `frame`s as fit along their axis in an image of `size`, at least one.
    fn of(frame: Frame, size: (u32, u32)) -> Self {
        let frames = length(frame.axis, size) / frame.size.max(1);

        Self {
            frame: frame.within(size),
            frames: frames.max(1),
            axis: frame.axis,
        }
    }

    /// `frames` equal frames along `axis` in an image of `size`.
    fn split(axis: Axis, frames: u32, size: (u32, u32)) -> Self {
        Self::of(
            Frame {
                axis,
                size: length(axis, size) / frames.max(1),
            },
            size,
        )
    }

    /// Size of the image the frames tile.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        let (width, height) = self.frame;

        match self.axis {
            Axis::Horizontal => (width.saturating_mul(self.frames), height),
            Axis::Vertical => (width, height.saturating_mul(self.frames)),
        }
    }

    /// Top left corner of frame `index`; an index past the end gives the last frame.
    #[must_use]
    pub fn offset(&self, index: u32) -> (u32, u32) {
        let index = index.min(self.frames.saturating_sub(1));

        match self.axis {
            Axis::Horizontal => (self.frame.0.saturating_mul(index), 0),
            Axis::Vertical => (0, self.frame.1.saturating_mul(index)),
        }
    }
}

/// `frames` after `count`, singular for exactly one.
const fn noun(count: FrameCount) -> &'static str {
    match count {
        FrameCount::Exactly(1) => "frame",
        _ => "frames",
    }
}

impl fmt::Display for Cut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.frame;
        let count = FrameCount::Exactly(self.frames);

        write!(formatter, "{count} {} of {width}x{height}", noun(count))
    }
}

const BYPASS_SWITCH: Cut = Cut {
    frame: host::BYPASS,
    frames: 2,
    axis: Axis::Horizontal,
};

impl Framing {
    /// One frame of `(width, height)`.
    #[must_use]
    pub const fn image(frame: (u32, u32)) -> Self {
        Self::Exact {
            cut: Cut {
                frame,
                frames: 1,
                axis: Axis::Horizontal,
            },
        }
    }

    /// This many frames, side by side.
    #[must_use]
    pub const fn row(frames: u32) -> Self {
        Self::Split {
            axis: Some(Axis::Horizontal),
            frames,
        }
    }

    /// This many frames along the long side of the image.
    #[must_use]
    pub const fn along_long_side(frames: u32) -> Self {
        Self::Split { axis: None, frames }
    }

    /// One screen-sized frame per page, side by side.
    #[must_use]
    pub const fn pages(pages: u32) -> Self {
        Self::Exact {
            cut: Cut {
                frame: host::SCREEN,
                frames: pages,
                axis: Axis::Horizontal,
            },
        }
    }

    /// Two frames of `frame`, on then off.
    #[must_use]
    pub const fn switch(frame: Frame) -> Self {
        Self::Strip {
            frame: FrameSize::Along(frame),
            frames: FrameCount::Exactly(2),
        }
    }

    /// Square control frames up to [`host::CONTROL`], `frames` of them.
    #[must_use]
    pub const fn control(frames: FrameCount) -> Self {
        Self::Strip {
            frame: FrameSize::Square(host::CONTROL),
            frames,
        }
    }

    /// How an image of `size` is cut into frames.
    ///
    /// ```
    /// use crabgram_styling::{Axis, FrameCount, Framing};
    ///
    /// let cut = Framing::control(FrameCount::AtLeast(2)).cut((145, 14645));
    ///
    /// assert_eq!(
    ///     (cut.frame(), cut.frames(), cut.axis()),
    ///     ((145, 145), 101, Axis::Vertical)
    /// );
    /// ```
    #[must_use]
    pub fn cut(self, size: (u32, u32)) -> Cut {
        match self {
            Self::Free => Cut::of(
                Frame {
                    axis: Axis::Horizontal,
                    size: size.0,
                },
                size,
            ),
            Self::Exact { cut } => cut,
            Self::Split { axis, frames } => {
                Cut::split(axis.unwrap_or_else(|| long_axis(size)), frames, size)
            }
            Self::Strip { frame, .. } => match frame {
                FrameSize::Square(_) => Cut::of(
                    Frame {
                        axis: long_axis(size),
                        size: size.0.min(size.1),
                    },
                    size,
                ),
                FrameSize::Along(frame) => Cut::of(frame, size),
                FrameSize::Fixed((width, _)) => Cut::of(
                    Frame {
                        axis: Axis::Horizontal,
                        size: width,
                    },
                    size,
                ),
            },
        }
    }

    /// Whether an image of `size` fits this framing.
    ///
    /// ```
    /// use crabgram_styling::{FrameCount, Framing};
    ///
    /// let knob = Framing::control(FrameCount::Exactly(101));
    ///
    /// assert!(knob.admits((145, 14645)));
    /// assert!(!Framing::control(FrameCount::AtLeast(2)).admits((145, 200)));
    /// ```
    #[must_use]
    pub fn admits(self, size: (u32, u32)) -> bool {
        let cut = self.cut(size);
        let tiled = cut.size() == size;

        match self {
            Self::Free => true,
            Self::Exact { .. } | Self::Split { .. } => tiled,
            Self::Strip { frame, frames } => {
                let sized = match frame {
                    FrameSize::Along(_) => true,
                    FrameSize::Square(largest) => cut.frame.0 <= largest,
                    FrameSize::Fixed(fixed) => cut.frame == fixed,
                };

                tiled && sized && frames.admits(cut.frames)
            }
        }
    }
}

/// Why an image of [`size`](Self::size()) breaks a [`framing`](Self::framing()), from
/// [`Framing::mismatch`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Mismatch {
    framing: Framing,
    size: (u32, u32),
}

impl Mismatch {
    getters! {
        /// The framing the image breaks.
        const framing -> Framing = |it| it.framing;

        /// Width and height of the image.
        const size -> (u32, u32) = |it| it.size;
    }
}

impl fmt::Display for Mismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size;
        let cut = self.framing.cut(self.size);

        write!(formatter, "{width}x{height}")?;

        if matches!(self.framing, Framing::Split { .. } | Framing::Strip { .. }) {
            if cut.size() == self.size {
                write!(formatter, ", cut into {cut}")?;
            } else {
                let (frame_width, frame_height) = cut.frame;

                write!(
                    formatter,
                    ", which frames of {frame_width}x{frame_height} do not tile"
                )?;
            }
        }

        write!(formatter, ", but it needs {}", self.framing)
    }
}

impl Framing {
    /// Why an image of `size` breaks this framing, or `None` when it fits.
    ///
    /// ```
    /// use crabgram_styling::Framing;
    ///
    /// let bar = Framing::image((800, 60));
    ///
    /// assert_eq!(
    ///     bar.mismatch((800, 50)).unwrap().to_string(),
    ///     "800x50, but it needs a 800x60 image"
    /// );
    /// assert!(bar.mismatch((800, 60)).is_none());
    /// ```
    #[must_use]
    pub fn mismatch(self, size: (u32, u32)) -> Option<Mismatch> {
        (!self.admits(size)).then_some(Mismatch {
            framing: self,
            size,
        })
    }
}

impl Button {
    /// Exactly two [`frame`](Self::frame)s running along [`axis`](Self::axis).
    ///
    /// ```
    /// use crabgram_styling::{Button, Framing};
    ///
    /// assert_eq!(Button::More.framing().cut((100, 50)).frame(), (50, 50));
    /// ```
    #[must_use]
    pub const fn framing(self) -> Framing {
        Framing::Exact {
            cut: Cut {
                frame: self.frame(),
                frames: 2,
                axis: self.axis(),
            },
        }
    }
}

impl Bypass {
    /// Switch image path and its framing: two [`host::BYPASS`] frames side by side.
    #[must_use]
    pub fn switch_framing(&self) -> (&str, Framing) {
        (&self.control, Framing::Exact { cut: BYPASS_SWITCH })
    }
}

impl fmt::Display for Framing {
    /// Lower case, without a full stop, to end a sentence.
    ///
    /// ```
    /// use crabgram_styling::{FrameCount, Framing};
    ///
    /// assert_eq!(
    ///     Framing::control(FrameCount::AtLeast(2)).to_string(),
    ///     "at least 2 square frames up to 145"
    /// );
    /// ```
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Free => write!(formatter, "any image"),
            Self::Exact {
                cut:
                    Cut {
                        frame: (width, height),
                        frames: 1,
                        ..
                    },
            } => write!(formatter, "a {width}x{height} image"),
            Self::Exact { cut } => write!(formatter, "{cut}, {}", cut.axis.arrangement()),
            Self::Split { axis, frames } => {
                let count = FrameCount::Exactly(frames);
                let noun = noun(count);

                match axis {
                    None => write!(formatter, "{count} {noun} along its long side"),
                    Some(axis) => write!(formatter, "{count} {noun} {}", axis.arrangement()),
                }
            }
            Self::Strip { frame, frames } => {
                let noun = noun(frames);

                match frame {
                    FrameSize::Square(largest) => {
                        write!(formatter, "{frames} square {noun} up to {largest}")
                    }
                    FrameSize::Along(frame) => write!(
                        formatter,
                        "{frames} {noun} {} {}, {}",
                        frame.size,
                        frame.axis.extent(),
                        frame.axis.arrangement()
                    ),
                    FrameSize::Fixed((width, height)) => {
                        write!(
                            formatter,
                            "{frames} {noun} of {width}x{height}, side by side"
                        )
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use rstest::rstest;

    use super::{FrameCount, FrameSize, Framing};
    use crate::{Frame, host};

    fn size(size: u32) -> NonZeroU32 {
        NonZeroU32::new(size).unwrap()
    }

    #[rstest]
    fn the_about_page_fills_the_screen_below_the_top_bar() {
        let about = Framing::image(host::ABOUT);

        assert!(about.admits((1424, 220)));
        assert!(!about.admits((1424, 900)));
    }

    #[rstest]
    #[case((85, 100), true)]
    #[case((85, 120), false)]
    #[case((170, 50), false)]
    fn exact_frames_admit_only_their_own_size(#[case] size: (u32, u32), #[case] admitted: bool) {
        assert_eq!(crate::Button::Close.framing().admits(size), admitted);
    }

    #[rstest]
    fn exact_frames_cut_whole_frames_only() {
        let close = crate::Button::Close.framing();

        assert_eq!(close.cut((85, 120)).frames, 2);
        assert_eq!(close.to_string(), "2 frames of 85x50, one above the other");
    }

    #[rstest]
    fn the_bypass_switch_is_two_frames_as_high_as_its_slot() {
        let bypass = crate::Bypass::new("asset/bypass.png");
        let (_, switch) = bypass.switch_framing();
        let (width, height) = host::BYPASS;

        assert!(switch.admits((2 * width, height)));
        assert!(!switch.admits((2 * width, height + 10)));
        assert!(!switch.admits((width, height)));
    }

    #[rstest]
    fn one_frame_is_counted_in_the_singular() {
        assert_eq!(Framing::row(1).to_string(), "1 frame side by side");
    }

    #[rstest]
    #[case::beside(Framing::switch(Frame::horizontal(size(64))), (128, 64), true)]
    #[case::beside_turned(Framing::switch(Frame::horizontal(size(64))), (64, 128), false)]
    #[case::above(Framing::switch(Frame::vertical(size(64))), (64, 128), true)]
    #[case::above_turned(Framing::switch(Frame::vertical(size(64))), (128, 64), false)]
    #[case::any_count(
        Framing::Strip {
            frame: FrameSize::Along(Frame::vertical(size(64))),
            frames: FrameCount::Any,
        },
        (64, 64),
        true
    )]
    fn a_strip_runs_along_the_side_its_frame_is_given_for(
        #[case] framing: Framing,
        #[case] image: (u32, u32),
        #[case] admitted: bool,
    ) {
        assert_eq!(framing.admits(image), admitted);
    }

    #[rstest]
    #[case((360, 20), true)]
    #[case((100, 20), false)]
    #[case((20, 360), false)]
    fn pagination_dots_run_side_by_side(#[case] size: (u32, u32), #[case] admitted: bool) {
        assert_eq!(Framing::row(3).admits(size), admitted);
    }

    #[rstest]
    #[case((180, 50), true)]
    #[case((60, 150), true)]
    #[case((100, 50), false)]
    fn a_pagination_button_runs_either_way(#[case] size: (u32, u32), #[case] admitted: bool) {
        assert_eq!(Framing::along_long_side(3).admits(size), admitted);
    }

    #[rstest]
    #[case::one((1, 1), true)]
    #[case::two_beside((2, 1), true)]
    #[case::two_above((1, 2), false)]
    #[case::three((3, 1), false)]
    fn a_two_frame_block_image_runs_side_by_side(
        #[case] (columns, rows): (u32, u32),
        #[case] admitted: bool,
    ) {
        let side = host::BLOCK_IMAGE;
        let block = Framing::Strip {
            frame: FrameSize::Fixed((side, side)),
            frames: FrameCount::AtMost(2),
        };

        assert_eq!(block.admits((columns * side, rows * side)), admitted);
    }

    #[rstest]
    fn a_fixed_framing_names_only_what_it_needs() {
        let bypass = crate::Bypass::new("asset/bypass.png");
        let (_, switch) = bypass.switch_framing();

        assert_eq!(
            switch.mismatch((214, 80)).unwrap().to_string(),
            "214x80, but it needs 2 frames of 107x50, side by side"
        );
    }

    #[rstest]
    fn a_framing_cut_by_size_names_its_cut() {
        assert_eq!(
            Framing::switch(Frame::horizontal(size(107)))
                .mismatch((321, 50))
                .unwrap()
                .to_string(),
            "321x50, cut into 3 frames of 107x50, but it needs 2 frames 107 wide, \
             side by side"
        );
    }

    #[rstest]
    fn a_framing_cut_by_size_names_frames_that_do_not_tile() {
        let button = Framing::along_long_side(3);

        assert_eq!(
            button.mismatch((100, 50)).unwrap().to_string(),
            "100x50, which frames of 33x50 do not tile, but it needs 3 frames along its long side"
        );
    }

    #[rstest]
    fn the_offset_of_a_frame_far_past_the_end_stays_in_range() {
        let cut = super::Cut {
            frame: (u32::MAX / 2, 50),
            frames: u32::MAX,
            axis: crate::Axis::Horizontal,
        };

        assert_eq!(cut.offset(u32::MAX), (u32::MAX, 0));
    }

    #[rstest]
    #[case::every_value(FrameCount::Exactly(17), (145, 17 * 145), true)]
    #[case::one_short(FrameCount::Exactly(17), (145, 16 * 145), false)]
    #[case::a_single_frame(FrameCount::AtLeast(2), (145, 145), false)]
    #[case::past_the_largest_frame(FrameCount::AtLeast(2), (146, 2 * 146), false)]
    #[case::not_square(FrameCount::AtLeast(2), (100, 250), false)]
    fn control_frames_are_square_and_counted(
        #[case] frames: FrameCount,
        #[case] size: (u32, u32),
        #[case] admitted: bool,
    ) {
        assert_eq!(Framing::control(frames).admits(size), admitted);
    }
}
