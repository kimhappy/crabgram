mod change;
mod field;
mod list;

use crabgram::anagram::{MAX_BPM, MIN_BPM};
use crabgram_styling::host;

pub use self::change::{Change, SCALES};
use crate::{
    audio::{Caps, DeviceChannel, Dir, Io, PerDir, Pick, PluginChannel, Settings},
    render::{
        canvas::Canvas,
        look::{self, Point, ScreenPoint, fill_rounded},
        text::{self, Face, Placement},
    },
    strip::{
        change::UNSCALED,
        field::{Field, STEP_WIDTH, Shape, row_top},
        list::{DROP_ROW_HEIGHT, DROP_TOP, LABEL_INSET, List, VISIBLE_ROWS},
    },
};

pub const HEIGHT: u16 = 88;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentPoint {
    pub x: f32,
    pub y: f32,
}

impl ContentPoint {
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn on_screen(self) -> ScreenPoint {
        ScreenPoint::new(self.x, self.y - f32::from(HEIGHT))
    }
}

impl Point for ContentPoint {
    fn xy(self) -> (f32, f32) {
        (self.x, self.y)
    }
}

const MAX_CHANNEL_BOXES: usize = 4;
const LIST_RADIUS: f32 = 8.0;

const CAPTION_OFFSET: f32 = 14.0;
const CAPTION_WIDTH: f32 = 80.0;
const CAPTION_SIZE: f32 = 18.0;

const CAPTION_BASELINE: f32 = 22.0;
const VALUE_BASELINE: f32 = 21.0;
const STATUS_SIZE: f32 = 14.0;
const VALUE_SIZE: f32 = 15.0;

const PIXELS_PER_BPM: f32 = 3.0;
const MIN_TEMPO: u16 = MIN_BPM as u16;
const MAX_TEMPO: u16 = MAX_BPM as u16;

#[derive(Clone, Copy, Debug)]
struct TempoDrag {
    start_y: f32,
    bpm: u16,
}

pub struct Strip {
    io: Io,
    scale: usize,
    bpm: u16,
    status: String,
    revision: u64,
    open: Option<List>,
    caps: PerDir<Option<Caps>>,
    names: PerDir<Vec<String>>,
    plugin_channels: usize,
    drag: Option<TempoDrag>,
}

impl Strip {
    #[must_use]
    pub fn new(plugin_channels: usize) -> Self {
        Self {
            io: Io {
                input: Some(Settings::unread(Pick::Default, plugin_channels)),
                output: Settings::unread(Pick::Default, plugin_channels),
            },
            scale: UNSCALED,
            bpm: MIN_TEMPO,
            status: String::new(),
            revision: 0,
            open: None,
            caps: PerDir::default(),
            names: PerDir::default(),
            plugin_channels,
            drag: None,
        }
    }

    pub fn show_fitted(&mut self, caps: PerDir<Caps>, io: Io) {
        let caps = caps.map(Some);

        if (&caps, &io) != (&self.caps, &self.io) {
            self.caps = caps;
            self.io = io;
            self.revise();
        }
    }

    #[must_use]
    pub const fn io(&self) -> &Io {
        &self.io
    }

    pub fn show_scale(&mut self, scale: f32) {
        let nearest = (0..SCALES.len())
            .min_by(|&a, &b| {
                (SCALES[a] - scale)
                    .abs()
                    .total_cmp(&(SCALES[b] - scale).abs())
            })
            .unwrap_or(UNSCALED);

        if nearest != self.scale {
            self.scale = nearest;
            self.revise();
        }
    }

    pub const fn show_tempo(&mut self, bpm: f32) {
        let bpm = bpm.round().clamp(MIN_BPM, MAX_BPM) as u16;

        if bpm != self.bpm {
            self.bpm = bpm;
            self.revise();
        }
    }

    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.revise();
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    const fn revise(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    fn update(&mut self, dir: Dir, change: impl FnOnce(Settings) -> Settings) {
        if let Some(settings) = self.io.get_mut(dir) {
            let changed = change(settings.clone());

            *settings = match &self.caps[dir] {
                Some(caps) => changed.fitted(caps),
                None => changed,
            };
        }
    }

    fn channel_boxes(&self) -> usize {
        self.plugin_channels.min(MAX_CHANNEL_BOXES)
    }

    pub fn apply(&mut self, change: &Change) -> bool {
        if self.is_current(change) {
            return false;
        }

        let unread = |pick: &Pick| Settings::unread(pick.clone(), self.plugin_channels);

        match change {
            Change::Input(pick) => {
                self.io.input = pick.as_ref().map(unread);
                self.caps[Dir::Input] = None;
            }
            Change::Output(pick) => {
                self.io.output = unread(pick);
                self.caps[Dir::Output] = None;
            }
            &Change::Rate(dir, rate) => self.update(dir, |it| it.with_rate(rate)),
            &Change::Buffer(dir, buffer) => self.update(dir, |it| it.with_buffer(buffer)),
            &Change::Channel {
                dir,
                plugin,
                device,
            } => self.update(dir, |it| it.with_channel(plugin, device)),
            Change::Scale(_) | Change::Bpm(_) => return true,
        }

        self.revise();
        true
    }

    fn fields(&self) -> impl Iterator<Item = Field> {
        let channel_boxes = self.channel_boxes();

        Dir::BOTH
            .into_iter()
            .flat_map(move |dir| {
                [Field::Device(dir), Field::Rate(dir), Field::Buffer(dir)]
                    .into_iter()
                    .chain(
                        (0..channel_boxes)
                            .map(move |channel| Field::Channel(dir, PluginChannel(channel))),
                    )
            })
            .chain([Field::Scale, Field::Bpm])
    }

    fn field_at(&self, point: ContentPoint) -> Option<Field> {
        let channel_boxes = self.channel_boxes();

        self.fields()
            .find(|field| field.shape(channel_boxes).contains(point))
    }

    #[must_use]
    pub fn covers(&self, point: ContentPoint) -> bool {
        point.y < f32::from(HEIGHT) || self.open.is_some()
    }

    fn current(&self, field: Field) -> Option<Change> {
        let settings = |dir| self.io.get(dir);

        match field {
            Field::Device(Dir::Input) => Some(Change::Input(
                self.io.input.as_ref().map(|it| it.pick().clone()),
            )),
            Field::Device(Dir::Output) => Some(Change::Output(self.io.output.pick().clone())),
            Field::Rate(dir) => settings(dir).map(|it| Change::Rate(dir, it.rate())),
            Field::Buffer(dir) => settings(dir).map(|it| Change::Buffer(dir, it.buffer())),
            Field::Channel(dir, plugin) => settings(dir).map(|it| Change::Channel {
                dir,
                plugin,
                device: it.channel(plugin),
            }),
            Field::Scale => Some(Change::Scale(self.scale)),
            Field::Bpm => Some(Change::Bpm(self.bpm)),
        }
    }

    fn is_current(&self, change: &Change) -> bool {
        self.current(change.field()).as_ref() == Some(change)
    }

    fn entries(&self, field: Field) -> Vec<Change> {
        let names = |dir: Dir| self.names[dir].iter().cloned().map(Pick::Device);

        match field {
            Field::Device(Dir::Input) => [Some(Pick::Default), None]
                .into_iter()
                .chain(names(Dir::Input).map(Some))
                .map(Change::Input)
                .collect(),
            Field::Device(Dir::Output) => std::iter::once(Pick::Default)
                .chain(names(Dir::Output))
                .map(Change::Output)
                .collect(),
            Field::Rate(dir) | Field::Buffer(dir) | Field::Channel(dir, _) => {
                self.io.get(dir).map_or_default(|settings| {
                    Self::settings_entries(field, settings, self.caps[dir].as_ref())
                })
            }
            Field::Scale => (0..SCALES.len()).map(Change::Scale).collect(),
            Field::Bpm => Vec::new(),
        }
    }

    fn settings_entries(field: Field, settings: &Settings, caps: Option<&Caps>) -> Vec<Change> {
        match field {
            Field::Rate(dir) => caps
                .into_iter()
                .flat_map(Caps::rates)
                .map(|&rate| Change::Rate(dir, rate))
                .collect(),
            Field::Buffer(dir) => std::iter::once(None)
                .chain(
                    caps.into_iter()
                        .flat_map(|caps| caps.buffers(settings))
                        .map(Some),
                )
                .map(|buffer| Change::Buffer(dir, buffer))
                .collect(),
            Field::Channel(dir, plugin) => {
                let devices = caps.map_or(0, |caps| caps.channels(settings.rate()));

                (0..devices)
                    .map(|device| Change::Channel {
                        dir,
                        plugin,
                        device: DeviceChannel(device),
                    })
                    .collect()
            }
            Field::Device(_) | Field::Scale | Field::Bpm => Vec::new(),
        }
    }

    fn list(&self, field: Field) -> Option<List> {
        let entries = self.entries(field);

        (!entries.is_empty()).then(|| List::new(field, entries, self.channel_boxes()))
    }

    pub fn press(&mut self, point: ContentPoint) -> Option<Change> {
        let pressed = self.field_at(point);

        if let Some(list) = self.open.take() {
            let field = list.field;

            if let Some(entry) = list.entry_at(point) {
                return Some(entry);
            }
            if pressed.is_none_or(|it| it == field) {
                return None;
            }
        }

        match pressed? {
            Field::Bpm => Some(self.press_bpm(point)),
            field => {
                self.open = self.list(field);
                None
            }
        }
    }

    fn tempo(bpm: u16, steps: i32) -> Change {
        let bpm = (i32::from(bpm) + steps).clamp(i32::from(MIN_TEMPO), i32::from(MAX_TEMPO));

        Change::Bpm(u16::try_from(bpm).unwrap_or(MIN_TEMPO))
    }

    fn press_bpm(&mut self, point: ContentPoint) -> Change {
        let Shape { left, width, .. } = Field::Bpm.shape(self.channel_boxes());
        let right = left + width;
        let step = if point.x >= right - STEP_WIDTH {
            1
        } else if point.x >= right - 2.0 * STEP_WIDTH {
            -1
        } else {
            0
        };

        self.drag = (step == 0).then_some(TempoDrag {
            start_y: point.y,
            bpm: self.bpm,
        });
        Self::tempo(self.bpm, step)
    }

    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn drag(&self, point: ContentPoint) -> Option<Change> {
        self.drag.map(|TempoDrag { start_y, bpm }| {
            Self::tempo(bpm, ((start_y - point.y) / PIXELS_PER_BPM).round() as i32)
        })
    }

    pub const fn release(&mut self) {
        self.drag = None;
    }

    pub fn close_list(&mut self) -> bool {
        self.open.take().is_some()
    }

    #[must_use]
    pub const fn is_listing(&self) -> bool {
        self.open.is_some()
    }

    pub fn relist(&mut self, names: PerDir<Vec<String>>) -> bool {
        self.names = names;

        let Some(field) = self
            .open
            .as_ref()
            .map(|open| open.field)
            .filter(|field| matches!(field, Field::Device(_)))
        else {
            return false;
        };
        let entries = self.entries(field);
        let channel_boxes = self.channel_boxes();

        self.open.as_mut().is_some_and(|open| {
            let changed = open.entries != entries;
            let scroll = open.scroll;

            *open = List::new(field, entries, channel_boxes);
            open.scroll = scroll.min(open.last_scroll());
            changed
        })
    }

    #[must_use]
    pub const fn lists_devices(&self) -> bool {
        matches!(
            self.open,
            Some(List {
                field: Field::Device(_),
                ..
            })
        )
    }

    pub fn wheel(&mut self, point: ContentPoint, steps: i8) -> Option<Change> {
        if let Some(list) = &mut self.open {
            list.scroll(steps);
            return None;
        }

        match self.field_at(point)? {
            Field::Device(_) => None,
            Field::Bpm => Some(Self::tempo(self.bpm, i32::from(steps)))
                .filter(|tempo| !self.is_current(tempo)),
            field => {
                let entries = self.entries(field);
                let index = entries.iter().position(|entry| self.is_current(entry))?;
                let next = index
                    .saturating_add_signed(-isize::from(steps))
                    .min(entries.len() - 1);

                (next != index).then(|| entries[next].clone())
            }
        }
    }

    fn selector(&self, canvas: &mut Canvas<'_>, field: Field) {
        let Shape {
            left,
            top,
            name_offset,
            room,
            ..
        } = field.shape(self.channel_boxes());
        let current = self.current(field);
        let (label, value_color) = current.as_ref().map_or_else(
            || ("-".to_owned(), look::muted()),
            |it| (it.label(), look::text_color()),
        );

        text::draw(
            canvas,
            Face::Heading,
            &field.caption(),
            CAPTION_SIZE,
            look::muted(),
            Placement::left(left + CAPTION_OFFSET, CAPTION_WIDTH, top + CAPTION_BASELINE),
        );
        text::draw(
            canvas,
            Face::Mono,
            &text::fitted(Face::Mono, VALUE_SIZE, &label, room),
            VALUE_SIZE,
            value_color,
            Placement::left(left + name_offset, room, top + VALUE_BASELINE),
        );
    }

    fn steps(canvas: &mut Canvas<'_>, channel_boxes: usize) {
        let Shape {
            left, top, width, ..
        } = Field::Bpm.shape(channel_boxes);
        let right = left + width;

        for (label, from) in [("-", right - 2.0 * STEP_WIDTH), ("+", right - STEP_WIDTH)] {
            text::draw(
                canvas,
                Face::Mono,
                label,
                CAPTION_SIZE,
                look::text_color(),
                Placement::mid(from, STEP_WIDTH, top + CAPTION_BASELINE),
            );
        }
    }

    pub fn draw_bar(&self, canvas: &mut Canvas<'_>) {
        let width = host::SCREEN.0 as f32;
        let channel_boxes = self.channel_boxes();

        look::clear(canvas);
        for field in self.fields() {
            self.selector(canvas, field);
        }
        Self::steps(canvas, channel_boxes);

        let status_left = Field::Scale.shape(channel_boxes).left;

        text::draw(
            canvas,
            Face::Mono,
            &text::fitted(Face::Mono, STATUS_SIZE, &self.status, width - status_left),
            STATUS_SIZE,
            look::muted(),
            Placement::left(
                status_left,
                width - status_left,
                row_top(1) + VALUE_BASELINE,
            ),
        );
    }

    pub fn draw_overlay(&self, canvas: &mut Canvas<'_>) {
        let Some(list) = &self.open else {
            return;
        };
        let area = list.area();
        let (left, top, width, height) = (area.x(), area.y(), area.width(), area.height());

        fill_rounded(canvas, left, top, width, height, LIST_RADIUS, look::panel());

        list.entries
            .iter()
            .zip(&list.labels)
            .skip(list.scroll)
            .take(VISIBLE_ROWS)
            .enumerate()
            .for_each(|(row, (entry, label))| {
                let y = DROP_TOP + row as f32 * DROP_ROW_HEIGHT;
                let chosen = self.is_current(entry);

                if chosen {
                    fill_rounded(
                        canvas,
                        left + 6.0,
                        y,
                        width - 12.0,
                        DROP_ROW_HEIGHT - 2.0,
                        6.0,
                        look::accent(),
                    );
                }

                text::draw(
                    canvas,
                    Face::Mono,
                    label,
                    VALUE_SIZE,
                    if chosen {
                        look::panel()
                    } else {
                        look::text_color()
                    },
                    Placement::left(
                        left + LABEL_INSET,
                        width - 2.0 * LABEL_INSET,
                        y + VALUE_BASELINE,
                    ),
                );
            });
    }
}

#[cfg(test)]
mod tests {
    use crabgram_styling::host;
    use rstest::rstest;
    use tiny_skia::Pixmap;

    use super::{
        Change, ContentPoint, Face, HEIGHT, MAX_CHANNEL_BOXES, MAX_TEMPO, MIN_TEMPO, Point as _,
        Strip, VALUE_SIZE,
        change::{SCALES, UNSCALED},
        field::{
            BOX_HEIGHT, BOX_TOP, BUFFER_LEFT, DEVICE_LEFT, Field, RATE_LEFT, ROW_HEIGHT_OF_STRIP,
            STEP_WIDTH, Shape, row_top,
        },
        list::{DROP_PADDING, DROP_ROW_HEIGHT, DROP_TOP, LABEL_INSET},
        look, text,
    };
    use crate::{
        CONTENT,
        audio::{
            self, COMMON_BUFFERS, COMMON_RATES, Caps, DeviceChannel, Dir, PerDir, Pick,
            PluginChannel, Settings,
        },
        render::{Renderer, canvas::Canvas},
    };

    fn fits(field: Field, value: &str) -> bool {
        text::measure(Face::Mono, VALUE_SIZE, value) <= field.shape(MAX_CHANNEL_BOXES).room
    }

    #[rstest]
    fn the_screen_starts_right_below_the_strip() {
        let strip = Strip::new(2);
        let top = ContentPoint::new(30.0, f32::from(HEIGHT));

        assert!(strip.covers(ContentPoint::new(30.0, f32::from(HEIGHT) - 1.0)));
        assert!(!strip.covers(top));
        assert_eq!(top.on_screen().xy(), (30.0, 0.0));
    }

    #[rstest]
    fn every_tempo_fits_its_box_left_of_its_steps() {
        let Shape {
            left,
            width,
            name_offset,
            room,
            ..
        } = Field::Bpm.shape(2);

        assert!(fits(Field::Bpm, &MAX_TEMPO.to_string()));
        assert!(left + name_offset + room <= left + width - 2.0 * STEP_WIDTH);
    }

    #[rstest]
    fn every_common_rate_and_buffer_fits_its_box_whole() {
        let rates = COMMON_RATES.map(|rate| rate.to_string());
        let buffers = COMMON_BUFFERS
            .map(Some)
            .into_iter()
            .chain([None])
            .map(audio::buffer_label);

        assert!(rates.iter().all(|rate| fits(Field::Rate(Dir::Input), rate)));
        assert!(
            buffers
                .into_iter()
                .all(|buffer| fits(Field::Buffer(Dir::Output), &buffer))
        );
    }

    #[rstest]
    fn every_scale_fits_its_box_whole() {
        assert!((0..SCALES.len()).all(|scale| fits(Field::Scale, &Change::Scale(scale).label())));
    }

    #[rstest]
    fn the_boxes_of_the_most_channels_stay_on_the_screen() {
        let Shape { left, width, .. } = Field::Bpm.shape(MAX_CHANNEL_BOXES);

        assert!(left + width <= host::SCREEN.0 as f32);
    }

    fn strip() -> Strip {
        let range = |(min, max)| {
            cpal::SupportedStreamConfigRange::new(
                4,
                min,
                max,
                cpal::SupportedBufferSize::Range { min: 64, max: 128 },
                cpal::SampleFormat::F32,
            )
        };
        let caps = Caps::of_ranges(&[range((44_100, 48_000)), range((96_000, 96_000))]);

        fitted(&caps)
    }

    fn fitted(caps: &Caps) -> Strip {
        let mut strip = Strip::new(2);
        let caps = PerDir::from_fn(|_| caps.clone());
        let io = strip.io.clone().fitted(&caps);

        strip.show_fitted(caps, io);
        strip
    }

    fn input(strip: &Strip) -> &Settings {
        strip.io.input.as_ref().unwrap()
    }

    fn middle(left: f32, row: f32) -> ContentPoint {
        ContentPoint::new(left + 10.0, BOX_TOP + ROW_HEIGHT_OF_STRIP * row + 10.0)
    }

    fn row_y(row: usize) -> f32 {
        f32::from(HEIGHT) + DROP_PADDING + DROP_ROW_HEIGHT * row as f32 + 10.0
    }

    fn channel(dir: Dir, plugin: usize, device: usize) -> Change {
        Change::Channel {
            dir,
            plugin: PluginChannel(plugin),
            device: DeviceChannel(device),
        }
    }

    fn named(names: &[&str]) -> PerDir<Vec<String>> {
        PerDir::from_fn(|_| names.iter().map(|&name| name.to_owned()).collect())
    }

    #[rstest]
    fn picking_the_value_already_set_restarts_nothing() {
        let mut strip = strip();
        let rate = strip.io.output.rate();

        assert!(!strip.apply(&Change::Rate(Dir::Output, rate)));
        assert!(strip.apply(&Change::Rate(Dir::Output, 96_000)));
        assert_eq!(strip.io.output.rate(), 96_000);
        assert!(!strip.apply(&Change::Rate(Dir::Output, 96_000)));
        assert!(strip.apply(&Change::Buffer(Dir::Input, Some(64))));
        assert!(!strip.apply(&Change::Buffer(Dir::Input, Some(64))));
        assert!(strip.apply(&channel(Dir::Input, 1, 3)));
        assert_eq!(
            input(&strip).channels(),
            [DeviceChannel(0), DeviceChannel(3)]
        );
        assert!(!strip.apply(&channel(Dir::Input, 1, 3)));
        assert!(!strip.apply(&Change::Input(Some(Pick::Default))));
    }

    #[rstest]
    fn the_bar_is_revised_by_a_change_but_not_by_its_lists() {
        let mut strip = strip();
        let mut revised = {
            let mut seen = strip.revision();

            move |strip: &Strip| core::mem::replace(&mut seen, strip.revision()) != seen
        };

        strip.set_status("starting the audio");
        assert!(revised(&strip));

        assert_eq!(strip.press(middle(RATE_LEFT, 0.0)), None);
        assert_eq!(strip.wheel(middle(RATE_LEFT, 0.0), -1), None);
        assert!(!strip.apply(&Change::Bpm(MIN_TEMPO)));
        assert!(!revised(&strip));

        assert!(strip.apply(&Change::Rate(Dir::Input, 96_000)));
        assert!(revised(&strip));
    }

    #[rstest]
    fn a_buffer_the_new_mode_cannot_take_is_forgotten() {
        let range = |channels, buffers: (u32, u32)| {
            cpal::SupportedStreamConfigRange::new(
                channels,
                48_000,
                48_000,
                cpal::SupportedBufferSize::Range {
                    min: buffers.0,
                    max: buffers.1,
                },
                cpal::SampleFormat::F32,
            )
        };
        let mut strip = fitted(&Caps::of_ranges(&[
            range(2, (64, 64)),
            range(4, (256, 256)),
        ]));

        assert!(strip.apply(&Change::Buffer(Dir::Input, Some(64))));
        assert!(strip.apply(&channel(Dir::Input, 1, 3)));
        assert_eq!(input(&strip).buffer(), None);
    }

    #[rstest]
    fn a_newly_picked_device_shows_no_caps_and_opens_no_empty_list() {
        let mut strip = strip();
        let other = Pick::Device("other".to_owned());

        assert!(strip.apply(&Change::Rate(Dir::Input, 96_000)));
        assert!(strip.apply(&Change::Input(Some(other.clone()))));
        assert_eq!(*input(&strip), Settings::unread(other, 2));
        assert_eq!(strip.caps[Dir::Input], None);
        assert_eq!(strip.entries(Field::Rate(Dir::Input)), []);
        assert_eq!(strip.press(middle(RATE_LEFT, 0.0)), None);
        assert!(!strip.is_listing());
    }

    #[rstest]
    fn the_settings_of_the_silent_input_offer_nothing() {
        let mut strip = strip();

        assert!(strip.apply(&Change::Input(None)));

        for field in [
            Field::Rate(Dir::Input),
            Field::Buffer(Dir::Input),
            Field::Channel(Dir::Input, PluginChannel(0)),
        ] {
            let point = middle(field.shape(2).left, 0.0);

            assert_eq!(strip.current(field), None);
            assert_eq!(strip.press(point), None);
            assert!(!strip.is_listing(), "{field:?}");
            assert_eq!(strip.wheel(point, 1), None, "{field:?}");
        }

        assert!(strip.current(Field::Buffer(Dir::Output)).is_some());
    }

    #[rstest]
    fn retrying_the_same_device_keeps_the_settings_chosen() {
        let mut strip = strip();

        assert!(strip.apply(&Change::Rate(Dir::Input, 96_000)));
        assert!(strip.apply(&channel(Dir::Input, 1, 3)));

        let chosen = strip.io.clone();

        assert!(!strip.apply(&Change::Input(Some(Pick::Default))));
        assert_eq!(strip.io, chosen);
    }

    #[rstest]
    fn the_scale_and_the_tempo_show_what_the_window_and_the_port_took() {
        let mut strip = strip();

        assert!(strip.apply(&Change::Scale(UNSCALED + 2)));
        assert_eq!(strip.current(Field::Scale), Some(Change::Scale(UNSCALED)));
        strip.show_scale(1.4);
        assert_eq!(
            strip.current(Field::Scale),
            Some(Change::Scale(UNSCALED + 1))
        );

        assert!(strip.apply(&Change::Bpm(120)));
        assert_eq!(strip.current(Field::Bpm), Some(Change::Bpm(MIN_TEMPO)));
        strip.show_tempo(120.0);
        assert_eq!(strip.current(Field::Bpm), Some(Change::Bpm(120)));
        assert!(!strip.apply(&Change::Bpm(120)));

        assert!(!Change::Scale(2).restarts_audio() && !Change::Bpm(120).restarts_audio());
    }

    #[rstest]
    fn a_list_opens_on_its_box_and_a_row_picks_its_entry() {
        let mut strip = strip();
        let ContentPoint { x, y } = middle(RATE_LEFT, 0.0);

        assert_eq!(strip.press(ContentPoint::new(x, y)), None);
        assert!(strip.is_listing());
        assert!(strip.covers(ContentPoint::new(x, 500.0)));
        assert_eq!(
            strip.press(ContentPoint::new(x, row_y(1))),
            Some(Change::Rate(Dir::Input, 48_000))
        );
        assert!(!strip.is_listing());
    }

    #[rstest]
    fn a_press_outside_the_open_list_closes_it_and_picks_nothing() {
        let mut strip = strip();
        let pressed = middle(RATE_LEFT, 1.0);
        let ContentPoint { x, .. } = pressed;

        assert_eq!(strip.press(pressed), None);
        assert_eq!(strip.press(ContentPoint::new(x - 100.0, row_y(0))), None);
        assert!(!strip.is_listing());

        assert_eq!(strip.press(pressed), None);
        assert_eq!(strip.press(ContentPoint::new(x, row_y(3))), None);
        assert!(!strip.is_listing());

        assert_eq!(strip.press(pressed), None);
        assert_eq!(strip.press(ContentPoint::new(x, f32::from(HEIGHT))), None);
    }

    #[rstest]
    fn a_press_on_another_box_opens_its_list_and_on_the_same_box_closes_it() {
        let mut strip = strip();
        let buffer = middle(BUFFER_LEFT, 0.0);

        assert_eq!(strip.press(middle(RATE_LEFT, 0.0)), None);
        assert_eq!(strip.press(buffer), None);
        assert!(strip.is_listing());
        assert_eq!(
            strip.press(ContentPoint::new(buffer.x, row_y(0))),
            Some(Change::Buffer(Dir::Input, None))
        );

        assert_eq!(strip.press(buffer), None);
        assert_eq!(strip.press(buffer), None);
        assert!(!strip.is_listing());
    }

    #[rstest]
    fn the_wheel_scrolls_a_long_list_and_rows_follow_it() {
        let mut strip = strip();
        let names: Vec<String> = (0..12).map(|index| format!("device {index}")).collect();
        let device = middle(DEVICE_LEFT, 0.0);

        strip.relist(PerDir::from_fn(|_| names.clone()));
        assert_eq!(strip.press(device), None);
        assert_eq!(strip.wheel(device, -3), None);
        assert_eq!(strip.wheel(device, -100), None);
        assert_eq!(
            strip.press(ContentPoint::new(device.x, row_y(0))),
            Some(Change::Input(Some(Pick::Device("device 4".to_owned()))))
        );
    }

    #[rstest]
    fn a_new_listing_shows_in_the_open_device_list_only() {
        let mut strip = strip();
        let device = middle(DEVICE_LEFT, 0.0);

        assert!(!strip.relist(named(&["old"])));
        assert_eq!(strip.press(device), None);
        assert!(strip.relist(named(&["new"])));
        assert!(!strip.relist(named(&["new"])));
        assert!(strip.lists_devices());
        assert_eq!(
            strip.press(ContentPoint::new(device.x, row_y(2))),
            Some(Change::Input(Some(Pick::Device("new".to_owned()))))
        );

        assert_eq!(strip.press(middle(RATE_LEFT, 0.0)), None);
        assert!(!strip.lists_devices());
        assert!(!strip.relist(named(&["newer"])));
    }

    #[rstest]
    fn a_device_list_tells_apart_long_names_that_differ_at_the_end() {
        let mut strip = strip();
        let long = "A sound card whose name runs far past its box, port";

        strip.relist(named(&[&format!("{long} 1"), &format!("{long} 2")]));
        assert_eq!(strip.press(middle(DEVICE_LEFT, 0.0)), None);

        let list = strip.open.as_ref().unwrap();

        assert_eq!(list.labels[2..], [format!("{long} 1"), format!("{long} 2")]);
    }

    #[rstest]
    fn a_list_too_wide_for_the_screen_stays_on_it() {
        let mut strip = strip();
        let endless = "port ".repeat(200);

        strip.relist(named(&[&endless]));
        assert_eq!(strip.press(middle(DEVICE_LEFT, 1.0)), None);

        let list = strip.open.as_ref().unwrap();
        let area = list.area();

        assert!(area.x() + area.width() <= host::SCREEN.0 as f32);
        assert!(list.labels[1].ends_with("..."));
    }

    #[rstest]
    fn closing_the_list_picks_nothing_and_closes_it_once() {
        let mut strip = strip();
        let io = strip.io.clone();

        assert_eq!(strip.press(middle(RATE_LEFT, 0.0)), None);
        assert!(strip.close_list());
        assert!(!strip.is_listing());
        assert!(!strip.close_list());
        assert_eq!(strip.io, io);
    }

    #[rstest]
    fn a_press_on_the_tempo_drags_it_up_and_down_within_its_range() {
        let mut strip = strip();
        let pressed = middle(Field::Bpm.shape(2).left, 0.0);
        let at = |y| ContentPoint::new(pressed.x, y);

        assert_eq!(strip.press(pressed), Some(Change::Bpm(MIN_TEMPO)));
        assert!(strip.is_dragging());
        assert_eq!(
            strip.drag(at(pressed.y - 30.0)),
            Some(Change::Bpm(MIN_TEMPO + 10))
        );
        assert_eq!(
            strip.drag(at(pressed.y + 300.0)),
            Some(Change::Bpm(MIN_TEMPO))
        );
        assert_eq!(
            strip.drag(at(pressed.y - 3_000.0)),
            Some(Change::Bpm(MAX_TEMPO))
        );

        strip.release();
        assert!(!strip.is_dragging());
        assert_eq!(strip.drag(pressed), None);
    }

    #[rstest]
    fn the_tempo_steps_with_its_plus_and_minus() {
        let mut strip = strip();
        let Shape { left, width, .. } = Field::Bpm.shape(2);
        let y = middle(left, 0.0).y;
        let (plus, minus) = (
            ContentPoint::new(left + width - 10.0, y),
            ContentPoint::new(left + width - 40.0, y),
        );

        assert_eq!(strip.press(plus), Some(Change::Bpm(MIN_TEMPO + 1)));
        assert!(!strip.is_dragging());
        strip.show_tempo(f32::from(MIN_TEMPO + 1));
        assert_eq!(strip.press(minus), Some(Change::Bpm(MIN_TEMPO)));
        strip.show_tempo(f32::from(MIN_TEMPO));
        assert_eq!(strip.press(minus), Some(Change::Bpm(MIN_TEMPO)));
    }

    #[rstest]
    fn the_wheel_up_steps_a_box_to_its_previous_entry_and_raises_the_tempo() {
        let mut strip = strip();
        let (rate, scale, tempo) = (
            middle(RATE_LEFT, 0.0),
            middle(Field::Scale.shape(2).left, 0.0),
            middle(Field::Bpm.shape(2).left, 0.0),
        );

        assert_eq!(
            strip.wheel(rate, -1),
            Some(Change::Rate(Dir::Input, 96_000))
        );
        assert_eq!(strip.wheel(rate, 1), Some(Change::Rate(Dir::Input, 44_100)));
        assert_eq!(
            strip.wheel(rate, -5),
            Some(Change::Rate(Dir::Input, 96_000))
        );
        assert!(strip.apply(&Change::Rate(Dir::Input, 96_000)));
        assert_eq!(strip.wheel(rate, -1), None);

        assert_eq!(strip.wheel(scale, -1), Some(Change::Scale(UNSCALED + 1)));
        strip.show_scale(SCALES[0]);
        assert_eq!(strip.wheel(scale, 1), None);
        assert_eq!(
            strip.wheel(middle(BUFFER_LEFT, 1.0), -1),
            Some(Change::Buffer(Dir::Output, Some(64)))
        );
        assert_eq!(strip.wheel(middle(DEVICE_LEFT, 0.0), 1), None);

        assert_eq!(strip.wheel(tempo, 1), Some(Change::Bpm(MIN_TEMPO + 1)));
        assert_eq!(strip.wheel(tempo, -1), None);
        assert!(!strip.is_listing());
    }

    fn drawn(draw: impl FnOnce(&mut Canvas<'_>)) -> Pixmap {
        let mut picture = Pixmap::new(CONTENT.0, CONTENT.1).unwrap();
        let mut renderer = Renderer::default();
        let mut canvas = renderer.canvas(picture.as_mut(), 1.0);

        look::clear(&mut canvas);
        draw(&mut canvas);
        picture
    }

    fn ink(picture: &Pixmap, (left, top): (f32, f32), size: (f32, f32)) -> usize {
        let empty = look::panel().premultiply().to_color_u8();
        let columns = left as u32..((left + size.0) as u32).min(picture.width());

        (top as u32..(top + size.1) as u32)
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| picture.pixel(x, y) != Some(empty))
            .count()
    }

    fn all_ink(picture: &Pixmap) -> usize {
        ink(picture, (0.0, 0.0), (CONTENT.0 as f32, CONTENT.1 as f32))
    }

    #[rstest]
    fn every_caption_value_step_and_the_status_show_in_their_own_place() {
        let mut strip = Strip::new(2);

        strip.set_status("a status longer than the room beside the boxes ".repeat(9));

        let picture = drawn(|canvas| strip.draw_bar(canvas));
        let texts = strip.fields().flat_map(|field| {
            let shape = field.shape(2);

            [
                (shape.left, shape.top, shape.name_offset),
                (shape.left + shape.name_offset, shape.top, shape.room),
            ]
        });
        let tempo = Field::Bpm.shape(2);
        let steps = [2.0, 1.0].map(|step| {
            (
                tempo.left + tempo.width - step * STEP_WIDTH,
                tempo.top,
                STEP_WIDTH,
            )
        });
        let status_left = Field::Scale.shape(2).left;
        let status = (status_left, row_top(1), CONTENT.0 as f32 - status_left);
        let inks: Vec<usize> = texts
            .chain(steps)
            .chain([status])
            .map(|(left, top, width)| ink(&picture, (left, top), (width, BOX_HEIGHT)))
            .collect();

        assert!(inks.iter().all(|&ink| ink > 0), "{inks:?}");
        assert_eq!(inks.iter().sum::<usize>(), all_ink(&picture));
    }

    #[rstest]
    fn every_entry_of_an_open_list_shows_in_its_row_with_the_chosen_one_filled() {
        let mut strip = Strip::new(2);

        assert_eq!(strip.press(middle(Field::Scale.shape(2).left, 0.0)), None);

        let picture = drawn(|canvas| strip.draw_overlay(canvas));
        let area = strip.open.as_ref().unwrap().area();
        let row = (area.width() - 2.0 * 6.0, DROP_ROW_HEIGHT - 2.0);
        let inks = [0.0, 1.0, 2.0, 3.0, 4.0].map(|index| {
            let top = DROP_TOP + index * DROP_ROW_HEIGHT;
            let label = area.x() + LABEL_INSET;

            assert!(ink(&picture, (label, top), (20.0, row.1)) > 0);
            ink(&picture, (area.x() + 6.0, top), row)
        });
        let filled = (0.8 * row.0 * row.1) as usize;

        assert_eq!(
            inks.map(|ink| ink > filled),
            [false, false, true, false, false]
        );
        assert_eq!(inks.iter().sum::<usize>(), all_ink(&picture));
    }
}
