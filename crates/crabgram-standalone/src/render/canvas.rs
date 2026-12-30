use crabgram_styling::host;
use tiny_skia::{PixmapMut, Transform};

use super::cache::Cache;

#[must_use]
pub(super) fn snapped(scale: f32) -> f32 {
    let width = host::SCREEN.0 as f32;

    (width * scale).round() / width
}

#[must_use]
pub fn screen_size(scale: f32) -> (u32, u32) {
    let (width, height) = host::SCREEN;
    let snapped = snapped(scale);

    (
        (width as f32 * snapped).round() as u32,
        (height as f32 * snapped).round() as u32,
    )
}

pub struct Canvas<'a> {
    pixmap: PixmapMut<'a>,
    origin: (i32, i32),
    cache: &'a mut Cache,
}

impl<'a> Canvas<'a> {
    #[must_use]
    pub const fn new(pixmap: PixmapMut<'a>, cache: &'a mut Cache) -> Self {
        Self::part(pixmap, (0, 0), cache)
    }

    #[must_use]
    pub const fn part(pixmap: PixmapMut<'a>, origin: (i32, i32), cache: &'a mut Cache) -> Self {
        Self {
            pixmap,
            origin,
            cache,
        }
    }

    pub const fn pixmap(&mut self) -> &mut PixmapMut<'a> {
        &mut self.pixmap
    }

    pub const fn cache(&mut self) -> &mut Cache {
        self.cache
    }

    pub const fn parts(&mut self) -> (&mut PixmapMut<'a>, &mut Cache) {
        (&mut self.pixmap, self.cache)
    }

    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.pixmap.width(), self.pixmap.height())
    }

    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.cache.scale()
    }

    #[must_use]
    pub const fn origin(&self) -> (i32, i32) {
        self.origin
    }

    #[must_use]
    pub fn transform(&self) -> Transform {
        let (x, y) = self.origin;

        Transform::from_scale(self.scale(), self.scale()).post_translate(-x as f32, -y as f32)
    }

    #[must_use]
    pub fn device_pixel(&self, (x, y): (f32, f32)) -> (i32, i32) {
        (
            (x * self.scale()).round() as i32,
            (y * self.scale()).round() as i32,
        )
    }

    #[must_use]
    pub const fn on_pixmap(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x - self.origin.0, y - self.origin.1)
    }
}
