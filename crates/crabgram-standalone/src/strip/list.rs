//! The drop-down list under a box.

use crabgram_styling::host;

use crate::{
    render::{
        look::Area,
        text::{self, Face},
    },
    strip::{
        ContentPoint, HEIGHT, VALUE_SIZE,
        change::Change,
        field::{Field, Shape},
    },
};

pub const DROP_ROW_HEIGHT: f32 = 32.0;
pub const DROP_PADDING: f32 = 4.0;
pub const DROP_TOP: f32 = HEIGHT as f32 + DROP_PADDING;
const DROP_MIN_WIDTH: f32 = 220.0;

/// Distance from a list's sides to its labels.
pub const LABEL_INSET: f32 = 16.0;
pub const VISIBLE_ROWS: usize = 8;

/// An open drop-down list under its box.
pub struct List {
    pub field: Field,
    pub entries: Vec<Change>,
    /// The entries as drawn.
    pub labels: Vec<String>,
    left: f32,
    /// Fits the widest label, within the screen.
    width: f32,
    /// The entry in the top row.
    pub scroll: usize,
}

impl List {
    /// The list of `entries` under the box of `field`, given the number of channel boxes.
    pub fn new(field: Field, entries: Vec<Change>, channel_boxes: usize) -> Self {
        let Shape { left, width, .. } = field.shape(channel_boxes);
        let labels: Vec<String> = entries.iter().map(Change::label).collect();
        let widest = labels
            .iter()
            .map(|label| text::measure(Face::Mono, VALUE_SIZE, label))
            .fold(0.0, f32::max);
        let width = (widest + 2.0 * LABEL_INSET)
            .max(width.max(DROP_MIN_WIDTH))
            .min(host::SCREEN.0 as f32 - left);
        let room = width - 2.0 * LABEL_INSET;

        Self {
            field,
            labels: labels
                .iter()
                .map(|label| text::fitted(Face::Mono, VALUE_SIZE, label, room).into_owned())
                .collect(),
            entries,
            left,
            width,
            scroll: 0,
        }
    }

    pub const fn last_scroll(&self) -> usize {
        self.entries.len().saturating_sub(VISIBLE_ROWS)
    }

    pub fn visible_rows(&self) -> usize {
        (self.entries.len() - self.scroll).min(VISIBLE_ROWS)
    }

    /// Where the list is drawn and pressed.
    pub fn area(&self) -> Area<ContentPoint> {
        Area::new(
            self.left,
            f32::from(HEIGHT),
            self.width,
            self.visible_rows() as f32 * DROP_ROW_HEIGHT + 2.0 * DROP_PADDING,
        )
    }

    /// The entry a press at `point` picks.
    pub fn entry_at(self, point: ContentPoint) -> Option<Change> {
        let row = ((point.y - DROP_TOP) / DROP_ROW_HEIGHT).floor();
        let inside =
            self.area().contains(point) && (0.0..self.visible_rows() as f32).contains(&row);

        inside
            .then(|| self.entries.into_iter().nth(self.scroll + row as usize))
            .flatten()
    }

    /// Positive steps scroll up.
    pub fn scroll(&mut self, steps: i8) {
        self.scroll = self
            .scroll
            .saturating_add_signed(-isize::from(steps))
            .min(self.last_scroll());
    }
}
