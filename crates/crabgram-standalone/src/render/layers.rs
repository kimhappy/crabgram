use std::collections::HashMap;

use crabgram::ControlState;
use tiny_skia::{Pixmap, Rect};

use super::{
    canvas::Canvas,
    page::{Layer, draw_backdrop, draw_chrome, draw_widgets, reach, whole},
    pixels::{Piece, blank, blit, copy, pieces, resized},
    renderer::Scene,
    state::Focus,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    value: f32,
    state: ControlState,
    focused: bool,
    reach: Rect,
}

fn drawn_inputs(canvas: &Canvas<'_>, scene: Scene, page: u32) -> impl Iterator<Item = Drawn> {
    let state = scene.state();

    state
        .slots()
        .iter()
        .filter(move |slot| slot.page() == page && Layer::Inputs.holds(slot))
        .map(move |slot| Drawn {
            value: state.values()[slot.position()],
            state: state.states()[slot.position()],
            focused: state.focus() == Some(Focus::Widget(slot.position())),
            reach: reach(canvas, scene, slot),
        })
}

fn outdated(before: &[Drawn], now: impl Iterator<Item = Drawn>) -> Option<Rect> {
    before
        .iter()
        .zip(now)
        .filter(|(before, now)| *before != now)
        .filter_map(|(before, now)| before.reach.join(&now.reach))
        .reduce(|area, reach| area.join(&reach).unwrap_or(area))
}

struct InputLayer {
    widgets: Option<Vec<Drawn>>,
    backdrop: Pixmap,
    pixmap: Pixmap,
}

impl InputLayer {
    fn bare(screen: &mut Canvas<'_>, scene: Scene, page: u32) -> Self {
        let mut backdrop = blank(screen.size());

        draw_backdrop(
            &mut Canvas::new(backdrop.as_mut(), screen.cache()),
            scene,
            page,
        );

        Self {
            widgets: None,
            pixmap: blank(screen.size()),
            backdrop,
        }
    }
}

#[derive(Default)]
struct Pages {
    inputs: HashMap<u32, InputLayer>,
    layered: Option<Pixmap>,
}

impl Pages {
    fn refresh(&mut self, screen: &mut Canvas<'_>, scene: Scene, page: u32) {
        let size = screen.size();
        let everywhere = whole(size);
        let layer = self
            .inputs
            .entry(page)
            .or_insert_with(|| InputLayer::bare(screen, scene, page));
        let area = layer.widgets.as_ref().map_or(Some(everywhere), |before| {
            outdated(before, drawn_inputs(screen, scene, page))
        });
        let Some((area, pixels)) = area.and_then(|area| Some((area, area.round_out()?))) else {
            return;
        };
        let mut draw_on = |pixmap: &mut Pixmap| {
            copy(pixmap, &layer.backdrop, pixels);
            draw_widgets(
                &mut Canvas::new(pixmap.as_mut(), screen.cache()),
                scene,
                page,
                Layer::Inputs,
                area,
            );
        };

        if area == everywhere {
            draw_on(&mut layer.pixmap);
        } else {
            // The widgets reaching into the area also draw beside it, where they show already.
            let layered = resized(&mut self.layered, size).expect("the screen has a positive size");

            draw_on(layered);
            copy(&mut layer.pixmap, layered, pixels);
        }

        layer.widgets = Some(drawn_inputs(screen, scene, page).collect());
    }

    fn draw(&mut self, screen: &mut Canvas<'_>, scene: Scene, page: u32, shift: i32) {
        let state = scene.state();
        let everywhere = whole(screen.size());

        self.refresh(screen, scene, page);

        let inputs = &self.inputs[&page].pixmap;
        let shows_outputs = state
            .slots()
            .iter()
            .any(|slot| slot.page() == page && Layer::Outputs.holds(slot));

        if shift == 0 {
            blit(screen.pixmap(), inputs, (0, 0));

            if shows_outputs {
                draw_widgets(screen, scene, page, Layer::Outputs, everywhere);
            }
        } else if shows_outputs {
            let layered =
                resized(&mut self.layered, screen.size()).expect("the screen has a positive size");

            layered.data_mut().copy_from_slice(inputs.data());
            draw_widgets(
                &mut Canvas::new(layered.as_mut(), screen.cache()),
                scene,
                page,
                Layer::Outputs,
                everywhere,
            );
            blit(screen.pixmap(), layered, (-shift, 0));
        } else {
            blit(screen.pixmap(), inputs, (-shift, 0));
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ChromeKey {
    bypassed: bool,
    bypass_focused: bool,
    active_scene_only: bool,
    page: u32,
}

#[derive(Default)]
struct Chrome(Option<(ChromeKey, Vec<Piece>)>);

impl Chrome {
    fn pieces(&mut self, scene: Scene, page: u32, screen: &mut Canvas<'_>) -> &[Piece] {
        let state = scene.state();
        let key = ChromeKey {
            bypassed: state.bypassed(),
            bypass_focused: state.focus() == Some(Focus::Bypass),
            active_scene_only: state.active_scene_only(),
            page,
        };

        match &mut self.0 {
            Some((seen, pieces)) if *seen == key => pieces,
            other => {
                let mut layer = blank(screen.size());

                draw_chrome(
                    &mut Canvas::new(layer.as_mut(), screen.cache()),
                    scene,
                    page,
                );
                &other.insert((key, pieces(&layer))).1
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Layers {
    pages: Pages,
    chrome: Chrome,
}

impl Layers {
    pub(super) fn draw(&mut self, screen: &mut Canvas<'_>, scene: Scene) {
        let state = scene.state();
        let position = state.position();
        let lower = position.floor() as u32;
        let width = screen.size().0.cast_signed();
        let shift = ((position - lower as f32) * width as f32).round() as i32;

        self.pages.draw(screen, scene, lower, shift);

        if shift != 0 {
            self.pages.draw(screen, scene, lower + 1, shift - width);
        }

        for piece in self.chrome.pieces(scene, position.round() as u32, screen) {
            piece.draw(screen.pixmap());
        }
    }
}
