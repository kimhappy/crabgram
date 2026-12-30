use std::{collections::HashMap, path::Path};

use crabgram_styling::{Styling, ui::Model};
use tiny_skia::{Pixmap, PixmapMut};

#[cfg(test)]
use super::pixels::blank;
use super::{
    cache::Cache,
    canvas::{Canvas, screen_size},
    layers::Layers,
    look,
    page::draw_about,
    state::{Overlay, State},
};

pub type Images = HashMap<String, Pixmap>;

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    model: &'a Model,
    state: &'a State,
    images: &'a Images,
}

impl<'a> Scene<'a> {
    #[must_use]
    pub const fn new(model: &'a Model, state: &'a State, images: &'a Images) -> Self {
        Self {
            model,
            state,
            images,
        }
    }

    #[must_use]
    pub const fn model(self) -> &'a Model {
        self.model
    }

    #[must_use]
    pub const fn state(self) -> &'a State {
        self.state
    }

    #[must_use]
    pub const fn images(self) -> &'a Images {
        self.images
    }
}

#[must_use]
pub fn load_images(bundle: &Path, model: &Model) -> Images {
    let styling = Styling::default().with_block_settings(model.settings().clone());

    styling
        .images(model.controls())
        .into_keys()
        .filter_map(|path| {
            let file = bundle.join(path);

            Pixmap::load_png(&file)
                .inspect_err(|error| {
                    eprintln!("styling: cannot load {}: {error}", file.display());
                })
                .ok()
                .map(|image| (path.to_owned(), image))
        })
        .collect()
}

#[derive(Default)]
pub struct Renderer {
    layers: Layers,
    cache: Cache,
}

impl Renderer {
    fn rescale(&mut self, scale: f32) {
        if self.cache.rescale(scale) {
            self.layers = Layers::default();
        }
    }

    pub fn canvas<'a>(&'a mut self, pixmap: PixmapMut<'a>, scale: f32) -> Canvas<'a> {
        self.rescale(scale);
        Canvas::new(pixmap, &mut self.cache)
    }

    pub fn render(&mut self, screen: PixmapMut<'_>, scene: Scene, scale: f32) {
        debug_assert_eq!(
            (screen.width(), screen.height()),
            screen_size(scale),
            "the screen is as large as the scale makes it"
        );

        self.rescale(scale);

        let mut screen = Canvas::new(screen, &mut self.cache);

        match scene.state.overlay() {
            Overlay::About => draw_about(&mut screen, scene),
            Overlay::Menu => {
                self.layers.draw(&mut screen, scene);
                look::menu(
                    &mut screen,
                    scene.model.settings().about().is_some(),
                    scene.state.menu_seconds(),
                );
            }
            Overlay::None => self.layers.draw(&mut screen, scene),
        }
    }

    #[cfg(test)]
    pub fn rendered(&mut self, scene: Scene, scale: f32) -> Pixmap {
        let mut screen = blank(screen_size(scale));

        self.render(screen.as_mut(), scene, scale);
        screen
    }
}

#[must_use]
#[cfg(test)]
pub fn render(scene: Scene, scale: f32) -> Pixmap {
    Renderer::default().rendered(scene, scale)
}
