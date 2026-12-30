use std::{borrow::Cow, collections::HashMap, ops::Range, sync::LazyLock};

use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};
use tiny_skia::{Color, PremultipliedColorU8};

use super::canvas::Canvas;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Face {
    Heading,
    Mono,
    MonoMedium,
}

static FONTS: LazyLock<[FontArc; 3]> = LazyLock::new(|| {
    [
        include_bytes!(env!(
            "HEADING_FONT",
            "HEADING_FONT is unset: build inside `nix develop`"
        ))
        .as_slice(),
        include_bytes!(env!(
            "MONO_FONT",
            "MONO_FONT is unset: build inside `nix develop`"
        ))
        .as_slice(),
        include_bytes!(env!(
            "MONO_MEDIUM_FONT",
            "MONO_MEDIUM_FONT is unset: build inside `nix develop`"
        ))
        .as_slice(),
    ]
    .map(|bytes| FontArc::try_from_slice(bytes).expect("the embedded fonts are valid TTFs"))
});

impl Face {
    fn font(self) -> &'static FontArc {
        &FONTS[self as usize]
    }
}

/// `PxScale` counts the whole line height, which is more than an em.
fn em(face: Face, size: f32) -> PxScale {
    let font = face.font();
    let units = font.units_per_em().unwrap_or(1000.0);

    PxScale::from(size * font.height_unscaled() / units)
}

#[must_use]
pub fn measure(face: Face, size: f32, text: &str) -> f32 {
    width(face, em(face, size), text, 1.0)
}

#[must_use]
pub fn fitted(face: Face, size: f32, text: &str, width: f32) -> Cow<'_, str> {
    const ELLIPSIS: &str = "...";

    if text.is_empty() || measure(face, size, text) <= width {
        return text.into();
    }

    let room = width - measure(face, size, ELLIPSIS);
    let ends: Vec<usize> = text.char_indices().map(|(end, _)| end).collect();
    let kept = ends.partition_point(|&end| measure(face, size, &text[..end]) <= room);

    format!("{}{ELLIPSIS}", &text[..ends[kept.saturating_sub(1)]]).into()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HAlign {
    Left,
    Mid,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    left: f32,
    width: f32,
    baseline: f32,
    align: HAlign,
}

impl Placement {
    const fn aligned(align: HAlign, left: f32, width: f32, baseline: f32) -> Self {
        Self {
            left,
            width,
            baseline,
            align,
        }
    }

    #[must_use]
    pub const fn left(left: f32, width: f32, baseline: f32) -> Self {
        Self::aligned(HAlign::Left, left, width, baseline)
    }

    #[must_use]
    pub const fn mid(left: f32, width: f32, baseline: f32) -> Self {
        Self::aligned(HAlign::Mid, left, width, baseline)
    }

    #[must_use]
    pub const fn right(left: f32, width: f32, baseline: f32) -> Self {
        Self::aligned(HAlign::Right, left, width, baseline)
    }
}

fn blend(under: PremultipliedColorU8, color: Color, coverage: f32) -> PremultipliedColorU8 {
    let covered = coverage * color.alpha();
    let mix = |channel: u8, added: f32| {
        (f32::from(channel) * (1.0 - covered) + added * 255.0 * covered).round() as u8
    };

    PremultipliedColorU8::from_rgba(
        mix(under.red(), color.red()),
        mix(under.green(), color.green()),
        mix(under.blue(), color.blue()),
        mix(under.alpha(), 1.0),
    )
    .expect("a blended pixel stays a valid premultiplied color")
}

const LEVELS: u8 = 15;

fn four_bits(coverage: f32) -> u8 {
    (coverage.clamp(0.0, 1.0) * f32::from(LEVELS)).round() as u8
}

const SUBPIXELS: f32 = 4.0;

pub struct GlyphMask {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    coverage: Vec<u8>,
}

pub type GlyphKey = (Face, GlyphId, u32, (u8, u8));

fn mask(
    glyphs: &mut HashMap<GlyphKey, Option<GlyphMask>>,
    face: Face,
    glyph: GlyphId,
    scale: PxScale,
    offset: (u8, u8),
) -> Option<&GlyphMask> {
    glyphs
        .entry((face, glyph, scale.y.to_bits(), offset))
        .or_insert_with(|| {
            let position = point(
                f32::from(offset.0) / SUBPIXELS,
                f32::from(offset.1) / SUBPIXELS,
            );
            let outlined = face
                .font()
                .outline_glyph(glyph.with_scale_and_position(scale, position))?;
            let bounds = outlined.px_bounds();
            let (width, height) = (bounds.width() as i32, bounds.height() as i32);

            if width <= 0 || height <= 0 {
                return None;
            }

            let mut coverage = vec![0; (width * height) as usize];

            outlined.draw(|x, y, covered| {
                coverage[(y * width as u32 + x) as usize] = four_bits(covered);
            });

            Some(GlyphMask {
                left: bounds.min.x as i32,
                top: bounds.min.y as i32,
                width,
                height,
                coverage,
            })
        })
        .as_ref()
}

fn paint(
    pixels: &mut [PremultipliedColorU8],
    stride: i32,
    mask: &GlyphMask,
    (left, top): (i32, i32),
    (columns, rows): (&Range<i32>, &Range<i32>),
    color: Color,
) {
    let across = left.max(columns.start)..(left + mask.width).min(columns.end);
    let down = top.max(rows.start)..(top + mask.height).min(rows.end);

    if across.is_empty() {
        return;
    }

    for y in down {
        let mask_row = (y - top) * mask.width - left;
        let canvas_row = y * stride;
        let coverage =
            &mask.coverage[(mask_row + across.start) as usize..(mask_row + across.end) as usize];
        let targets =
            &mut pixels[(canvas_row + across.start) as usize..(canvas_row + across.end) as usize];

        for (pixel, &covered) in targets.iter_mut().zip(coverage) {
            if covered > 0 {
                *pixel = blend(*pixel, color, f32::from(covered) / f32::from(LEVELS));
            }
        }
    }
}

fn split(position: f32) -> (i32, u8) {
    let pixel = position.floor();

    (
        pixel as i32,
        ((position - pixel) * SUBPIXELS)
            .floor()
            .min(SUBPIXELS - 1.0) as u8,
    )
}

fn whole(advance: f32, pixels: f32) -> f32 {
    (advance / pixels).round() * pixels
}

fn width(face: Face, scale: PxScale, text: &str, pixels: f32) -> f32 {
    let scaled = face.font().as_scaled(scale);

    text.chars()
        .map(|ch| whole(scaled.h_advance(scaled.glyph_id(ch)), pixels))
        .sum()
}

pub fn draw(
    canvas: &mut Canvas<'_>,
    face: Face,
    text: &str,
    size: f32,
    color: Color,
    at: Placement,
) {
    draw_within(canvas, face, text, size, color, at, (f32::MIN, f32::MAX));
}

pub fn draw_within(
    canvas: &mut Canvas<'_>,
    face: Face,
    text: &str,
    size: f32,
    color: Color,
    at: Placement,
    within: (f32, f32),
) {
    let density = canvas.scale();
    let (origin_x, origin_y) = canvas.origin();
    let within = (within.0 * density, within.1 * density);
    let size = size * density;
    let at = Placement {
        left: at.left * density,
        width: at.width * density,
        baseline: at.baseline * density,
        ..at
    };
    let scale = em(face, size);
    let scaled = face.font().as_scaled(scale);
    let start_x = whole(
        match at.align {
            HAlign::Left => at.left,
            HAlign::Mid => at.left + (at.width - width(face, scale, text, density)) / 2.0,
            HAlign::Right => at.left + at.width - width(face, scale, text, density),
        },
        density,
    );
    let (width, height) = canvas.size();
    let stride = width.cast_signed();
    let column_at = |x: f32| (x.ceil() - origin_x as f32).clamp(0.0, stride as f32) as i32;
    let columns = column_at(within.0)..column_at(within.1);
    let rows = 0..height.cast_signed();
    let (pixmap, cache) = canvas.parts();
    let pixels = pixmap.pixels_mut();
    let glyphs = &mut cache.glyphs;
    let (row, offset_y) = split(at.baseline);

    text.chars().fold(start_x, |cursor, ch| {
        let glyph = scaled.glyph_id(ch);
        let (column, offset_x) = split(cursor);

        if let Some(mask) = mask(glyphs, face, glyph, scale, (offset_x, offset_y)) {
            let corner = (column + mask.left - origin_x, row + mask.top - origin_y);

            paint(pixels, stride, mask, corner, (&columns, &rows), color);
        }

        cursor + whole(scaled.h_advance(glyph), density)
    });
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tiny_skia::Pixmap;

    use super::*;
    use crate::render::cache::Cache;

    #[rstest]
    #[case::left(Placement::left(21.0, 100.0, 80.0), 21.0)]
    #[case::mid(Placement::mid(21.0, 100.0, 80.0), 53.0)]
    #[case::right(Placement::right(21.0, 100.0, 80.0), 85.0)]
    #[case::between_two_rows(Placement::left(21.0, 100.0, 80.5), 21.0)]
    fn a_letter_stands_on_its_baseline_where_it_is_aligned(
        #[case] place: Placement,
        #[case] left: f32,
        #[values(1.0, 1.5, 2.0)] scale: f32,
    ) {
        const SIZE: f32 = 60.0;

        let mut pixmap = Pixmap::new((140.0 * scale) as u32, (100.0 * scale) as u32).unwrap();
        let mut cache = Cache::new(scale);
        let half_red = Color::from_rgba(1.0, 0.0, 0.0, 0.5).unwrap();

        pixmap.fill(Color::from_rgba8(0, 0, 255, 255));
        draw(
            &mut Canvas::new(pixmap.as_mut(), &mut cache),
            Face::Mono,
            "H",
            SIZE,
            half_red,
            place,
        );

        let width = pixmap.width() as usize;
        let inked = |covered: fn(u8) -> bool| {
            pixmap
                .pixels()
                .iter()
                .enumerate()
                .filter(move |(_, pixel)| covered(pixel.red()))
                .map(move |(at, _)| ((at % width) as f32 / scale, (at / width) as f32 / scale))
        };
        let (top, bottom) = inked(|red| red > 5).fold((f32::MAX, 0.0_f32), |rows, (_, y)| {
            (rows.0.min(y), rows.1.max(y + scale.recip()))
        });
        let cell = left - 1.0..left + measure(Face::Mono, SIZE, "H") + 1.0;

        assert!((bottom - place.baseline).abs() < 1.0, "bottom {bottom}");
        assert!((bottom - top - 0.71 * SIZE).abs() < 2.0, "top {top}");
        assert!(inked(|red| red > 5).all(|(x, _)| cell.contains(&x)));
        assert!(pixmap.pixels().iter().all(|it| it.red() <= 128
            && it.green() == 0
            && it.blue().abs_diff(255 - it.red()) <= 1));
        assert!(inked(|red| red >= 127).count() > inked(|_| true).count() / 40);
    }
}
