//! The stock pagination dots.

use crabgram_styling::host;

use crate::render::{
    canvas::Canvas,
    chrome::{self, Art},
};

/// How far left of the screen's middle a styled row of pagination dots sits.
pub const DOTS_SHIFT: f32 = 2.0;

/// How far from a dot's middle a touch still picks it.
pub const DOT_REACH: f32 = 7.0;

/// Room between two stock dots.
const DOT_GAP: u32 = 5;

/// Vertical middle of the stock dots.
const DOT_MIDDLE: f32 = 269.5;

/// Width of a stock dot, larger for the `current` page.
const fn dot_size(current: bool) -> u32 {
    if current { 11 } else { 9 }
}

/// The left edge and width of each stock pagination dot, first page first.
pub fn dot_spans(pages: u32, current: u32) -> impl Iterator<Item = (f32, u32)> {
    let (screen_width, _) = host::SCREEN;
    let total = (0..pages)
        .map(|page| dot_size(page == current) + DOT_GAP)
        .sum::<u32>()
        .saturating_sub(DOT_GAP);
    let start = (screen_width.saturating_sub(total) / 2) as f32;

    (0..pages).scan(start, move |left, page| {
        let size = dot_size(page == current);
        let span = (*left, size);

        *left += (size + DOT_GAP) as f32;
        Some(span)
    })
}

/// The middle of each stock pagination dot, first page first.
pub fn dot_centers(pages: u32, current: u32) -> impl Iterator<Item = (f32, f32)> {
    dot_spans(pages, current).map(|(left, size)| (left + size as f32 / 2.0, DOT_MIDDLE))
}

pub fn dots(canvas: &mut Canvas<'_>, pages: u32, current: u32) {
    if pages <= 1 {
        return;
    }

    for (page, (left, size)) in dot_spans(pages, current).enumerate() {
        chrome::draw(
            canvas,
            Art::Dot {
                current: page as u32 == current,
            },
            (left, DOT_MIDDLE - size as f32 / 2.0 - 0.5),
        );
    }
}
