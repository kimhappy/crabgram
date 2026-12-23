//! The "⋮" menu.

use crabgram_styling::host;
use tiny_skia::Color;

use crate::render::{
    canvas::Canvas,
    chrome::{self, Art, Icon},
    look::{Area, ICON, fill_rect, fill_rounded, gray, panel, text_color},
    text::{self, Face, Placement},
};

const MENU_PANEL: (f32, f32) = (764.0, 60.0);
const MENU_ITEM: (f32, f32) = (315.0, 60.0);

/// Space around and between menu items.
const MENU_GAP: f32 = 10.0;

/// What a "⋮" menu item does in a standalone UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Only closes the menu: "Configure quickpot" and "Save default state" have nothing to act
    /// on in a standalone UI.
    Inert,
    About,
    Reset,
}

/// An item of the "⋮" menu, at a `column` and `row` of its buttons; the last row has only the
/// right-hand column.
pub struct MenuItem {
    column: u32,
    row: u32,
    label: &'static str,
    icon: Icon,
    action: MenuAction,
}

impl MenuItem {
    #[must_use]
    pub const fn action(&self) -> MenuAction {
        self.action
    }

    /// The item's button.
    #[must_use]
    pub const fn area(&self) -> Area {
        let (panel_x, panel_y) = MENU_PANEL;
        let (width, height) = MENU_ITEM;

        Area::new(
            (width + MENU_GAP).mul_add(self.column as f32, panel_x + MENU_GAP),
            (height + MENU_GAP).mul_add(self.row as f32, panel_y + MENU_GAP),
            width,
            height,
        )
    }
}

static MENU_ITEMS: [MenuItem; 5] = [
    MenuItem {
        column: 0,
        row: 0,
        label: "Configure quickpot",
        icon: Icon::Settings,
        action: MenuAction::Inert,
    },
    MenuItem {
        column: 1,
        row: 0,
        label: "Save default state",
        icon: Icon::Save,
        action: MenuAction::Inert,
    },
    MenuItem {
        column: 0,
        row: 1,
        label: "About this block",
        icon: Icon::Info,
        action: MenuAction::About,
    },
    MenuItem {
        column: 1,
        row: 1,
        label: "Reset to default state",
        icon: Icon::Reset,
        action: MenuAction::Reset,
    },
    MenuItem {
        column: 1,
        row: 2,
        label: "Restore factory default state",
        icon: Icon::Restore,
        action: MenuAction::Reset,
    },
];

/// The "⋮" menu items shown: "About this block" only with an about page.
pub fn menu_items(has_about: bool) -> impl Iterator<Item = &'static MenuItem> {
    MENU_ITEMS
        .iter()
        .filter(move |item| has_about || item.action != MenuAction::About)
}

/// Flow speed in pixels per second, and the rest at either end in seconds.
const FLOW_SPEED: f32 = 51.0;
const FLOW_REST: f32 = 1.0;

/// A label `overflow` px too long rests, flows to its end, rests and jumps back.
fn flow_offset(overflow: f32, seconds: f32) -> f32 {
    let travel = overflow / FLOW_SPEED;
    let phase = seconds % (travel + 2.0 * FLOW_REST);

    (phase - FLOW_REST).clamp(0.0, travel) * FLOW_SPEED
}

/// `label` centred in `room` (left edge, width), or left-aligned and flowing when too long, cut
/// off at its edges.
fn label_flowing(
    canvas: &mut Canvas<'_>,
    label: &str,
    (left, room): (f32, f32),
    baseline: f32,
    seconds: f32,
) {
    const SIZE: f32 = 22.0;

    let overflow = text::measure(Face::Mono, SIZE, label) - room;
    let at = if overflow > 0.0 {
        Placement::left(left - flow_offset(overflow, seconds), room, baseline)
    } else {
        Placement::mid(left, room, baseline)
    };

    text::draw_within(
        canvas,
        Face::Mono,
        label,
        SIZE,
        text_color(),
        at,
        (left, left + room),
    );
}

/// The "⋮" menu over the dimmed screen; `seconds` drives the flow of long labels.
pub fn menu(canvas: &mut Canvas<'_>, has_about: bool, seconds: f32) {
    let (screen_width, screen_height) = host::SCREEN;
    let (panel_x, panel_y) = MENU_PANEL;

    fill_rect(
        canvas,
        0.0,
        0.0,
        screen_width as f32,
        screen_height as f32,
        Color::from_rgba8(0, 0, 0, 0xb6),
    );
    fill_rect(
        canvas,
        panel_x,
        panel_y,
        screen_width as f32 - panel_x,
        screen_height as f32 - panel_y,
        gray(0x33),
    );

    menu_items(has_about).for_each(|item| {
        let area = item.area();
        let (x, y, width, height) = (area.x, area.y, area.width, area.height);
        let (dx, dy) = item.icon.menu_offset();
        let icon = Art::Icon {
            icon: item.icon,
            color: ICON,
        };

        fill_rounded(canvas, x, y, width, height, 4.0, panel());
        chrome::draw(canvas, icon, (x + dx, y + dy));
        label_flowing(canvas, item.label, (x + 61.0, 239.0), y + 39.5, seconds);
    });
}
