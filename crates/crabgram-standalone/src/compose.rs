use tiny_skia::{Pixmap, PixmapMut};

use crate::{
    CONTENT,
    render::{self, Renderer, Scene},
    strip::Strip,
};

#[derive(Default)]
pub struct Composer {
    renderer: Renderer,
    canvas: Option<Pixmap>,
    bar: Option<Pixmap>,
    bar_drawn: Option<(u64, (u32, u32))>,
    listed: bool,
}

impl Composer {
    pub fn compose(&mut self, strip: &Strip, scene: Scene, scale: f32) -> Option<&Pixmap> {
        let (width, screen_height) = render::screen_size(scale);
        let height = (CONTENT.1 as f32 * scale).round() as u32;
        let screen_top = height.saturating_sub(screen_height);
        let bar_size = (width, screen_top);
        let bar_key = (strip.revision(), bar_size);

        let redrawn = self.bar_drawn != Some(bar_key);

        if redrawn {
            let bar = render::resized(&mut self.bar, bar_size)?;

            strip.draw_bar(&mut self.renderer.canvas(bar.as_mut(), scale));
            self.bar_drawn = Some(bar_key);
        }

        let canvas = render::resized(&mut self.canvas, (width, screen_top + screen_height))?;

        if let Some(bar) = self.bar.as_ref().filter(|_| redrawn || self.listed) {
            render::blit(&mut canvas.as_mut(), bar, (0, 0));
        }

        let below_bar = screen_top as usize * width as usize * 4;
        let screen =
            PixmapMut::from_bytes(&mut canvas.data_mut()[below_bar..], width, screen_height)?;

        self.renderer.render(screen, scene, scale);

        self.listed = strip.is_listing();

        if self.listed {
            strip.draw_overlay(&mut self.renderer.canvas(canvas.as_mut(), scale));
        }

        Some(canvas)
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crabgram::{Choice, ControlState, Controls};
    use crabgram_styling::{BlockSettings, Overlays, Widget, host, ui::Model};
    use rstest::rstest;
    use tiny_skia::Color;

    use super::*;
    use crate::{
        plugin::PortIndex,
        render::{Images, State, look::ScreenPoint},
        strip::{self, ContentPoint},
    };

    fn model() -> Model {
        Model::new(
            "urn:crabgram:test",
            "Probe",
            NonZeroU32::new(2).unwrap(),
            Vec::new(),
            BlockSettings::default(),
        )
    }

    fn picture(composer: &mut Composer, strip: &Strip, scale: f32) -> Option<Vec<u8>> {
        let model = model();
        let (state, images) = (State::new(&model, None), Images::new());

        composer
            .compose(strip, Scene::new(&model, &state, &images), scale)
            .map(|it| it.data().to_vec())
    }

    #[rstest]
    fn composing_again_settles_on_one_picture() {
        let mut strip = Strip::new(2);

        strip.set_status("plugin 48000 Hz");

        for scale in [1.0, 1.13, 1.37, 2.0] {
            let mut composer = Composer::default();

            (0..16).for_each(|_| {
                picture(&mut composer, &strip, scale);
            });
            assert_eq!(
                picture(&mut composer, &strip, scale),
                picture(&mut composer, &strip, scale),
                "the bar at {scale} settles"
            );
        }
    }

    #[rstest]
    fn the_canvas_is_as_high_as_the_window() {
        let strip = Strip::new(2);
        let scale = 1.13;
        let device = |pixels: u32| (pixels as f32 * scale).round() as u32;
        let window = device(host::SCREEN.1 + u32::from(strip::HEIGHT));
        let model = model();
        let (state, images) = (State::new(&model, None), Images::new());

        assert_ne!(
            device(u32::from(strip::HEIGHT)) + device(host::SCREEN.1),
            window
        );
        assert_eq!(
            Composer::default()
                .compose(&strip, Scene::new(&model, &state, &images), scale)
                .map(Pixmap::height),
            Some(window)
        );
    }

    #[rstest]
    fn every_pixel_is_covered_at_any_scale() {
        let strip = Strip::new(2);

        for scale in [1.0, 1.07, 1.13, 1.25, 1.37, 1.5, 1.75, 2.0] {
            let picture = picture(&mut Composer::default(), &strip, scale).unwrap();

            assert!(
                picture
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|pixel| pixel[3] == u8::MAX),
                "a row shows through at {scale}"
            );
        }
    }

    #[rstest]
    fn a_new_status_and_a_closed_list_show_as_on_a_fresh_canvas() {
        let mut strip = Strip::new(2);
        let mut composer = Composer::default();
        let scale = 1.13;
        let fresh = |strip: &Strip| picture(&mut Composer::default(), strip, scale);

        picture(&mut composer, &strip, scale);
        strip.set_status("audio failed");
        assert_eq!(picture(&mut composer, &strip, scale), fresh(&strip));

        assert_eq!(strip.press(ContentPoint::new(100.0, 16.0)), None);
        assert!(strip.is_listing());
        assert_eq!(picture(&mut composer, &strip, scale), fresh(&strip));

        assert_eq!(strip.press(ContentPoint::new(5_000.0, 5_000.0)), None);
        assert_eq!(picture(&mut composer, &strip, scale), fresh(&strip));
    }

    #[derive(Choice)]
    enum Wave {
        Sine,
        Square,
    }

    #[derive(Controls)]
    struct Crowd {
        first: f32,
        second: f32,
        wave: Wave,
        #[control(output)]
        level: f32,
        frozen: bool,
        third: f32,
        fourth: f32,
        fifth: f32,
        sixth: f32,
    }

    fn crowd() -> Model {
        let knob = Widget::new("knob.png")
            .with_background("panel.png")
            .with_overlays(
                Overlays::default()
                    .with_inactive("inactive.png")
                    .with_blocked("blocked.png"),
            );

        Model::new(
            "urn:crabgram:test",
            "Crowd",
            NonZeroU32::new(2).unwrap(),
            Crowd::CONTROLS.to_vec(),
            BlockSettings::default()
                .with_background("background.png")
                .with_about("about.png")
                .with_knob(knob),
        )
    }

    fn crowd_images() -> Images {
        [
            ("background.png", (2 * host::SCREEN.0, host::SCREEN.1)),
            ("about.png", host::ABOUT),
            ("panel.png", (230, 160)),
            ("inactive.png", (420, 190)),
            ("blocked.png", (260, 200)),
            ("knob.png", (1_000, 200)),
        ]
        .into_iter()
        .map(|(path, (width, height))| {
            let mut image = Pixmap::new(width, height).unwrap();

            for (index, pixel) in (0..width * height).zip(image.pixels_mut()) {
                let (x, y) = (index % width, index / width);

                *pixel = Color::from_rgba8((x / 5) as u8, (y * 3) as u8, (x ^ y) as u8, 0xa0)
                    .premultiply()
                    .to_color_u8();
            }

            (path.to_owned(), image)
        })
        .collect()
    }

    struct Dice(u32);

    impl Dice {
        fn below(&mut self, end: u32) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 % end
        }

        fn point(&mut self, height: u32) -> (f32, f32) {
            (self.below(host::SCREEN.0) as f32, self.below(height) as f32)
        }

        fn on_screen(&mut self) -> ScreenPoint {
            let (x, y) = self.point(host::SCREEN.1);

            ScreenPoint::new(x, y)
        }

        fn on_strip(&mut self) -> ContentPoint {
            let (x, y) = self.point(2 * u32::from(strip::HEIGHT));

            ContentPoint::new(x, y)
        }

        fn state(&mut self) -> ControlState {
            [
                ControlState::Normal,
                ControlState::Inactive,
                ControlState::Blocked,
            ][self.below(3) as usize]
        }
    }

    #[rstest]
    #[case(1)]
    #[case(2)]
    #[case(3)]
    fn any_run_of_events_draws_what_a_fresh_composer_does(#[case] seed: u32) {
        let (model, images) = (crowd(), crowd_images());
        let mut dice = Dice(seed);
        let (mut composer, mut strip) = (Composer::default(), Strip::new(2));
        let mut state = State::new(&model, None);
        let mut scale = 1.0;
        let ignore = |_: PortIndex, _: f32| ();

        for step in 0..30 {
            let control = dice.below(model.controls().len() as u32) as usize;
            let event = dice.below(16);

            match event {
                0 | 1 => state.set_value(control, dice.below(3) as f32 / 2.0),
                2 => state.set_state(control, dice.state()),
                3..=5 => state.pointer_down(&model, dice.on_screen(), ignore),
                6 | 7 => state.pointer_move(&model, dice.on_screen(), ignore),
                8 => state.pointer_up(),
                9 => state.wheel(&model, dice.on_screen(), 7, ignore),
                10 | 11 => drop(state.advance(0.03)),
                12 => drop(state.escape()),
                13 => {
                    if let Some(change) = strip.press(dice.on_strip()) {
                        strip.apply(&change);
                    }
                }
                14 => strip.show_tempo(dice.below(300) as f32),
                _ => scale = [1.0, 1.0007, 1.13, 1.5][dice.below(4) as usize],
            }

            let scene = Scene::new(&model, &state, &images);
            let remembered = composer.compose(&strip, scene, scale).unwrap();
            let mut fresh = Composer::default();
            let fresh = fresh.compose(&strip, scene, scale).unwrap();

            assert!(
                remembered.data() == fresh.data(),
                "step {step}, event {event} at scale {scale}"
            );
        }
    }
}
