use core::{iter, num::NonZeroU32};
use std::{env, fs, process};

use crabgram::{Choice, Control, ControlState, Controls};
use crabgram_styling::{BlockSettings, HostStyle, Overlays, Parameter, Widget, host, ui::Model};
use rstest::rstest;
use tiny_skia::{Color, Pixmap};

use super::{
    look::{self, ScreenPoint},
    page::origin,
    renderer::{self as render, Images, Renderer, Scene, load_images},
    state::{Overlay, State, Target},
    text::{self, Face},
};
use crate::plugin::PortIndex;

#[derive(Choice)]
enum Wave {
    Sine,
    Square,
}

#[derive(Controls)]
struct Params {
    #[control(default = 3.0, min = 0.1, max = 12.0, unit = Hertz, logarithmic)]
    rate: f32,
    shape: Wave,
    #[control(output)]
    level: f32,
}

fn point((x, y): (f32, f32)) -> ScreenPoint {
    ScreenPoint::new(x, y)
}

fn pressed(state: &mut State, model: &Model, pos: (f32, f32)) -> Vec<(u32, f32)> {
    let mut writes = Vec::new();

    state.pointer_down(model, point(pos), |PortIndex(index), value| {
        writes.push((index, value));
    });
    writes
}

fn wheeled(state: &mut State, model: &Model, pos: (f32, f32), steps: i8) -> Vec<(u32, f32)> {
    let mut writes = Vec::new();

    state.wheel(model, point(pos), steps, |PortIndex(index), value| {
        writes.push((index, value));
    });
    writes
}

fn moved(state: &mut State, model: &Model, pos: (f32, f32)) -> Vec<(u32, f32)> {
    let mut writes = Vec::new();

    state.pointer_move(model, point(pos), |PortIndex(index), value| {
        writes.push((index, value));
    });
    writes
}

fn rendered(model: &Model, state: &State, images: &Images, scale: f32) -> Pixmap {
    render::render(Scene::new(model, state, images), scale)
}

fn model() -> Model {
    model_with(BlockSettings::default())
}

fn model_with(settings: BlockSettings) -> Model {
    model_of(Params::CONTROLS, settings)
}

fn model_of(controls: &[Control], settings: BlockSettings) -> Model {
    Model::new(
        "urn:crabgram:test",
        "Tremolo",
        NonZeroU32::new(2).unwrap(),
        controls.to_vec(),
        settings,
    )
}

#[rstest]
fn ui_json_round_trips_every_control() {
    let model = model();
    let mut buffer = Vec::new();

    model
        .write(&mut buffer)
        .expect("writing ui.json never fails on a Vec");
    let read = Model::read(buffer.as_slice()).expect("what write wrote, read reads back");

    assert_eq!(read.name(), model.name());
    assert_eq!(read.layout(), model.layout());
    assert_eq!(read.layout().tempo(), 9);
    assert_eq!(read.controls().len(), model.controls().len());
    assert_eq!(read.controls()[1].labels(), ["Sine", "Square"]);
    assert_eq!(read.controls()[1].symbol(), "shape");
}

#[rstest]
fn resetting_writes_every_input_back_to_its_default() {
    let model = model();
    let mut state = State::new(&model, None);

    state.set_value(0, 9.0);
    state.set_value(1, 1.0);

    let writes = pressed(&mut state, &model, (1369.0, 5.0));
    assert_eq!(writes, Vec::new());
    assert_eq!(state.overlay(), Overlay::Menu);

    let writes = pressed(&mut state, &model, (1256.0, 171.0));
    assert_eq!(
        writes.len(),
        2,
        "the two input controls are reset; the output is not"
    );
    assert_eq!(state.values()[0], Params::RATE.as_ref().default_value());
    assert_eq!(state.values()[1], Params::SHAPE.as_ref().default_value());
}

fn two_pages() -> Model {
    model_with(BlockSettings::default().with_start_padding(6))
}

#[rstest]
fn a_press_on_a_dot_shows_its_page() {
    let model = two_pages();
    let mut state = State::new(&model, None);
    let dot = look::dot_centers(2, 0).last().unwrap();

    let _ = pressed(&mut state, &model, dot);

    assert_eq!(state.page(), 1);
}

#[rstest]
fn a_long_swipe_follows_the_finger_then_slides_to_the_next_page() {
    let model = two_pages();
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, (700.0, 200.0));
    let _ = moved(&mut state, &model, (700.0 - 356.0, 200.0));
    assert!((state.position() - 0.25).abs() < 1e-3);

    state.pointer_up();
    assert_eq!(state.page(), 1);

    let positions: Vec<f32> = iter::repeat_with(|| state.advance(0.016).then(|| state.position()))
        .map_while(|position| position)
        .collect();

    assert!(positions.is_sorted());
    assert!((10..100).contains(&positions.len()), "{positions:?}");
    assert_eq!(positions.last(), Some(&1.0));
}

#[rstest]
fn a_press_on_the_top_bar_never_swipes() {
    let model = two_pages();
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, (1080.0, 30.0));
    let _ = moved(&mut state, &model, (1080.0 - 356.0, 30.0));
    state.pointer_up();

    assert!(!state.active_scene_only());
    assert_eq!((state.page(), state.position()), (0, 0.0));
}

#[rstest]
fn a_short_swipe_slides_back_to_its_page() {
    let model = two_pages();
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, (700.0, 200.0));
    let _ = moved(&mut state, &model, (640.0, 200.0));
    assert!(state.position() > 0.0);

    state.pointer_up();
    assert_eq!(state.page(), 0);

    while state.advance(0.016) {}
    assert!(state.position().abs() < f32::EPSILON);
}

#[rstest]
fn a_scrolling_screen_draws_between_two_pages() {
    let model = two_pages();
    let row_at = |position| {
        let mut state = State::new(&model, None);

        state.set_position(position);

        let screen = rendered(&model, &state, &Images::new(), 1.0);

        assert_eq!((screen.width(), screen.height()), (1424, 280));
        screen.pixels()[170 * 1424..171 * 1424].to_vec()
    };
    let (first, between, second) = (row_at(0.0), row_at(0.5), row_at(1.0));

    assert_ne!(first, second);
    assert_eq!(between[20..692], first[732..1404]);
    assert_eq!(between[732..1404], second[20..692]);
}

#[rstest]
fn a_renderer_that_remembers_pages_draws_what_a_fresh_one_does() {
    let model = two_pages();
    let images = Images::new();
    let mut renderer = Renderer::default();
    let mut state = State::new(&model, None);

    state.set_position(0.5);
    let _ = renderer.rendered(Scene::new(&model, &state, &images), 2.0);

    state.set_value(0, model.controls()[0].max());

    let remembered = renderer.rendered(Scene::new(&model, &state, &images), 2.0);
    let fresh = rendered(&model, &state, &images, 2.0);

    assert_eq!(remembered.data(), fresh.data());
}

fn translucent((width, height): (u32, u32), (red, green, blue): (u8, u8, u8)) -> Pixmap {
    let mut pixmap = Pixmap::new(width, height).unwrap();

    pixmap.fill(Color::from_rgba8(red, green, blue, 0x80));
    pixmap
}

#[derive(Controls)]
struct Knobs {
    first: f32,
    second: f32,
    third: f32,
}

#[rstest]
#[case(1.0)]
#[case(1.13)]
#[case(2.0)]
fn a_changed_widget_redraws_all_its_images_reach_as_a_fresh_render_does(#[case] scale: f32) {
    let widget = Widget::new("knob.png")
        .with_background("panel.png")
        .with_overlays(Overlays::default().with_inactive("overlay.png"));
    let model = model_of(Knobs::CONTROLS, BlockSettings::default().with_knob(widget));
    let mut frames = translucent((600, 200), (200, 40, 40));
    let images = Images::from([
        (
            "panel.png".to_owned(),
            translucent((230, 160), (40, 40, 200)),
        ),
        (
            "overlay.png".to_owned(),
            translucent((420, 190), (40, 200, 40)),
        ),
        ("knob.png".to_owned(), {
            frames.pixels_mut()[..200].fill(Color::WHITE.premultiply().to_color_u8());
            frames
        }),
    ]);
    let mut renderer = Renderer::default();
    let mut state = State::new(&model, None);
    let steps: [&dyn Fn(&mut State); 6] = [
        &|_| (),
        &|state| state.set_value(1, 1.0),
        &|state| state.set_state(0, ControlState::Inactive),
        &|state| state.set_state(0, ControlState::Normal),
        &|state| drop(pressed(state, &model, (100.0, 170.0))),
        &|state| {
            state.set_value(0, 0.0);
            state.set_value(2, 1.0);
        },
    ];

    for (index, step) in steps.into_iter().enumerate() {
        step(&mut state);

        let remembered = renderer.rendered(Scene::new(&model, &state, &images), scale);
        let fresh = rendered(&model, &state, &images, scale);

        assert!(remembered.data() == fresh.data(), "step {index}");
    }
}

#[rstest]
fn a_touch_lands_on_a_widget_where_it_is_drawn() {
    let model = model();
    let state = State::new(&model, None);
    let slot = &state.slots()[0];
    let (x, y) = origin(slot);
    let width = crabgram_styling::host::span_width(slot.slots()) as f32;
    let touched = |x| state.target_at(ScreenPoint::new(x, y + 1.0));

    assert_eq!(touched(x + 0.5), Some(Target::Widget(slot.position())));
    assert_ne!(
        touched(x + width + 0.5),
        Some(Target::Widget(slot.position()))
    );
}

#[rstest]
fn a_renderer_draws_a_screen_one_pixel_wider_as_a_fresh_one_does() {
    let (narrow, wide) = (1425.0 / 1424.0, 1426.0 / 1424.0);
    let images = Images::new();
    let mut renderer = Renderer::default();

    for (model, position) in [(model(), 0.0), (two_pages(), 0.5)] {
        let mut state = State::new(&model, None);

        state.set_position(position);
        let _ = renderer.rendered(Scene::new(&model, &state, &images), narrow);

        let remembered = renderer.rendered(Scene::new(&model, &state, &images), wide);
        let fresh = rendered(&model, &state, &images, wide);

        assert_eq!(remembered.data(), fresh.data());
    }
}

#[rstest]
fn a_moving_output_draws_over_the_remembered_inputs_as_a_fresh_render_does() {
    let model = model();
    let images = Images::new();
    let mut renderer = Renderer::default();
    let mut state = State::new(&model, None);

    let _ = renderer.rendered(Scene::new(&model, &state, &images), 1.0);

    state.set_value(2, 0.75);

    let remembered = renderer.rendered(Scene::new(&model, &state, &images), 1.0);
    let fresh = rendered(&model, &state, &images, 1.0);

    assert_eq!(remembered.data(), fresh.data());
}

#[rstest]
fn a_press_on_a_list_caption_selects_nothing() {
    let model = model();
    let mut state = State::new(&model, None);

    assert_eq!(pressed(&mut state, &model, (350.0, 108.0)), []);
    assert_eq!(state.values()[1], 0.0);
}

#[rstest]
fn a_press_on_the_row_below_selects_it() {
    let model = model();
    let mut state = State::new(&model, None);
    let writes = pressed(&mut state, &model, (350.0, 210.0));

    assert_eq!(state.values()[1], 1.0);
    assert_eq!(writes, [(model.layout().control(1), 1.0)]);
}

fn last_on_a_second_page(last: Parameter) -> BlockSettings {
    BlockSettings::default().with_parameter(last.with_pin(6))
}

#[rstest]
fn a_swipe_puts_back_the_exact_value_a_drag_started_from() {
    let model = model_with(last_on_a_second_page(Parameter::of(Params::LEVEL)));
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, (100.0, 170.0));
    let _ = moved(&mut state, &model, (100.0, 120.0));
    assert_ne!(state.values()[0], 3.0);

    let writes = moved(&mut state, &model, (400.0, 120.0));

    assert_eq!(state.values()[0], 3.0);
    assert_eq!(writes, [(model.layout().control(0), 3.0)]);
}

#[derive(Controls)]
struct Picks {
    frozen: bool,
    shape: Wave,
    depth: f32,
}

#[rstest]
#[case::toggle(0, (100.0, 170.0))]
#[case::list(1, (350.0, 210.0))]
fn a_swipe_puts_back_what_the_press_picked(#[case] control: usize, #[case] pos: (f32, f32)) {
    let model = model_of(
        Picks::CONTROLS,
        last_on_a_second_page(Parameter::of(Picks::DEPTH)),
    );
    let mut state = State::new(&model, None);
    let port = model.layout().control(control as u32);

    assert_eq!(pressed(&mut state, &model, pos), [(port, 1.0)]);
    assert_eq!(moved(&mut state, &model, (pos.0 + 5.0, pos.1 + 40.0)), []);
    assert_eq!(state.values()[control], 1.0);

    assert_eq!(
        moved(&mut state, &model, (pos.0 + 300.0, pos.1)),
        [(port, 0.0)]
    );
    assert_eq!(state.values()[control], 0.0);
    assert_eq!(moved(&mut state, &model, (pos.0 + 310.0, pos.1)), []);
}

#[rstest]
#[case::toggle(0, (100.0, 170.0))]
#[case::list(1, (350.0, 210.0))]
fn a_sideways_move_on_the_only_page_keeps_what_the_press_picked(
    #[case] control: usize,
    #[case] pos: (f32, f32),
) {
    let model = model_of(Picks::CONTROLS, BlockSettings::default());
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, pos);

    assert_eq!(moved(&mut state, &model, (pos.0 + 300.0, pos.1)), []);
    assert_eq!(state.values()[control], 1.0);
}

#[rstest]
fn text_wider_than_its_box_ends_in_an_ellipsis_within_the_box() {
    let fitted = text::fitted(
        Face::Mono,
        15.0,
        "A device name far too long for its box",
        144.0,
    );

    assert!(fitted.ends_with("..."));
    assert!((126.0..=144.0).contains(&text::measure(Face::Mono, 15.0, &fitted)));
    assert_eq!(
        text::fitted(Face::Mono, 15.0, "Built-in", 144.0),
        "Built-in"
    );
}

#[rstest]
fn the_scene_button_switches_between_the_active_scene_and_all() {
    let model = model();
    let mut state = State::new(&model, None);

    assert!(state.active_scene_only());
    let _ = pressed(&mut state, &model, (1080.0, 30.0));
    assert!(!state.active_scene_only());
}

#[rstest]
fn the_scene_button_answers_on_its_whole_face() {
    let model = model();

    for pos in [(857.0, 10.0), (1186.0, 50.0)] {
        let mut state = State::new(&model, None);
        let _ = pressed(&mut state, &model, pos);
        assert!(!state.active_scene_only(), "{pos:?}");
    }
}

#[rstest]
fn the_bypass_switch_flips_the_enabled_port_as_last_read() {
    let model = model();
    let mut state = State::new(&model, None);
    let enabled = model.layout().enabled();
    let (x, y) = crabgram_styling::host::position::BYPASS;
    let bypass = (x as f32 + 10.0, y as f32 + 10.0);
    let read = |value| {
        move |PortIndex(index)| {
            (
                if index == enabled { value } else { 0.0 },
                ControlState::Normal,
            )
        }
    };

    let _ = state.sync(&model, read(1.0));
    assert_eq!(pressed(&mut state, &model, bypass), [(enabled, 0.0)]);
    assert_eq!(pressed(&mut state, &model, bypass), [(enabled, 0.0)]);

    assert!(state.sync(&model, read(0.0)));
    assert_eq!(pressed(&mut state, &model, bypass), [(enabled, 1.0)]);
}

#[rstest]
fn only_what_the_page_shows_changes_the_screen() {
    let model = two_pages();
    let mut state = State::new(&model, None);
    let mut sync = |changed: u32, value, control_state| {
        state.sync(&model, |PortIndex(index)| {
            if index == model.layout().control(changed) {
                (value, control_state)
            } else {
                (1.0, ControlState::Normal)
            }
        })
    };

    let _ = sync(0, 1.0, ControlState::Normal);
    assert!(!sync(0, 1.0, ControlState::Normal));
    assert!(sync(0, 2.0, ControlState::Normal));
    assert!(sync(0, 2.0, ControlState::Inactive));
    assert!(sync(0, 1.0, ControlState::Normal));
    assert!(
        !sync(2, 0.5, ControlState::Normal),
        "the meter is on page 2"
    );
}

#[rstest]
fn the_wheel_fine_tunes_a_knob_by_a_hundredth_of_its_range() {
    let model = model();
    let mut state = State::new(&model, None);
    let rate = Params::RATE.as_ref();
    let start = rate.normalized(state.values()[0]);

    let writes = wheeled(&mut state, &model, (100.0, 170.0), 3);

    assert!((rate.normalized(state.values()[0]) - start - 0.03).abs() < 1e-5);
    assert_eq!(writes, [(model.layout().control(0), state.values()[0])]);

    let _ = wheeled(&mut state, &model, (100.0, 170.0), -3);
    assert!((rate.normalized(state.values()[0]) - start).abs() < 1e-5);
}

#[rstest]
fn the_wheel_steps_a_list_by_one_label() {
    let model = model();
    let mut state = State::new(&model, None);

    assert_eq!(
        wheeled(&mut state, &model, (350.0, 170.0), -1),
        [(model.layout().control(1), 1.0)]
    );
    let _ = wheeled(&mut state, &model, (350.0, 170.0), -1);
    assert_eq!(state.values()[1], 1.0);
    let _ = wheeled(&mut state, &model, (350.0, 170.0), 1);
    assert_eq!(state.values()[1], 0.0);
}

#[rstest]
fn the_wheel_off_an_input_widget_changes_nothing() {
    let model = model();
    let mut state = State::new(&model, None);
    let values = state.values().to_vec();
    let (output_x, output_y) = origin(&state.slots()[2]);

    state.set_state(0, ControlState::Blocked);

    assert_eq!(state.slots()[2].position(), 2);
    assert_eq!(
        wheeled(&mut state, &model, (output_x + 10.0, output_y + 10.0), 1),
        []
    );
    assert_eq!(wheeled(&mut state, &model, (100.0, 170.0), 1), []);
    assert_eq!(wheeled(&mut state, &model, (100.0, 30.0), 1), []);
    assert_eq!(wheeled(&mut state, &model, (1_000.0, 170.0), 1), []);
    assert_eq!(state.values(), values);
}

#[rstest]
fn escape_closes_the_menu_or_the_about_page() {
    let model = model();
    let mut state = State::new(&model, None);

    state.set_overlay(Overlay::Menu);
    assert!(state.escape());
    assert_eq!(state.overlay(), Overlay::None);

    state.set_page(1);
    state.set_overlay(Overlay::About);
    assert!(state.escape());
    assert_eq!(state.overlay(), Overlay::None);
    assert_eq!(state.page(), 0);
    assert!(!state.escape());
}

#[derive(Controls)]
struct Mixed {
    rate: f32,
    frozen: bool,
    shape: Wave,
    #[control(default = 2, min = 0, max = 4)]
    steps: i32,
    #[control(output)]
    level: f32,
}

fn mixed() -> Model {
    model_of(Mixed::CONTROLS, BlockSettings::default())
}

fn on_widget(state: &State, position: usize) -> (f32, f32) {
    let (x, y) = origin(&state.slots()[position]);

    (x + 90.0, y + 112.0)
}

#[rstest]
fn a_blocked_control_or_an_output_ignores_the_finger(#[values(0, 1, 2, 3, 4)] position: usize) {
    let model = mixed();
    let mut state = State::new(&model, None);
    let (x, y) = on_widget(&state, position);
    let touch = |state: &mut State| {
        let writes = [
            pressed(state, &model, (x, y)),
            moved(state, &model, (x, y - 60.0)),
        ];

        state.pointer_up();
        writes.concat()
    };
    let is_input = position < 4;

    assert_eq!(!touch(&mut state).is_empty(), is_input);

    state.set_state(position, ControlState::Blocked);
    assert_eq!(touch(&mut state), []);
}

#[rstest]
fn the_wheel_turns_an_integer_by_one() {
    let model = mixed();
    let mut state = State::new(&model, None);
    let steps = on_widget(&state, 3);
    let port = model.layout().control(3);

    assert_eq!(wheeled(&mut state, &model, steps, 1), [(port, 3.0)]);
    assert_eq!(wheeled(&mut state, &model, steps, -2), [(port, 1.0)]);
}

#[rstest]
#[case::forward(0, -120.0, 1)]
#[case::back(1, 120.0, 0)]
#[case::past_the_last(1, -120.0, 1)]
#[case::before_the_first(0, 120.0, 0)]
#[case::too_short_forward(0, -119.0, 0)]
#[case::too_short_back(1, 119.0, 1)]
fn a_swipe_turns_one_page_within_the_pages(
    #[case] from: u32,
    #[case] travel: f32,
    #[case] to: u32,
) {
    let model = two_pages();
    let mut state = State::new(&model, None);

    state.set_page(from);
    state.set_position(from as f32);
    let _ = pressed(&mut state, &model, (700.0, 200.0));
    let _ = moved(&mut state, &model, (700.0 + travel, 200.0));
    state.pointer_up();

    assert_eq!(state.page(), to);
}

#[rstest]
fn outputs_show_while_their_page_is_in_sight_and_uncovered() {
    let model = model_with(last_on_a_second_page(Parameter::of(Params::LEVEL)));
    let mut state = State::new(&model, None);

    for (position, overlay, shown) in [
        (0.0, Overlay::None, false),
        (0.5, Overlay::None, true),
        (1.0, Overlay::None, true),
        (1.0, Overlay::Menu, true),
        (1.0, Overlay::About, false),
    ] {
        state.set_position(position);
        state.set_overlay(overlay);

        assert_eq!(state.shows_outputs(), shown, "{overlay:?} at {position}");
    }
}

fn set_enabled(state: &mut State, model: &Model, enabled: f32) {
    let values = state.values().to_vec();
    let layout = model.layout();

    state.sync(model, |PortIndex(port)| {
        let value = layout
            .position(port)
            .map_or(enabled, |position| values[position as usize]);

        (value, ControlState::Normal)
    });
}

#[rstest]
#[case::bypass(|state: &mut State, model: &Model| set_enabled(state, model, 0.0))]
#[case::bypass_focus(|state: &mut State, model: &Model| {
    let _ = pressed(state, model, (700.0, 30.0));
})]
#[case::widget_focus(|state: &mut State, model: &Model| {
    let _ = pressed(state, model, (100.0, 170.0));
})]
#[case::scenes(|state: &mut State, model: &Model| {
    let _ = pressed(state, model, (1080.0, 30.0));
})]
#[case::input(|state: &mut State, _: &Model| state.set_value(0, 9.0))]
#[case::toggle(|state: &mut State, _: &Model| state.set_value(1, 1.0))]
#[case::list(|state: &mut State, _: &Model| state.set_value(2, 1.0))]
#[case::output(|state: &mut State, _: &Model| state.set_value(4, 0.7))]
#[case::menu(|state: &mut State, _: &Model| state.set_overlay(Overlay::Menu))]
#[case::about(|state: &mut State, _: &Model| state.set_overlay(Overlay::About))]
fn what_the_state_tells_shows_on_the_screen(#[case] change: fn(&mut State, &Model)) {
    let model = mixed();
    let images = Images::new();
    let mut state = State::new(&model, None);

    set_enabled(&mut state, &model, 1.0);

    let before = rendered(&model, &state, &images, 1.0);

    change(&mut state, &model);
    assert!(rendered(&model, &state, &images, 1.0).data() != before.data());
}

#[rstest]
fn a_long_menu_label_rests_then_flows() {
    let model = model();
    let images = Images::new();
    let mut state = State::new(&model, None);

    state.set_overlay(Overlay::Menu);

    let [opened, resting, flowing] = [0.0, 0.9, 0.6].map(|seconds| {
        state.advance(seconds);
        rendered(&model, &state, &images, 1.0)
    });

    assert!(resting.data() == opened.data());
    assert!(flowing.data() != opened.data());
}

#[rstest]
fn an_output_on_the_page_scrolling_in_shows_its_value() {
    let model = model_with(last_on_a_second_page(Parameter::of(Params::LEVEL)));
    let images = Images::new();
    let mut state = State::new(&model, None);

    state.set_position(0.5);

    let before = rendered(&model, &state, &images, 1.0);

    state.set_value(2, 0.7);
    assert!(rendered(&model, &state, &images, 1.0).data() != before.data());
}

#[rstest]
fn a_control_blocked_mid_drag_stops_the_drag_for_good() {
    let model = model();
    let mut state = State::new(&model, None);

    let _ = pressed(&mut state, &model, (100.0, 170.0));
    assert_ne!(moved(&mut state, &model, (100.0, 150.0)), Vec::new());

    let dragged = state.values()[0];

    state.set_state(0, ControlState::Blocked);
    assert_eq!(moved(&mut state, &model, (100.0, 120.0)), Vec::new());
    assert_eq!(state.values()[0], dragged);

    state.set_state(0, ControlState::Normal);
    assert_eq!(moved(&mut state, &model, (100.0, 100.0)), Vec::new());
    assert_eq!(moved(&mut state, &model, (400.0, 100.0)), Vec::new());
    assert_eq!(state.values()[0], dragged);
}

#[rstest]
fn a_dimmed_widget_shows_faintly_where_the_normal_one_does() {
    let model = model();
    let state = State::new(&model, None);
    let images = Images::new();
    let around_the_label = |screen: &Pixmap| -> Vec<f32> {
        let (x, y) = origin(&state.slots()[0]);
        let (x, y) = (x as u32, y as u32);

        (y..y + 50)
            .chain(y + 95..y + 153)
            .flat_map(|row| (x - 8..x + 188).map(move |column| (column, row)))
            .map(|(column, row)| f32::from(screen.pixel(column, row).unwrap().red()))
            .collect()
    };
    let normal = around_the_label(&rendered(&model, &state, &images, 1.0));
    let background = f32::from(look::panel().to_color_u8().red());

    let mut dimmed_state = state.clone();

    dimmed_state.set_state(0, ControlState::Inactive);

    let dimmed = around_the_label(&rendered(&model, &dimmed_state, &images, 1.0));

    assert!(normal.iter().any(|&it| it > 180.0));
    assert!(normal.iter().zip(&dimmed).all(|(normal, dimmed)| {
        ((normal - background).mul_add(25.0 / 255.0, background) - dimmed).abs() <= 2.0
    }));
}

#[rstest]
fn a_screen_at_twice_the_scale_shows_the_same_picture_twice_as_large() {
    let model = model();
    let state = State::new(&model, None);
    let images = Images::new();
    let single = rendered(&model, &state, &images, 1.0);
    let double = rendered(&model, &state, &images, 2.0);
    let (width, height) = (single.width(), single.height());

    assert_eq!((double.width(), double.height()), (2 * width, 2 * height));

    let difference: f32 = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let red = |screen: &Pixmap, x, y| f32::from(screen.pixel(x, y).unwrap().red());
            let block: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .map(|(dx, dy)| red(&double, 2 * x + dx, 2 * y + dy))
                .sum();

            (block / 4.0 - red(&single, x, y)).abs()
        })
        .sum::<f32>()
        / (width * height) as f32;

    assert!(difference < 1.0, "mean difference {difference}");
}

#[rstest]
fn widgets_dimmed_one_after_another_draw_as_a_fresh_render_does() {
    let model = model();
    let images = Images::new();
    let mut renderer = Renderer::default();
    let mut state = State::new(&model, None);

    for (scale, dimmed) in [(1.0, 0), (1.13, 1), (1.13, 2), (2.0, 0)] {
        (0..state.states().len()).for_each(|control| {
            state.set_state(control, ControlState::Normal);
        });
        state.set_state(dimmed, ControlState::Blocked);

        let remembered = renderer.rendered(Scene::new(&model, &state, &images), scale);

        assert_eq!(
            remembered.data(),
            rendered(&model, &state, &images, scale).data(),
            "control {dimmed} at {scale}"
        );
    }
}

#[rstest]
fn the_back_button_closes_the_about_page() {
    let model = model();
    let mut state = State::new(&model, None);

    state.set_overlay(Overlay::About);
    let _ = pressed(&mut state, &model, (700.0, 200.0));
    assert_eq!(state.overlay(), Overlay::About);

    let _ = pressed(&mut state, &model, (40.0, 30.0));
    assert_eq!(state.overlay(), Overlay::None);
}

#[rstest]
fn the_background_of_a_stock_widget_is_clipped_to_its_rounded_card() {
    let panel = Color::from_rgba8(10, 200, 90, 0xff);
    let knob = Widget::new("knob.png").with_background("panel.png");
    let fader = Parameter::of(Knobs::SECOND).with_style(HostStyle::Fader);
    let model = model_of(
        Knobs::CONTROLS,
        BlockSettings::default()
            .with_knob(knob)
            .with_parameter(fader),
    );
    let mut image = Pixmap::new(host::WIDGET.0, host::WIDGET.1).unwrap();

    image.fill(panel);

    let images = Images::from([("panel.png".to_owned(), image)]);
    let state = State::new(&model, None);
    let screen = rendered(&model, &state, &images, 1.0);
    let (x, y) = origin(&state.slots()[1]);
    let shows = |across: u32, down: u32| {
        screen.pixel(x as u32 + across, y as u32 + down) == Some(panel.premultiply().to_color_u8())
    };

    assert!(
        [(90, 0), (90, 144), (0, 72), (179, 72)]
            .iter()
            .all(|&(across, down)| shows(across, down))
    );
    assert!(
        ![(1, 1), (178, 1), (1, 143), (178, 143)]
            .iter()
            .any(|&(across, down)| shows(across, down))
    );
}

#[rstest]
fn the_images_a_bundle_holds_are_loaded_and_the_others_left_out() {
    let bundle = env::temp_dir().join(format!("crabgram-images-{}", process::id()));
    let knob = Widget::new("knob.png").with_background("missing.png");
    let model = model_with(BlockSettings::default().with_knob(knob));
    let image = translucent((4, 2), (200, 40, 40));

    fs::create_dir_all(&bundle).unwrap();
    image.save_png(bundle.join("knob.png")).unwrap();

    let images = load_images(&bundle, &model);

    fs::remove_dir_all(&bundle).unwrap();
    assert_eq!(images, Images::from([("knob.png".to_owned(), image)]));
}

#[rstest]
fn the_stock_dots_show_where_a_touch_finds_them_the_current_one_larger() {
    const MIDDLE_ROW: u32 = 269;

    let level = Parameter::of(Params::LEVEL).with_pin(13);
    let model = model_with(BlockSettings::default().with_parameter(level));
    let mut state = State::new(&model, None);

    state.set_position(1.0);

    let screen = rendered(&model, &state, &Images::new(), 1.0);
    let empty = Some(look::panel().premultiply().to_color_u8());
    let drawn: Vec<u32> = (650..774)
        .filter(|&x| screen.pixel(x, MIDDLE_ROW) != empty)
        .collect();
    let dots: Vec<(f32, u32)> = drawn
        .chunk_by(|left, right| left + 1 == *right)
        .map(|dot| {
            let (left, right) = (dot[0], dot[dot.len() - 1] + 1);

            ((left + right) as f32 / 2.0, right - left)
        })
        .collect();
    let touched = look::dot_centers(3, 1).map(|(x, _)| x);

    assert_eq!(dots.len(), 3, "{dots:?}");
    assert!(
        dots.iter()
            .zip(touched)
            .all(|((x, _), touched)| (x - touched).abs() < 1.0)
    );
    assert!((dots[1].0 - (host::SCREEN.0 / 2) as f32).abs() < 4.0);
    assert!(dots[1].1 > dots[0].1 && dots[0].1 == dots[2].1);
}
