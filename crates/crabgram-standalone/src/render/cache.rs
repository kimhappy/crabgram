use std::collections::HashMap;

use crabgram_styling::Framing;
use tiny_skia::Pixmap;

use super::{
    canvas::{screen_size, snapped},
    chrome::Art,
    pixels::Picture,
    stock::BackgroundSpot,
    text::{GlyphKey, GlyphMask},
};

pub struct Cache {
    scale: f32,
    size: (u32, u32),
    pub(super) frames: HashMap<String, HashMap<(Framing, u32), Picture>>,
    pub(super) art: HashMap<Art, Pixmap>,
    pub(super) glyphs: HashMap<GlyphKey, Option<GlyphMask>>,
    pub(super) clipped: HashMap<String, HashMap<BackgroundSpot, Pixmap>>,
    pub(super) dimmed: Option<Pixmap>,
    pub(super) number: String,
}

impl Cache {
    #[must_use]
    pub fn new(scale: f32) -> Self {
        Self {
            scale: snapped(scale),
            size: screen_size(scale),
            frames: HashMap::new(),
            art: HashMap::new(),
            glyphs: HashMap::new(),
            clipped: HashMap::new(),
            dimmed: None,
            number: String::new(),
        }
    }

    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    pub fn rescale(&mut self, scale: f32) -> bool {
        let other = screen_size(scale) != self.size;

        if other {
            *self = Self::new(scale);
        }

        other
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new(1.0)
    }
}
