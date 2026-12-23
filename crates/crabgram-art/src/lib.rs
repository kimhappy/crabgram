//! Pixel art for the images of crabgram plugins, drawn in code.
//!
//! Draw a [`Canvas`] in art pixels, [scale](Canvas::scaled) it to the screen and
//! [encode](Canvas::encode) it as PNG:
//! ```
//! use crabgram_art::Canvas;
//!
//! const RED: [u8; 4] = [200, 40, 40, 255];
//!
//! let knob = Canvas::new(8, 8).ellipse(0, 0, 8, 8, RED);
//! let frames = Canvas::beside([knob.clone(), knob.dimmed(0.5)]).scaled(10);
//!
//! assert_eq!((frames.width(), frames.height()), (160, 80));
//! assert!(!frames.encode().is_empty());
//! ```

pub mod block;
pub mod icon;
pub mod screen;

use std::iter;

/// One pixel, straight alpha.
pub type Rgba = [u8; 4];

/// Fully transparent.
pub const CLEAR: Rgba = [0, 0, 0, 0];

/// A grid of pixels. Drawing outside it is clipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Rgba>,
}

impl Canvas {
    /// A transparent canvas.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self::filled(width, height, CLEAR)
    }

    /// A canvas of one color.
    #[must_use]
    pub fn filled(width: usize, height: usize, color: Rgba) -> Self {
        Self {
            width,
            height,
            pixels: vec![color; width * height],
        }
    }

    /// One pixel per character, rows top first; `color` maps each character. A short row ends in
    /// transparent pixels.
    #[must_use]
    pub fn from_ascii(rows: &[&str], color: impl Fn(char) -> Rgba) -> Self {
        let width = rows
            .iter()
            .copied()
            .map(str::chars)
            .map(Iterator::count)
            .max()
            .unwrap_or(0);
        let color = &color;
        let pixels = rows
            .iter()
            .flat_map(|row| {
                let padding = width - row.chars().count();

                row.chars().map(color).chain(iter::repeat_n(CLEAR, padding))
            })
            .collect();

        Self {
            width,
            height: rows.len(),
            pixels,
        }
    }

    /// The 8-bit RGBA PNG.
    ///
    /// # Panics
    ///
    /// If a side is zero or over the limit of PNG, `2^31 - 1`.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width as u32, self.height as u32);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);

        let mut writer = encoder.write_header().expect("a canvas fits a PNG header");

        writer
            .write_image_data(self.pixels.as_flattened())
            .expect("a canvas holds exactly one image");
        writer.finish().expect("the image data is complete");

        bytes
    }

    /// The number of columns.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// The number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// The pixel at `x`, `y`.
    ///
    /// # Panics
    ///
    /// If the position is outside.
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Rgba {
        self.pixels[y * self.width + x]
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = usize::try_from(x).ok().filter(|&x| x < self.width)?;
        let y = usize::try_from(y).ok().filter(|&y| y < self.height)?;

        Some(y * self.width + x)
    }

    /// Sets the pixel at `x`, `y`.
    #[must_use]
    pub fn dot(mut self, x: i32, y: i32, color: Rgba) -> Self {
        if let Some(index) = self.index(x, y) {
            self.pixels[index] = color;
        }

        self
    }

    /// Sets one pixel per `#` of the rows, the top left at `x`, `y`.
    #[must_use]
    pub fn glyph(self, rows: &[&str], x: i32, y: i32, color: Rgba) -> Self {
        let glyph = Self::from_ascii(rows, |mark| if mark == '#' { color } else { CLEAR });

        self.over(&glyph, x, y)
    }

    /// Sets every pixel `shade` gives a color for, from its position.
    #[must_use]
    pub fn paint(mut self, shade: impl Fn(i32, i32) -> Option<Rgba>) -> Self {
        let width = self.width;

        self.pixels
            .iter_mut()
            .enumerate()
            .for_each(|(index, pixel)| {
                if let Some(color) = shade((index % width) as i32, (index / width) as i32) {
                    *pixel = color;
                }
            });

        self
    }

    /// A filled rectangle with its top left at `x`, `y`.
    #[must_use]
    pub fn rect(mut self, x: i32, y: i32, width: i32, height: i32, color: Rgba) -> Self {
        let clip = |start: i32, length: i32, limit: usize| {
            let clamp = |edge: i32| edge.clamp(0, limit as i32) as usize;

            clamp(start)..clamp(start.saturating_add(length))
        };
        let (columns, rows) = (clip(x, width, self.width), clip(y, height, self.height));

        if !columns.is_empty() {
            self.pixels
                .chunks_exact_mut(self.width)
                .take(rows.end)
                .skip(rows.start)
                .for_each(|row| row[columns.clone()].fill(color));
        }

        self
    }

    /// A rectangle with `cut` pixels taken off each corner diagonally.
    #[must_use]
    pub fn rounded(self, x: i32, y: i32, width: i32, height: i32, cut: i32, color: Rgba) -> Self {
        self.paint(|px, py| {
            let (dx, dy) = (px - x, py - y);
            let inside = (0..width).contains(&dx) && (0..height).contains(&dy);
            let corner = cut - dx.min(width - 1 - dx) - dy.min(height - 1 - dy);

            (inside && corner <= 0).then_some(color)
        })
    }

    /// The one-pixel border of [`Self::rounded`], leaving its inside as it is.
    #[must_use]
    pub fn rounded_outline(
        self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        cut: i32,
        color: Rgba,
    ) -> Self {
        let outline = Self::new(self.width, self.height)
            .rounded(x, y, width, height, cut, color)
            .rounded(x + 1, y + 1, width - 2, height - 2, (cut - 1).max(0), CLEAR);

        self.over(&outline, 0, 0)
    }

    /// An ellipse filling the box at `x`, `y`.
    #[must_use]
    pub fn ellipse(self, x: i32, y: i32, width: i32, height: i32, color: Rgba) -> Self {
        let (rx, ry) = (f64::from(width) / 2.0, f64::from(height) / 2.0);

        self.paint(|px, py| {
            let dx = (f64::from(px - x) + 0.5 - rx) / rx;
            let dy = (f64::from(py - y) + 0.5 - ry) / ry;

            (dx * dx + dy * dy <= 1.0).then_some(color)
        })
    }

    /// The one-pixel border of the rectangle at `x`, `y`, leaving its inside as it is.
    #[must_use]
    pub fn outline(self, x: i32, y: i32, width: i32, height: i32, color: Rgba) -> Self {
        self.rect(x, y, width, 1, color)
            .rect(x, y + height - 1, width, 1, color)
            .rect(x, y, 1, height, color)
            .rect(x + width - 1, y, 1, height, color)
    }

    /// Copies the opaque and translucent pixels of `top` with its top left at `x`, `y`.
    #[must_use]
    pub fn over(mut self, top: &Self, x: i32, y: i32) -> Self {
        (0..top.height).for_each(|ty| {
            (0..top.width).for_each(|tx| {
                let color = top.get(tx, ty);

                if color[3] > 0
                    && let Some(index) = self.index(x + tx as i32, y + ty as i32)
                {
                    self.pixels[index] = color;
                }
            });
        });

        self
    }

    /// Maps the color of every pixel that is not transparent.
    #[must_use]
    pub fn recolored(self, map: impl Fn(Rgba) -> Rgba) -> Self {
        let pixels = self
            .pixels
            .iter()
            .map(|&pixel| if pixel[3] > 0 { map(pixel) } else { CLEAR });

        Self {
            pixels: pixels.collect(),
            ..self
        }
    }

    /// Recolors every pixel that is not transparent.
    #[must_use]
    pub fn tinted(self, color: Rgba) -> Self {
        self.recolored(|_| color)
    }

    /// Scales the color of every pixel that is not transparent by `factor`, keeping its alpha.
    #[must_use]
    pub fn dimmed(self, factor: f32) -> Self {
        let scale = |channel: u8| (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8;

        self.recolored(|[red, green, blue, alpha]| [scale(red), scale(green), scale(blue), alpha])
    }

    /// Every pixel repeated `factor` times in both directions.
    #[must_use]
    pub fn scaled(&self, factor: usize) -> Self {
        let (width, height) = (self.width * factor, self.height * factor);
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| self.get(x / factor, y / factor)))
            .collect();

        Self {
            width,
            height,
            pixels,
        }
    }

    /// Turned by half a turn.
    #[must_use]
    pub fn turned(&self) -> Self {
        Self {
            pixels: self.pixels.iter().rev().copied().collect(),
            ..*self
        }
    }

    /// The canvases side by side, top aligned.
    #[must_use]
    pub fn beside(canvases: impl IntoIterator<Item = Self>) -> Self {
        let canvases: Vec<_> = canvases.into_iter().collect();
        let width = canvases.iter().map(Self::width).sum();
        let height = canvases.iter().map(Self::height).max().unwrap_or(0);

        canvases
            .iter()
            .fold((Self::new(width, height), 0), |(sheet, x), canvas| {
                (sheet.over(canvas, x, 0), x + canvas.width as i32)
            })
            .0
    }

    /// The canvases from top to bottom, left aligned.
    #[must_use]
    pub fn stacked(canvases: impl IntoIterator<Item = Self>) -> Self {
        let canvases: Vec<_> = canvases.into_iter().collect();
        let width = canvases.iter().map(Self::width).max().unwrap_or(0);
        let height = canvases.iter().map(Self::height).sum();

        canvases
            .iter()
            .fold((Self::new(width, height), 0), |(sheet, y), canvas| {
                (sheet.over(canvas, 0, y), y + canvas.height as i32)
            })
            .0
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use rstest::rstest;

    use super::*;

    const RED: Rgba = [255, 0, 0, 255];

    #[rstest]
    fn scaling_repeats_each_pixel() {
        let canvas = Canvas::new(2, 1).rect(1, 0, 1, 1, RED).scaled(3);

        assert_eq!(canvas.width(), 6);
        assert_eq!(
            (0..6).map(|x| canvas.get(x, 2)).collect::<Vec<_>>(),
            [CLEAR, CLEAR, CLEAR, RED, RED, RED]
        );
    }

    fn ascii(canvas: &Canvas) -> Vec<String> {
        (0..canvas.height())
            .map(|y| {
                (0..canvas.width())
                    .map(|x| if canvas.get(x, y)[3] > 0 { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[rstest]
    #[case::rect(Canvas::new(4, 4).rect(1, 1, 9, 2, RED), ["....", ".###", ".###", "...."])]
    #[case::rect_from_outside(
        Canvas::new(4, 4).rect(-2, -2, 3, 3, RED),
        ["#...", "....", "....", "...."]
    )]
    #[case::outline(Canvas::new(4, 4).outline(0, 0, 4, 4, RED), ["####", "#..#", "#..#", "####"])]
    #[case::rounded(
        Canvas::new(4, 4).rounded(0, 0, 4, 4, 1, RED),
        [".##.", "####", "####", ".##."]
    )]
    #[case::rounded_outline(
        Canvas::new(4, 4).rounded_outline(0, 0, 4, 4, 1, RED),
        [".##.", "#..#", "#..#", ".##."]
    )]
    #[case::ellipse(
        Canvas::new(4, 4).ellipse(0, 0, 4, 4, RED),
        [".##.", "####", "####", ".##."]
    )]
    #[case::glyph(
        Canvas::new(4, 4).glyph(&["##", "#"], 1, 1, RED),
        ["....", ".##.", ".#..", "...."]
    )]
    #[case::dot_outside(Canvas::new(4, 4).dot(4, 0, RED), ["....", "....", "....", "...."])]
    #[case::turned(Canvas::new(4, 4).dot(0, 1, RED).turned(), ["....", "....", "...#", "...."])]
    fn a_shape_is_drawn_and_clipped(#[case] canvas: Canvas, #[case] rows: [&str; 4]) {
        assert_eq!(ascii(&canvas), rows);
    }

    #[rstest]
    fn dimming_keeps_the_alpha() {
        let canvas = Canvas::new(2, 1).dot(0, 0, [200, 101, 0, 7]).dimmed(0.5);

        assert_eq!(
            [canvas.get(0, 0), canvas.get(1, 0)],
            [[100, 51, 0, 7], CLEAR]
        );
    }

    #[rstest]
    fn sheets_are_as_large_as_their_canvases_together() {
        let canvases = || [Canvas::filled(2, 1, RED), Canvas::filled(1, 2, RED)];

        assert_eq!(ascii(&Canvas::beside(canvases())), ["###", "..#"]);
        assert_eq!(ascii(&Canvas::stacked(canvases())), ["##", "#.", "#."]);
    }

    #[rstest]
    fn a_canvas_survives_png() {
        let canvas = Canvas::new(3, 2)
            .rect(2, 1, 1, 1, RED)
            .rect(0, 0, 1, 1, [1, 2, 3, 4]);

        let bytes = canvas.encode();
        let mut reader = png::Decoder::new(io::Cursor::new(&bytes))
            .read_info()
            .unwrap();
        let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut decoded).unwrap();

        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(
            (info.color_type, info.bit_depth),
            (png::ColorType::Rgba, png::BitDepth::Eight)
        );
        assert_eq!(decoded, canvas.pixels.as_flattened());
    }
}
