use crate::Canvas;

/// Screen pixels per art pixel.
pub const SCALE: usize = 2;

/// From screen pixels.
#[must_use]
pub const fn art_size((width, height): (u32, u32)) -> (usize, usize) {
    (width as usize / SCALE, height as usize / SCALE)
}

#[must_use]
pub const fn art_extent(size: (u32, u32)) -> (i32, i32) {
    let (width, height) = art_size(size);

    (width as i32, height as i32)
}

/// Pads or cuts `art` at the right and bottom to a size in screen pixels.
#[must_use]
pub fn framed(art: &Canvas, (width, height): (u32, u32)) -> Canvas {
    Canvas::new(width as usize, height as usize).over(&art.scaled(SCALE), 0, 0)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::{CLEAR, Rgba};

    const INK: Rgba = [1, 2, 3, 255];

    #[rstest]
    fn an_odd_side_ends_in_a_clear_pixel() {
        let (width, height) = art_size((4, 5));
        let image = framed(&Canvas::filled(width, height, INK), (4, 5));

        assert_eq!((image.width(), image.height()), (4, 5));
        assert_eq!([image.get(3, 3), image.get(3, 4)], [INK, CLEAR]);
    }
}
