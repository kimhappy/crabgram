//! The look of the preview without styling images, in screen coordinates at the scale of the
//! [`Canvas`]: colors, shapes, focus rings and edge meters, and the stock widgets, top bars, dots
//! and "⋮" menu drawn with them.

mod bars;
mod dots;
mod menu;
mod widgets;

use core::marker::PhantomData;

use crabgram_styling::{Button, host};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Path, Rect, Stroke};

pub use self::{
    bars::{back_bar, top_bar},
    dots::{DOT_REACH, DOTS_SHIFT, dot_centers, dots},
    menu::{MenuAction, MenuItem, menu, menu_items},
    widgets::{ROW_HEIGHT, ROW_TOP, fader, knob, list, row_fits, state_label, toggle},
};
use crate::render::{
    canvas::Canvas,
    chrome::{self, Art, Icon, solid},
    text::{self, Face, Placement},
};

/// A position on the screen, below the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenPoint {
    pub x: f32,
    pub y: f32,
}

impl ScreenPoint {
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A point of a coordinate space with [`Area`]s.
pub trait Point: Copy {
    fn xy(self) -> (f32, f32);
}

impl Point for ScreenPoint {
    fn xy(self) -> (f32, f32) {
        (self.x, self.y)
    }
}

/// A rectangle of the space of `P`, for what a touch can land on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area<P = ScreenPoint> {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    space: PhantomData<P>,
}

impl<P> Area<P> {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            space: PhantomData,
        }
    }

    /// The area of `size` at `place`.
    #[must_use]
    pub const fn at((x, y): (i32, i32), (width, height): (u32, u32)) -> Self {
        Self::new(x as f32, y as f32, width as f32, height as f32)
    }

    #[must_use]
    pub const fn x(self) -> f32 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> f32 {
        self.y
    }

    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }
}

impl<P: Point> Area<P> {
    #[must_use]
    pub fn contains(self, point: P) -> bool {
        let (x, y) = point.xy();

        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// A host position as screen coordinates.
#[must_use]
pub const fn point((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32, y as f32)
}

pub(super) fn gray(level: u8) -> Color {
    Color::from_rgba8(level, level, level, 0xff)
}

#[must_use]
pub fn accent() -> Color {
    gray(0xc2)
}

/// The color of panels, buttons and the screen's background.
#[must_use]
pub fn panel() -> Color {
    gray(0x1a)
}

#[must_use]
pub fn text_color() -> Color {
    gray(0xc0)
}

#[must_use]
pub fn muted() -> Color {
    gray(0x5e)
}

const TRASH: (u8, u8, u8) = (0xfa, 0x91, 0x87);
const ICON: (u8, u8, u8) = (0xc2, 0xc2, 0xc2);
const SWITCH_FOCUS: (u8, u8, u8) = (0x35, 0xb4, 0xfb);
const WIDGET_FOCUS: (u8, u8, u8) = (0x46, 0xa6, 0xe8);

/// Fills the rectangle at `(x, y)` of `width` by `height`; nothing for an empty one.
pub fn fill_rect(canvas: &mut Canvas<'_>, x: f32, y: f32, width: f32, height: f32, color: Color) {
    if let Some(area) = Rect::from_xywh(x, y, width, height) {
        let transform = canvas.transform();

        canvas
            .pixmap()
            .fill_rect(area, &solid(color), transform, None);
    }
}

/// Fills every pixel of `canvas` with the background color.
pub fn clear(canvas: &mut Canvas<'_>) {
    canvas.pixmap().fill(panel());
}

fn fill_path(canvas: &mut Canvas<'_>, path: &Path, color: Color) {
    let transform = canvas.transform();

    canvas
        .pixmap()
        .fill_path(path, &solid(color), FillRule::Winding, transform, None);
}

pub fn fill_rounded(
    canvas: &mut Canvas<'_>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Color,
) {
    if let Some(path) = chrome::rounded(x, y, width, height, radius) {
        fill_path(canvas, &path, color);
    }
}

fn stroke_path(canvas: &mut Canvas<'_>, path: &Path, color: Color, width: f32) {
    let transform = canvas.transform();

    canvas.pixmap().stroke_path(
        path,
        &solid(color),
        &Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        },
        transform,
        None,
    );
}

const FONT: f32 = 19.0;

fn centered(
    canvas: &mut Canvas<'_>,
    text: &str,
    size: f32,
    color: Color,
    (left, width): (f32, f32),
    baseline: f32,
) {
    text::draw(
        canvas,
        Face::Mono,
        text,
        size,
        color,
        Placement::mid(left, width, baseline),
    );
}

fn caption(canvas: &mut Canvas<'_>, text: &str, (left, width): (f32, f32), baseline: f32) {
    centered(canvas, text, FONT, text_color(), (left, width), baseline);
}

/// `button` at `(x, y)` with `icon` centred in it.
fn button(canvas: &mut Canvas<'_>, (x, y): (f32, f32), button: Button, icon: Icon) {
    let (button_width, button_height) = button.frame();

    fill_rounded(
        canvas,
        x,
        y,
        button_width as f32,
        button_height as f32,
        5.0,
        panel(),
    );

    let color = if icon == Icon::Remove { TRASH } else { ICON };
    let (width, height) = icon.size();

    chrome::draw(
        canvas,
        Art::Icon { icon, color },
        (
            (x + (button_width as f32 - width) / 2.0).floor(),
            (y + (button_height as f32 - height) / 2.0).floor(),
        ),
    );
}

/// What a focus ring is drawn around.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ring {
    Widget,
    /// The stock bypass switch.
    Switch,
    /// A styled bypass switch: thicker, rounder and paler.
    StyledSwitch,
}

impl Ring {
    const fn look(self) -> ((u8, u8, u8), f32, f32) {
        match self {
            Self::Widget => (WIDGET_FOCUS, 3.0, 18.5),
            Self::Switch => (SWITCH_FOCUS, 2.0, 9.0),
            Self::StyledSwitch => (WIDGET_FOCUS, 3.0, 14.0),
        }
    }
}

/// The focus ring drawn inside `area` once it is touched.
pub fn ring(canvas: &mut Canvas<'_>, area: Area, ring: Ring) {
    let ((red, green, blue), stroke, radius) = ring.look();
    let inset = stroke / 2.0;
    let path = chrome::rounded(
        area.x + inset,
        area.y + inset,
        area.width - stroke,
        area.height - stroke,
        radius,
    );

    if let Some(path) = path {
        stroke_path(
            canvas,
            &path,
            Color::from_rgba8(red, green, blue, 0xff),
            stroke,
        );
    }
}

/// The edge peak meters and "<70 dB" text, drawn on every page, styled or not.
pub fn edge_meters(canvas: &mut Canvas<'_>) {
    let (screen_width, _) = host::SCREEN;
    let caption_width = text::measure(Face::Mono, 15.0, "<70 dB");
    let baseline = 93.0;

    for (bar, text_left) in [
        (4.0, 25.0),
        (
            screen_width as f32 - 14.0,
            screen_width as f32 - 25.0 - caption_width,
        ),
    ] {
        fill_rounded(canvas, bar, 70.0, 10.0, 202.0, 4.0, gray(0x33));
        text::draw(
            canvas,
            Face::Mono,
            "<70 dB",
            15.0,
            gray(0x66),
            Placement::left(text_left, caption_width, baseline),
        );
    }
}
