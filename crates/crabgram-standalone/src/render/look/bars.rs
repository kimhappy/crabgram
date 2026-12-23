//! The top bars of the settings and about pages.

use crabgram_styling::{Button, host};
use tiny_skia::Color;

use crate::render::{
    canvas::Canvas,
    chrome::{self, Art, Icon},
    look::{
        Area, button, centered, fill_rect, fill_rounded, gray, point, text_color, widgets::switch,
    },
    text::{self, Face, Placement},
};

const BAR: u8 = 0x23;
const SCENE_TEXT: (u8, u8, u8) = (0x35, 0xb3, 0xf9);
const SCENE_FILL: (u8, u8, u8) = (0x09, 0x34, 0x4c);

pub fn top_bar(canvas: &mut Canvas<'_>, name: &str, bypassed: bool, active_scene_only: bool) {
    let (width, height) = host::TOP_BAR;

    bar_background(canvas, width, height);

    button(
        canvas,
        point(host::position::CLOSE),
        Button::Close,
        Icon::Close,
    );

    let (name_x, name_y) = point(host::position::BLOCK_NAME);

    text::draw(
        canvas,
        Face::MonoMedium,
        name,
        35.0,
        text_color(),
        Placement::left(name_x, host::BLOCK_NAME.0 as f32, name_y + 41.0),
    );

    let (bypass_x, bypass_y) = point(host::position::BYPASS);

    chrome::draw(canvas, Art::BypassPlate, (bypass_x, bypass_y));
    switch(canvas, (bypass_x + 10.0, bypass_y + 8.0), !bypassed);

    scene_control(canvas, active_scene_only);

    let buttons = [
        (Button::Remove, Icon::Remove),
        (Button::Swap, Icon::Swap),
        (Button::More, Icon::More),
    ];

    for (&place, (kind, icon)) in host::position::BUTTONS.iter().zip(buttons) {
        button(canvas, point(place), kind, icon);
    }
}

fn bar_background(canvas: &mut Canvas<'_>, width: u32, height: u32) {
    fill_rect(canvas, 0.0, 0.0, width as f32, height as f32, gray(BAR));
    chrome::draw(canvas, Art::BarShadow, (0.0, height as f32));
}

/// Width of the scene number at the left of the scene button.
const SCENE_NUMBER: f32 = 120.0;

/// The fill of the scene button right of its number.
const SCENES: Area = {
    let (x, y) = point(host::position::SCENE_CONTROL);
    let (width, height) = host::SCENE_CONTROL;

    Area::new(
        x + SCENE_NUMBER,
        y,
        width as f32 - SCENE_NUMBER,
        height as f32,
    )
};

fn scene_control(canvas: &mut Canvas<'_>, active_scene_only: bool) {
    let color = |(r, g, b): (u8, u8, u8)| Color::from_rgba8(r, g, b, 0xff);

    let (x, y) = point(host::position::SCENE_CONTROL);

    chrome::draw(canvas, Art::SceneBox, (x, y));
    text::draw(
        canvas,
        Face::MonoMedium,
        "01A",
        35.0,
        color(SCENE_TEXT),
        Placement::mid(x, 100.0, 45.0),
    );

    fill_rounded(
        canvas,
        SCENES.x,
        SCENES.y,
        SCENES.width,
        SCENES.height,
        5.0,
        color(SCENE_FILL),
    );
    centered(
        canvas,
        if active_scene_only {
            "Control Active"
        } else {
            "Control All"
        },
        22.0,
        color(SCENE_TEXT),
        (SCENES.x, SCENES.width),
        38.0,
    );
}

/// The top bar of the about page: a back button, the name centred, nothing else.
pub fn back_bar(canvas: &mut Canvas<'_>, name: &str) {
    let (width, height) = host::TOP_BAR;

    bar_background(canvas, width, height);
    button(
        canvas,
        point(host::position::CLOSE),
        Button::Back,
        Icon::Back,
    );
    text::draw(
        canvas,
        Face::Mono,
        name,
        35.0,
        text_color(),
        Placement::mid(0.0, width as f32, 46.0),
    );
}
