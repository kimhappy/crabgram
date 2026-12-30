use crabgram::ControlState;
use crabgram_styling::{
    Alignment, BlockSettings, Button, Bypass, FrameCount, Framing, Image, Pagination, Slot, Widget,
    host, ui::Model,
};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Rect, Transform};

use super::{
    cache::Cache,
    canvas::Canvas,
    look::{self, Area, Ring},
    pixels::{Picture, blank, paste, size},
    renderer::{Images, Scene},
    state::Focus,
    stock,
};

fn frame(image: &Pixmap, framing: Framing, index: u32) -> Pixmap {
    let cut = framing.cut(size(image));
    let (x, y) = cut.offset(index);
    let mut frame = blank(cut.frame());

    paste(
        &mut frame.as_mut(),
        image,
        (-x.cast_signed(), -y.cast_signed()),
    );
    frame
}

pub(super) fn scaled_frame<'a>(
    cache: &'a mut Cache,
    image: &Pixmap,
    path: &str,
    framing: Framing,
    index: u32,
) -> &'a Picture {
    let scale = cache.scale();

    cache
        .frames
        .entry(path.to_owned())
        .or_default()
        .entry((framing, index))
        .or_insert_with(|| {
            let cut = frame(image, framing, index);

            #[expect(clippy::float_cmp, reason = "only an exact 1 needs no stretching")]
            let unscaled = scale == 1.0;

            if unscaled {
                return Picture::new(cut);
            }

            let mut stretched = blank((
                ((cut.width() as f32 * scale).round() as u32).max(1),
                ((cut.height() as f32 * scale).round() as u32).max(1),
            ));
            let (across, down) = (
                stretched.width() as f32 / cut.width() as f32,
                stretched.height() as f32 / cut.height() as f32,
            );

            stretched.draw_pixmap(
                0,
                0,
                cut.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bicubic,
                    ..PixmapPaint::default()
                },
                Transform::from_scale(across, down),
                None,
            );
            Picture::new(stretched)
        })
}

pub(super) fn draw(
    canvas: &mut Canvas<'_>,
    images: &Images,
    path: &str,
    framing: Framing,
    index: u32,
    place: (i32, i32),
) {
    let Some(image) = images.get(path) else {
        return;
    };
    let at = canvas.on_pixmap(canvas.device_pixel(look::point(place)));
    let (pixmap, cache) = canvas.parts();

    scaled_frame(cache, image, path, framing, index).draw(pixmap, at);
}

fn aligned(image: &Image, (width, height): (u32, u32), default: Alignment) -> (i32, i32) {
    let (screen_width, screen_height) = host::SCREEN;
    let free_x = screen_width.cast_signed() - width.cast_signed();
    let free_y = screen_height.cast_signed() - height.cast_signed();
    let (x, y) = match image.alignment().unwrap_or(default) {
        Alignment::TopLeft => (0, 0),
        Alignment::TopMid => (free_x / 2, 0),
        Alignment::TopRight => (free_x, 0),
        Alignment::LeftMid => (0, free_y / 2),
        Alignment::Center => (free_x / 2, free_y / 2),
        Alignment::RightMid => (free_x, free_y / 2),
        Alignment::BottomLeft => (0, free_y),
        Alignment::BottomMid => (free_x / 2, free_y),
        Alignment::BottomRight => (free_x, free_y),
    };

    let (offset_x, offset_y) = image.offset();

    (x + offset_x, y + offset_y)
}

fn draw_top_bar(canvas: &mut Canvas<'_>, scene: Scene) {
    let (model, state, images) = (scene.model(), scene.state(), scene.images());
    let bypassed = state.bypassed();
    let settings = model.settings();
    let bar = settings.top_bar();
    let bypass = settings.bypass();

    if bar.is_none_or(|it| it.background().is_none()) {
        look::top_bar(canvas, model.name(), bypassed, state.active_scene_only());
    }

    [
        (bar.and_then(|it| it.background()), (0, 0)),
        (
            bar.and_then(|it| it.block_name()),
            host::position::BLOCK_NAME,
        ),
        (
            bypass.and_then(|it| it.background()),
            host::position::BYPASS,
        ),
        (
            bar.and_then(|it| it.scene_control()).map(|it| {
                if state.active_scene_only() {
                    it.active_scene()
                } else {
                    it.all_scenes()
                }
            }),
            host::position::SCENE_CONTROL,
        ),
    ]
    .into_iter()
    .filter_map(|(image, place)| Some((image?, place)))
    .for_each(|(image, place)| draw(canvas, images, image.path(), Framing::Free, 0, place));

    if let Some((path, framing)) = bypass.map(Bypass::switch_framing) {
        draw(
            canvas,
            images,
            path,
            framing,
            u32::from(bypassed),
            host::position::BYPASS,
        );
    }

    [
        (Button::Close, host::position::CLOSE),
        (Button::Remove, host::position::BUTTONS[0]),
        (Button::Swap, host::position::BUTTONS[1]),
        (Button::More, host::position::BUTTONS[2]),
    ]
    .into_iter()
    .filter_map(|(button, place)| Some((bar?.buttons().get(&button)?, button, place)))
    .for_each(|(path, button, place)| draw(canvas, images, path, button.framing(), 0, place));

    if state.focus() == Some(Focus::Bypass) {
        let ring = if bypass.is_some() {
            Ring::StyledSwitch
        } else {
            Ring::Switch
        };

        look::ring(canvas, Area::at(host::position::BYPASS, host::BYPASS), ring);
    }
}

const SHIFT: f32 = 1.0;

pub(super) fn origin(slot: &Slot) -> (f32, f32) {
    (slot.x() as f32 - SHIFT, host::WIDGET_TOP as f32)
}

fn draw_widget(canvas: &mut Canvas<'_>, scene: Scene, slot: &Slot) {
    match scene.model().settings().widget_of(slot.control()) {
        Some(widget) => styled_parts(scene, widget, slot).for_each(|part| {
            draw(
                canvas,
                scene.images(),
                part.path,
                part.framing,
                part.index,
                part.place,
            );
        }),
        None => stock::draw_widget(canvas, scene, slot, origin(slot)),
    }
}

struct Part<'a> {
    path: &'a str,
    framing: Framing,
    index: u32,
    place: (i32, i32),
    size: (u32, u32),
}

fn styled_parts<'a>(
    scene: Scene<'a>,
    widget: &'a Widget,
    slot: &Slot,
) -> impl Iterator<Item = Part<'a>> {
    let (state, images) = (scene.state(), scene.images());
    let (left, top) = origin(slot);
    let place = (left as i32, top as i32);
    let whole = move |path: &'a str| {
        Some(Part {
            path,
            framing: Framing::Free,
            index: 0,
            place,
            size: size(images.get(path)?),
        })
    };
    let overlay = match state.states()[slot.position()] {
        ControlState::Inactive => widget.overlays().inactive(),
        ControlState::Blocked => widget.overlays().blocked(),
        ControlState::Normal => None,
    };
    let path = widget.control().path();
    let control = images.get(path).map(|file| {
        let framing = Framing::control(FrameCount::AtLeast(2));
        let cut = framing.cut(size(file));
        let (width, height) = cut.frame();
        let (widget_width, widget_height) = host::WIDGET;
        let normalized = slot.control().normalized(state.values()[slot.position()]);

        Part {
            path,
            framing,
            index: (normalized * cut.frames().saturating_sub(1) as f32).round() as u32,
            place: (
                place.0 + (widget_width.cast_signed() - width.cast_signed()) / 2,
                place.1 + (widget_height.cast_signed() - height.cast_signed()) / 2,
            ),
            size: (width, height),
        }
    });

    [
        widget.background().and_then(|it| whole(it.path())),
        overlay.and_then(whole),
        control,
    ]
    .into_iter()
    .flatten()
}

const fn dots(settings: &BlockSettings) -> Option<&Image> {
    match settings.pagination() {
        Some(Pagination::Dots(image)) => Some(image),
        Some(Pagination::Button(_)) | None => None,
    }
}

#[must_use]
pub fn styled_dots(model: &Model, images: &Images) -> Option<Area> {
    let image = dots(model.settings())?;
    let pages = model.settings().pages(model.controls());
    let frame = Framing::row(pages)
        .cut(size(images.get(image.path())?))
        .frame();
    let (x, y) = aligned(image, frame, Alignment::BottomMid);

    Some(Area::at((x - look::DOTS_SHIFT as i32, y), frame))
}

fn draw_dots(canvas: &mut Canvas<'_>, scene: Scene, page: u32) {
    let (model, state, images) = (scene.model(), scene.state(), scene.images());

    match (dots(model.settings()), state.dots()) {
        (Some(image), Some(area)) => draw(
            canvas,
            images,
            image.path(),
            Framing::row(state.pages()),
            page,
            (area.x() as i32, area.y() as i32),
        ),
        _ => look::dots(canvas, state.pages(), page),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Layer {
    Inputs,
    Outputs,
}

impl Layer {
    pub(super) fn holds(self, slot: &Slot) -> bool {
        slot.control().is_output() == (self == Self::Outputs)
    }
}

pub(super) fn whole((width, height): (u32, u32)) -> Rect {
    Rect::from_xywh(0.0, 0.0, width as f32, height as f32).expect("the screen has a positive size")
}

fn device_area(place: (f32, f32), size: (u32, u32), scale: f32) -> Option<Rect> {
    Rect::from_xywh(
        place.0 * scale,
        place.1 * scale,
        size.0 as f32 * scale,
        size.1 as f32 * scale,
    )?
    .outset(1.0, 1.0)
}

/// A stock widget reaches everywhere: its text has no bounds.
pub(super) fn reach(canvas: &Canvas<'_>, scene: Scene, slot: &Slot) -> Rect {
    let widget_size = (host::span_width(slot.slots()), host::WIDGET.1);
    let area = |place, size| device_area(place, size, canvas.scale());

    scene
        .model()
        .settings()
        .widget_of(slot.control())
        .and_then(|widget| {
            styled_parts(scene, widget, slot)
                .map(|part| area(look::point(part.place), part.size))
                .fold(area(origin(slot), widget_size), |reach, part| {
                    reach?.join(&part?)
                })
        })
        .unwrap_or_else(|| whole(canvas.size()))
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
}

pub(super) fn draw_backdrop(canvas: &mut Canvas<'_>, scene: Scene, page: u32) {
    look::clear(canvas);

    if let Some(background) = scene.model().settings().background() {
        draw(
            canvas,
            scene.images(),
            background.path(),
            Framing::pages(scene.state().pages()),
            page,
            (0, 0),
        );
    }
}

pub(super) fn draw_widgets(
    canvas: &mut Canvas<'_>,
    scene: Scene,
    page: u32,
    layer: Layer,
    area: Rect,
) {
    let state = scene.state();

    state
        .slots()
        .iter()
        .filter(|slot| slot.page() == page && layer.holds(slot))
        .for_each(|slot| {
            if !overlap(reach(canvas, scene, slot), area) {
                return;
            }

            draw_widget(canvas, scene, slot);

            if state.focus() == Some(Focus::Widget(slot.position())) {
                let (x, y) = origin(slot);
                let area = Area::new(
                    x,
                    y,
                    host::span_width(slot.slots()) as f32,
                    host::WIDGET.1 as f32,
                );

                look::ring(canvas, area, Ring::Widget);
            }
        });
}

pub(super) fn draw_chrome(canvas: &mut Canvas<'_>, scene: Scene, page: u32) {
    draw_top_bar(canvas, scene);
    draw_dots(canvas, scene, page);
    look::edge_meters(canvas);
}

const ABOUT_NAME_X: i32 = (host::SCREEN.0 as i32 - host::WIDGET.0 as i32) / 2;

pub(super) fn draw_about(canvas: &mut Canvas<'_>, scene: Scene) {
    let (model, images) = (scene.model(), scene.images());
    let settings = model.settings();
    let bar = settings.top_bar();
    let name = bar.and_then(|it| it.block_name());

    look::clear(canvas);

    if let Some(about) = settings.about() {
        draw(
            canvas,
            images,
            about.path(),
            Framing::Free,
            0,
            (0, host::TOP_BAR.1 as i32),
        );
    }

    if let Some(background) = bar.and_then(|it| it.background()) {
        draw(canvas, images, background.path(), Framing::Free, 0, (0, 0));
    } else {
        look::back_bar(canvas, if name.is_some() { "" } else { model.name() });
    }

    if let Some(path) = bar.and_then(|it| it.buttons().get(&Button::Back)) {
        draw(
            canvas,
            images,
            path,
            Button::Back.framing(),
            0,
            host::position::CLOSE,
        );
    }

    if let Some(name) = name {
        draw(
            canvas,
            images,
            name.path(),
            Framing::Free,
            0,
            (ABOUT_NAME_X, host::position::BLOCK_NAME.1),
        );
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crabgram::Controls;
    use crabgram_styling::{Overlays, Parameter, TopBar};
    use rstest::rstest;
    use tiny_skia::Color;

    use super::*;
    use crate::render::{
        look::ScreenPoint,
        renderer::render,
        state::{Overlay, State},
    };

    #[derive(Controls)]
    struct Knobs {
        first: f32,
        second: f32,
    }

    const IMAGES: [(&str, (u32, u32), u32); 17] = [
        ("background", host::SCREEN, 2),
        ("about", host::ABOUT, 1),
        ("bar", host::TOP_BAR, 1),
        ("name", host::BLOCK_NAME, 1),
        ("active scene", host::SCENE_CONTROL, 1),
        ("all scenes", host::SCENE_CONTROL, 1),
        ("switch", host::BYPASS, 2),
        ("remove", (50, 50), 2),
        ("swap", (50, 50), 2),
        ("more", (50, 50), 2),
        ("dots", DOTS, 2),
        ("panel", host::WIDGET, 1),
        ("inactive", OVERLAY, 1),
        ("blocked", OVERLAY, 1),
        ("knob", KNOB, 3),
        ("close", (85, 50), 2),
        ("back", (85, 50), 2),
    ];
    const FIRST_STACKED: usize = 14;
    const DOTS: (u32, u32) = (60, 20);
    const OVERLAY: (u32, u32) = (170, 140);
    const KNOB: (u32, u32) = (101, 101);

    type Bounds = (i32, i32, u32, u32);

    const fn at((x, y): (i32, i32), (width, height): (u32, u32)) -> Bounds {
        (x, y, width, height)
    }

    fn frame_color(image: usize, frame: u32) -> Color {
        Color::from_rgba8(10 * image as u8 + 5, 100 * frame as u8, 200, 255)
    }

    fn images() -> Images {
        IMAGES
            .into_iter()
            .enumerate()
            .map(|(image, (path, (width, height), frames))| {
                let (across, down) = if image < FIRST_STACKED {
                    (frames, 1)
                } else {
                    (1, frames)
                };
                let mut pixmap = blank((width * across, height * down));

                for (index, pixel) in (0..).zip(pixmap.pixels_mut()) {
                    let (x, y) = (index % (width * across), index / (width * across));
                    let on_outline = |at: u32, length: u32| !(2..length - 2).contains(&at);

                    if on_outline(x % width, width) || on_outline(y % height, height) {
                        *pixel = frame_color(image, x / width + y / height)
                            .premultiply()
                            .to_color_u8();
                    }
                }

                (path.to_owned(), pixmap)
            })
            .collect()
    }

    fn bounds(screen: &Pixmap, color: Color) -> Option<Bounds> {
        let color = color.premultiply().to_color_u8();
        let places = || {
            (0..)
                .zip(screen.pixels())
                .filter(|(_, pixel)| **pixel == color)
                .map(|(index, _)| (index % screen.width(), index / screen.width()))
        };
        let (left, right) = (
            places().map(|(x, _)| x).min()?,
            places().map(|(x, _)| x).max()?,
        );
        let (top, bottom) = (places().next()?.1, places().last()?.1);
        let (width, height) = (right - left + 1, bottom - top + 1);
        let is_outline = places().count() < (width * height / 2) as usize;

        is_outline.then_some((left.cast_signed(), top.cast_signed(), width, height))
    }

    fn model(dots: Image) -> Model {
        let overlays = Overlays::default()
            .with_inactive("inactive")
            .with_blocked("blocked");
        let knob = Widget::new("knob")
            .with_background("panel")
            .with_overlays(overlays);
        let bar = TopBar::default()
            .with_background("bar")
            .with_block_name("name")
            .with_scene_control("active scene", "all scenes")
            .with_button(Button::Close, "close")
            .with_button(Button::Remove, "remove")
            .with_button(Button::Swap, "swap")
            .with_button(Button::More, "more")
            .with_button(Button::Back, "back");

        Model::new(
            "urn:crabgram:test",
            "Knobs",
            NonZeroU32::MIN,
            Knobs::CONTROLS.to_vec(),
            BlockSettings::default()
                .with_background("background")
                .with_about("about")
                .with_top_bar(bar)
                .with_bypass(Bypass::new("switch"))
                .with_pagination(Pagination::Dots(dots))
                .with_parameter(
                    Parameter::of(Knobs::SECOND)
                        .with_pin(7)
                        .with_widget(knob.clone()),
                )
                .with_knob(knob),
        )
    }

    const PAGE: Bounds = at((0, 60), host::ABOUT);

    #[rstest]
    #[case::first_page(
        |_: &Model, state: &mut State| {
            state.set_value(0, 0.5);
            state.set_state(0, ControlState::Inactive);
        },
        &[
            ("background", 0, PAGE),
            ("active scene", 0, at(host::position::SCENE_CONTROL, host::SCENE_CONTROL)),
            ("name", 0, at(host::position::BLOCK_NAME, host::BLOCK_NAME)),
            ("switch", 0, at(host::position::BYPASS, host::BYPASS)),
            ("close", 0, at(host::position::CLOSE, (85, 50))),
            ("remove", 0, at(host::position::BUTTONS[0], (50, 50))),
            ("swap", 0, at(host::position::BUTTONS[1], (50, 50))),
            ("more", 0, at(host::position::BUTTONS[2], (50, 50))),
            ("dots", 0, at((680, 260), DOTS)),
            ("panel", 0, at((27, 98), host::WIDGET)),
            ("inactive", 0, at((27, 98), OVERLAY)),
            ("knob", 1, at((66, 120), KNOB)),
        ],
    )]
    #[case::second_page_bypassed_for_all_scenes(
        |model: &Model, state: &mut State| {
            state.pointer_down(model, ScreenPoint::new(1_080.0, 30.0), |_, _| ());
            state.sync(model, |_| (0.0, ControlState::Normal));
            state.set_position(1.0);
            state.set_value(1, 1.0);
            state.set_state(1, ControlState::Blocked);
        },
        &[
            ("background", 1, PAGE),
            ("all scenes", 0, at(host::position::SCENE_CONTROL, host::SCENE_CONTROL)),
            ("name", 0, at(host::position::BLOCK_NAME, host::BLOCK_NAME)),
            ("switch", 1, at(host::position::BYPASS, host::BYPASS)),
            ("close", 0, at(host::position::CLOSE, (85, 50))),
            ("remove", 0, at(host::position::BUTTONS[0], (50, 50))),
            ("swap", 0, at(host::position::BUTTONS[1], (50, 50))),
            ("more", 0, at(host::position::BUTTONS[2], (50, 50))),
            ("dots", 1, at((680, 260), DOTS)),
            ("panel", 0, at((264, 98), host::WIDGET)),
            ("blocked", 0, at((264, 98), OVERLAY)),
            ("knob", 2, at((303, 120), KNOB)),
        ],
    )]
    #[case::about(
        |_: &Model, state: &mut State| state.set_overlay(Overlay::About),
        &[
            ("about", 0, PAGE),
            ("name", 0, at((622, 5), host::BLOCK_NAME)),
            ("back", 0, at(host::position::CLOSE, (85, 50))),
        ],
    )]
    fn every_styling_image_shows_in_its_place(
        #[case] prepare: fn(&Model, &mut State),
        #[case] shown: &[(&str, u32, Bounds)],
        #[values(1, 2)] scale: u32,
    ) {
        let (model, images) = (model("dots".into()), images());
        let mut state = State::new(&model, styled_dots(&model, &images));

        prepare(&model, &mut state);

        let screen = render(Scene::new(&model, &state, &images), scale as f32);
        let scaled = |(x, y, width, height): Bounds| {
            let along = scale.cast_signed();

            (x * along, y * along, width * scale, height * scale)
        };

        for (image, (path, _, frames)) in IMAGES.into_iter().enumerate() {
            for frame in 0..frames {
                let place = shown
                    .iter()
                    .find(|(shown, index, _)| (*shown, *index) == (path, frame))
                    .map(|&(_, _, place)| place)
                    .or_else(|| (path == "bar").then_some(at((0, 0), host::TOP_BAR)));

                assert_eq!(
                    bounds(&screen, frame_color(image, frame)),
                    place.map(scaled),
                    "frame {frame} of {path}"
                );
            }
        }
    }

    #[rstest]
    #[case(None, (682, 260))]
    #[case(Some(Alignment::TopLeft), (0, 0))]
    #[case(Some(Alignment::TopMid), (682, 0))]
    #[case(Some(Alignment::TopRight), (1_364, 0))]
    #[case(Some(Alignment::LeftMid), (0, 130))]
    #[case(Some(Alignment::Center), (682, 130))]
    #[case(Some(Alignment::RightMid), (1_364, 130))]
    #[case(Some(Alignment::BottomLeft), (0, 260))]
    #[case(Some(Alignment::BottomMid), (682, 260))]
    #[case(Some(Alignment::BottomRight), (1_364, 260))]
    fn styled_dots_sit_where_they_are_aligned_and_moved(
        #[case] alignment: Option<Alignment>,
        #[case] (x, y): (i32, i32),
    ) {
        let image = Image::new("dots").with_offset(3, -4);
        let image = match alignment {
            Some(alignment) => image.with_alignment(alignment),
            None => image,
        };
        let area = styled_dots(&model(image), &images()).unwrap();

        assert_eq!(
            (area.x() as i32, area.y() as i32),
            (x + 3 - look::DOTS_SHIFT as i32, y - 4)
        );
    }
}
