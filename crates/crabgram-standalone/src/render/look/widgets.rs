use crabgram_styling::host;

use crate::render::{
    canvas::Canvas,
    chrome::{self, Art},
    look::{
        FONT, accent, caption, centered, fill_rect, fill_rounded, gray, muted, panel, text_color,
    },
    text::{self, Face, Placement},
};

fn card(canvas: &mut Canvas<'_>, (x, y): (f32, f32), width: u32) {
    chrome::draw(canvas, Art::Card { width }, (x - 1.0, y));
}

fn unit_gap(unit: &str) -> f32 {
    if unit.is_empty() {
        0.0
    } else {
        text::measure(Face::Mono, FONT, " ") + 1.0
    }
}

fn value_with_unit(
    canvas: &mut Canvas<'_>,
    (value, unit): (&str, &str),
    (unit_size, gap): (f32, f32),
    middle: f32,
    baseline: f32,
) {
    let (value_width, unit_width) = (
        text::measure(Face::Mono, FONT, value),
        text::measure(Face::Mono, unit_size, unit),
    );
    let left = middle - (value_width + gap + unit_width) / 2.0;

    text::draw(
        canvas,
        Face::Mono,
        value,
        FONT,
        text_color(),
        Placement::left(left, value_width, baseline),
    );
    text::draw(
        canvas,
        Face::Mono,
        unit,
        unit_size,
        muted(),
        Placement::left(left + value_width + gap, unit_width, baseline),
    );
}

pub fn knob(
    canvas: &mut Canvas<'_>,
    place: (f32, f32),
    value: f32,
    name: &str,
    text: (&str, &str),
    with_card: bool,
) {
    let (width, _) = host::WIDGET;
    let (left, top) = place;
    let center = (left + width as f32 / 2.0, top + 90.0);
    let ring = (left + 46.0, top + 51.0);

    if with_card {
        card(canvas, place, width);
    }
    caption(canvas, name, (left, width as f32), top + 33.0);
    chrome::draw(canvas, Art::KnobTrack, ring);

    chrome::knob_arc(canvas, value.clamp(0.0, 1.0), ring);

    match text {
        (number, "") => centered(
            canvas,
            number,
            FONT,
            text_color(),
            (left, width as f32),
            top + KNOB_SINGLE_BASELINE,
        ),
        (number, "%") => value_with_unit(
            canvas,
            (number, "%"),
            (SMALL_FONT, 0.0),
            center.0,
            top + KNOB_SINGLE_BASELINE,
        ),
        (number, unit) => {
            centered(
                canvas,
                number,
                FONT,
                text_color(),
                (left, width as f32),
                top + 89.0,
            );
            centered(
                canvas,
                unit,
                FONT,
                muted(),
                (left, width as f32),
                top + 116.0,
            );
        }
    }
}

const KNOB_SINGLE_BASELINE: f32 = 103.0;

const SMALL_FONT: f32 = 15.0;

pub fn switch(canvas: &mut Canvas<'_>, (left, top): (f32, f32), on: bool) {
    let knob_x = if on { left + 45.0 } else { left - 1.0 };

    chrome::draw(canvas, Art::SwitchTrack { on }, (left, top));
    chrome::draw(canvas, Art::SwitchKnob, (knob_x, top - 5.0));
}

pub fn state_label(canvas: &mut Canvas<'_>, label: &str, (x, y): (f32, f32), width: u32) {
    caption(canvas, label, (x, width as f32), y + 80.0);
}

fn switch_label(canvas: &mut Canvas<'_>, text: &str, lit: bool, at: Placement) {
    text::draw(
        canvas,
        Face::Mono,
        text,
        STATE_FONT,
        if lit { accent() } else { gray(0x6b) },
        at,
    );
}

pub fn toggle(canvas: &mut Canvas<'_>, place: (f32, f32), on: bool, name: &str, with_card: bool) {
    let (width, _) = host::WIDGET;
    let (left, top) = place;

    if with_card {
        card(canvas, place, width);
    }
    switch_label(
        canvas,
        "OFF",
        !on,
        Placement::right(left + 1.0, SWITCH_LABEL_WIDTH, top + 95.0),
    );
    switch_label(
        canvas,
        "ON",
        on,
        Placement::left(left + 146.0, SWITCH_LABEL_WIDTH, top + 95.0),
    );

    if !name.is_empty() {
        caption(canvas, name, (left, width as f32), top + 33.0);
    }

    switch(canvas, (left + 52.0, top + 72.0), on);
}

const STATE_FONT: f32 = 14.5;
const SWITCH_LABEL_WIDTH: f32 = 40.0;

pub fn fader(
    canvas: &mut Canvas<'_>,
    place: (f32, f32),
    value: f32,
    name: &str,
    text: (&str, &str),
    with_card: bool,
) {
    let (width, _) = host::WIDGET;
    let (left, top) = place;
    if with_card {
        card(canvas, place, width);
    }

    chrome::fader(canvas, value, (left + 3.0, top + 2.0));

    let middle = left + 103.5;

    caption(canvas, name, (middle - 59.0, 120.0), top + 32.0);
    value_with_unit(canvas, text, (FONT, unit_gap(text.1)), middle, top + 97.0);
}

pub fn list(
    canvas: &mut Canvas<'_>,
    place: (f32, f32),
    width: u32,
    labels: &[&str],
    selected: usize,
    title: &str,
    with_card: bool,
) {
    let (left, top) = place;
    let pitch = ROW_HEIGHT;

    if with_card {
        card(canvas, place, width);
    }
    caption(canvas, title, (left, width as f32), top + 34.0);

    labels
        .iter()
        .enumerate()
        .map(|(index, label)| (index, label, index as f32 - selected as f32))
        .filter(|&(.., offset)| row_fits(offset))
        .for_each(|(index, label, offset)| {
            let row_top = top + ROW_TOP + pitch * offset;

            fill_rect(
                canvas,
                left + 15.0,
                row_top,
                width as f32 - 30.0,
                pitch,
                panel(),
            );

            if index == selected {
                fill_rounded(
                    canvas,
                    left + 15.0,
                    row_top,
                    width as f32 - 30.0,
                    pitch,
                    pitch / 2.0,
                    accent(),
                );
            }

            centered(
                canvas,
                label,
                FONT,
                if index == selected {
                    gray(0x37)
                } else {
                    muted()
                },
                (left, width as f32),
                row_top + 25.0,
            );
        });
}

pub const ROW_HEIGHT: f32 = 34.0;

pub const ROW_TOP: f32 = 73.0;

const ROWS_TOP: f32 = 37.0;

const ROWS_BOTTOM: f32 = host::WIDGET.1 as f32 - 4.0;

#[must_use]
pub fn row_fits(offset: f32) -> bool {
    let row_top = ROW_TOP + ROW_HEIGHT * offset;

    row_top >= ROWS_TOP && row_top + ROW_HEIGHT <= ROWS_BOTTOM
}
