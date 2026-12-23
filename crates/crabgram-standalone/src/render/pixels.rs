//! Whole pixmaps: made, copied onto each other and cut into the pieces with anything drawn.

use tiny_skia::{IntRect, Pixmap, PixmapMut, PixmapPaint, Transform};

pub(super) fn size(image: &Pixmap) -> (u32, u32) {
    (image.width(), image.height())
}

pub(super) fn blank((width, height): (u32, u32)) -> Pixmap {
    Pixmap::new(width, height).expect("a frame has a positive size")
}

/// `slot`'s pixmap if it is `size` large, else a new blank one; `None` for an empty size.
pub fn resized(slot: &mut Option<Pixmap>, size: (u32, u32)) -> Option<&mut Pixmap> {
    if slot.as_ref().is_none_or(|it| self::size(it) != size) {
        *slot = Pixmap::new(size.0, size.1);
    }

    slot.as_mut()
}

pub(super) fn paste(pixmap: &mut PixmapMut<'_>, image: &Pixmap, (x, y): (i32, i32)) {
    pixmap.draw_pixmap(
        x,
        y,
        image.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// Copies `src` onto `dst` at `(x, y)`, clipped, replacing what is there. Far cheaper than
/// [`paste`] when `src` is opaque.
pub fn blit(dst: &mut PixmapMut<'_>, src: &Pixmap, (x, y): (i32, i32)) {
    let (dst_width, dst_height) = (dst.width().cast_signed(), dst.height().cast_signed());
    let (src_width, src_height) = (src.width().cast_signed(), src.height().cast_signed());
    let (left, right) = (x.max(0), (x + src_width).min(dst_width));
    let (top, bottom) = (y.max(0), (y + src_height).min(dst_height));

    if left >= right || top >= bottom {
        return;
    }

    let row_bytes = (right - left) as usize * 4;
    let source = src.data();
    let target = dst.data_mut();

    for row in top..bottom {
        let from = ((row - y) * src_width + (left - x)) as usize * 4;
        let to = (row * dst_width + left) as usize * 4;

        target[to..to + row_bytes].copy_from_slice(&source[from..from + row_bytes]);
    }
}

/// Columns of nothing that still join two pieces of a band, in device pixels.
const JOINED_GAP: usize = 32;

/// The ranges of `0..length` where `drawn` holds, ranges closer than [`JOINED_GAP`] joined.
fn runs(length: usize, drawn: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    (0..length).filter(|&index| drawn(index)).fold(
        Vec::new(),
        |mut runs: Vec<(usize, usize)>, index| {
            match runs.last_mut() {
                Some((_, end)) if index <= *end + JOINED_GAP => *end = index + 1,
                _ => runs.push((index, index + 1)),
            }
            runs
        },
    )
}

/// A pixmap that is copied rather than blended when nothing shows through it.
pub(super) struct Picture {
    pixmap: Pixmap,
    /// Whether every pixel covers what is under it.
    opaque: bool,
}

impl Picture {
    pub(super) fn new(pixmap: Pixmap) -> Self {
        let opaque = pixmap.pixels().iter().all(|it| it.alpha() == u8::MAX);

        Self { pixmap, opaque }
    }

    pub(super) const fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    pub(super) fn draw(&self, screen: &mut PixmapMut<'_>, place: (i32, i32)) {
        if self.opaque {
            blit(screen, &self.pixmap, place);
        } else {
            paste(screen, &self.pixmap, place);
        }
    }
}

/// A part of a layer, cut out.
pub(super) struct Piece {
    /// Its top left corner in the layer.
    place: (i32, i32),
    picture: Picture,
}

impl Piece {
    pub(super) fn draw(&self, screen: &mut PixmapMut<'_>) {
        self.picture.draw(screen, self.place);
    }
}

/// Height of the bands a layer is cut into, in device pixels: low enough that the top bar, its
/// shadow and what is drawn beside them mostly fall into pieces of their own.
const BAND: usize = 16;

/// The parts of `layer` with anything drawn: bands of rows, each split into runs of columns.
pub(super) fn pieces(layer: &Pixmap) -> Vec<Piece> {
    let (width, height) = (layer.width() as usize, layer.height() as usize);
    let drawn = |x: usize, y: usize| layer.pixels()[y * width + x].alpha() > 0;

    (0..height)
        .step_by(BAND)
        .map(|top| (top, (top + BAND).min(height)))
        .flat_map(|(top, bottom)| {
            runs(width, |x| (top..bottom).any(|y| drawn(x, y)))
                .into_iter()
                .map(move |(left, right)| (left, top, right, bottom))
        })
        .filter_map(|(left, top, right, bottom)| {
            let area = IntRect::from_ltrb(left as i32, top as i32, right as i32, bottom as i32)?;

            Some(Piece {
                place: (area.x(), area.y()),
                picture: Picture::new(layer.clone_rect(area)?),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tiny_skia::Color;

    use super::*;

    #[rstest]
    fn drawn_runs_join_across_short_gaps() {
        let drawn = |index: usize| matches!(index, 2..5 | 20 | 100..102);

        assert_eq!(runs(120, drawn), [(2, 21), (100, 102)]);
        assert_eq!(runs(10, |_| false), []);
    }

    #[rstest]
    #[case::opaque(255, true)]
    #[case::translucent(100, false)]
    fn a_picture_draws_as_if_blended(#[case] alpha: u8, #[case] opaque: bool) {
        let mut pixmap = blank((4, 4));
        let mut background = blank((6, 6));

        pixmap.fill(Color::from_rgba8(200, 90, 30, alpha));
        background.fill(Color::from_rgba8(10, 60, 220, 255));

        let picture = Picture::new(pixmap);
        let mut blended = background.clone();

        assert_eq!(picture.opaque, opaque);
        picture.draw(&mut background.as_mut(), (3, -1));
        paste(&mut blended.as_mut(), picture.pixmap(), (3, -1));
        assert_eq!(background.data(), blended.data());
    }

    #[rstest]
    fn a_bar_over_all_columns_is_copied_apart_from_what_stands_below_it() {
        let mut layer = blank((200, 80));
        let mut bar = blank((200, 32));
        let mut post = blank((10, 40));

        bar.fill(Color::WHITE);
        post.fill(Color::from_rgba8(0, 0, 0, 0x80));
        blit(&mut layer.as_mut(), &bar, (0, 0));
        blit(&mut layer.as_mut(), &post, (5, 32));

        let pieces = pieces(&layer);
        let mut joined = blank((200, 80));

        for piece in &pieces {
            piece.draw(&mut joined.as_mut());
        }

        assert_eq!(joined.data(), layer.data());
        assert!(
            pieces
                .iter()
                .all(|piece| piece.picture.opaque == (piece.place.1 < 32))
        );
        assert!(
            pieces
                .iter()
                .all(|piece| piece.picture.opaque || piece.picture.pixmap.width() == 10)
        );
    }
}
