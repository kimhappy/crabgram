//! The block icon in the signal chain: a grid of art pixels centred on a square of screen pixels.
//!
//! ```
//! use crabgram_art::block;
//!
//! let tile = block::tile([54, 56, 64, 255], [20, 22, 26, 255]);
//! let image = block::on_and_bypassed(&block::framed(&tile));
//!
//! assert_eq!((image.width(), image.height()), (400, 200));
//! ```

use crate::{Canvas, Rgba};

/// The side of the art grid.
pub const GRID: usize = 28;

/// Screen pixels per art pixel.
pub const SCALE: usize = 7;

/// The side of a block image, in screen pixels.
pub const SIZE: usize = 200;

/// The clear margin around the grid, in screen pixels.
pub const MARGIN: usize = (SIZE - GRID * SCALE) / 2;

/// The first art pixel of the [`tile`], across and down: its outline.
pub const EDGE_FIRST: i32 = 2;

/// The last art pixel of the [`tile`], across and down: its outline.
pub const EDGE_LAST: i32 = GRID as i32 - 1 - EDGE_FIRST;

/// The brightness left to a bypassed block.
const BYPASS_LEVEL: f32 = 0.45;

/// The grid with a tile on it, from [`EDGE_FIRST`] to [`EDGE_LAST`].
#[must_use]
pub fn tile(fill: Rgba, outline: Rgba) -> Canvas {
    let side = EDGE_LAST - EDGE_FIRST + 1;

    Canvas::new(GRID, GRID)
        .rounded(EDGE_FIRST, EDGE_FIRST, side, side, 1, fill)
        .rounded_outline(EDGE_FIRST, EDGE_FIRST, side, side, 1, outline)
}

/// `art`, the grid or smaller, in screen pixels and centred on a block image.
#[must_use]
pub fn framed(art: &Canvas) -> Canvas {
    let scaled = art.scaled(SCALE);
    let centred = |side: usize| (SIZE as i32 - side as i32) / 2;

    Canvas::new(SIZE, SIZE).over(&scaled, centred(scaled.width()), centred(scaled.height()))
}

/// `image` as it looks while the block is bypassed: every color dimmed.
#[must_use]
pub fn bypassed(image: &Canvas) -> Canvas {
    image.clone().dimmed(BYPASS_LEVEL)
}

/// The two frames of a block image: `image`, then the same [`bypassed`].
#[must_use]
pub fn on_and_bypassed(image: &Canvas) -> Canvas {
    Canvas::beside([image.clone(), bypassed(image)])
}

/// The frames of a sprite over the block image: a blank one for the bypassed block, then `frames`,
/// all of one size.
#[must_use]
pub fn strip(frames: impl IntoIterator<Item = Canvas>) -> Canvas {
    let mut frames = frames.into_iter().peekable();
    let blank = frames
        .peek()
        .map(|frame| Canvas::new(frame.width(), frame.height()));

    Canvas::beside(blank.into_iter().chain(frames))
}

/// The screen pixel of the block image where art pixel `art` of the grid starts, across or down.
#[must_use]
pub const fn screen_position(art: i32) -> u32 {
    screen_length(art) + MARGIN as u32
}

/// The screen pixels that `art` art pixels take.
#[must_use]
pub const fn screen_length(art: i32) -> u32 {
    art as u32 * SCALE as u32
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::CLEAR;

    const FILL: Rgba = [100, 60, 20, 255];
    const OUTLINE: Rgba = [10, 20, 30, 255];

    #[rstest]
    fn a_tile_is_outlined_and_leaves_its_corners_clear() {
        let tile = tile(FILL, OUTLINE);
        let (first, last) = (EDGE_FIRST as usize, EDGE_LAST as usize);

        assert_eq!(last, 25);
        assert_eq!(tile.get(first - 1, 14), CLEAR);
        assert_eq!(tile.get(first, first), CLEAR);
        assert_eq!([tile.get(first, 14), tile.get(14, last)], [OUTLINE; 2]);
        assert_eq!(tile.get(first + 1, 14), FILL);
        assert_eq!(tile.get(last + 1, 14), CLEAR);
    }

    #[rstest]
    fn an_art_pixel_sits_on_the_block_image_where_its_position_says() {
        let image = framed(&Canvas::new(GRID, GRID).dot(3, 4, FILL));
        let (x, y) = (screen_position(3) as usize, screen_position(4) as usize);
        let side = screen_length(1) as usize;

        assert_eq!((x, y, side), (23, 30, 7));
        assert_eq!([image.get(x - 1, y), image.get(x, y - 1)], [CLEAR; 2]);
        assert_eq!(
            [image.get(x, y), image.get(x + side - 1, y + side - 1)],
            [FILL; 2]
        );
        assert_eq!(image.get(x + side, y), CLEAR);
    }

    #[rstest]
    fn art_smaller_than_the_grid_is_centred() {
        let image = framed(&Canvas::filled(18, 24, FILL));

        assert_eq!([image.get(36, 100), image.get(163, 100)], [CLEAR, CLEAR]);
        assert_eq!([image.get(37, 16), image.get(162, 183)], [FILL; 2]);
        assert_eq!([image.get(100, 15), image.get(100, 184)], [CLEAR, CLEAR]);
    }

    #[rstest]
    fn the_bypassed_image_follows_and_is_dimmed() {
        let image = on_and_bypassed(&Canvas::filled(1, 1, FILL));

        assert_eq!([image.get(0, 0), image.get(1, 0)], [FILL, [45, 27, 9, 255]]);
    }

    #[rstest]
    fn a_strip_starts_with_a_blank_frame() {
        let strip = strip([Canvas::filled(2, 1, FILL), Canvas::filled(2, 1, OUTLINE)]);

        assert_eq!((strip.width(), strip.height()), (6, 1));
        assert_eq!([0, 2, 4].map(|x| strip.get(x, 0)), [CLEAR, FILL, OUTLINE]);
    }
}
