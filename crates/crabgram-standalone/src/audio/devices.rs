use std::{
    collections::BTreeSet,
    fmt,
    ops::{Index, IndexMut},
};

use cpal::{
    BufferSize, Device, DeviceDescription, SampleFormat, StreamConfig, SupportedBufferSize,
    SupportedStreamConfigRange,
    traits::{DeviceTrait, HostTrait},
};

use super::{AudioError, SAMPLE_RATE};

pub const COMMON_RATES: [u32; 11] = [
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
];

pub const COMMON_BUFFERS: [u32; 10] = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dir {
    Input,
    Output,
}

impl Dir {
    pub const BOTH: [Self; 2] = [Self::Input, Self::Output];

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

impl fmt::Display for Dir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Input => "input",
            Self::Output => "output",
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Pick {
    Default,
    Device(String),
}

impl fmt::Display for Pick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Default => "System default",
            Self::Device(name) => name,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PluginChannel(pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct DeviceChannel(pub usize);

fn label(description: &DeviceDescription) -> String {
    let name = description.name().trim_end_matches([',', ' ']);

    description
        .driver()
        .map_or_else(|| name.to_owned(), |driver| format!("{name} ({driver})"))
}

/// ALSA lists a device that neither plays nor records.
fn is_real(description: &DeviceDescription) -> bool {
    description.driver() != Some("null")
}

fn name(device: &Device) -> Option<String> {
    device
        .description()
        .ok()
        .filter(is_real)
        .as_ref()
        .map(label)
}

fn names(devices: impl Iterator<Item = Device>) -> Vec<String> {
    devices.filter_map(|device| name(&device)).collect()
}

pub(super) fn device_names(dir: Dir) -> Vec<String> {
    let host = cpal::default_host();

    match dir {
        Dir::Input => host.input_devices().map(names),
        Dir::Output => host.output_devices().map(names),
    }
    .unwrap_or_default()
}

fn find(mut devices: impl Iterator<Item = Device>, wanted: &str) -> Option<Device> {
    devices.find(|device| name(device).is_some_and(|it| it == wanted))
}

pub(super) fn device(dir: Dir, pick: &Pick) -> Result<Device, AudioError> {
    let host = cpal::default_host();

    match (pick, dir) {
        (Pick::Default, Dir::Input) => host.default_input_device(),
        (Pick::Default, Dir::Output) => host.default_output_device(),
        (Pick::Device(name), Dir::Input) => host.input_devices().ok().and_then(|it| find(it, name)),
        (Pick::Device(name), Dir::Output) => {
            host.output_devices().ok().and_then(|it| find(it, name))
        }
    }
    .ok_or_else(|| match pick {
        Pick::Device(name) => AudioError::NoDevice {
            dir,
            name: name.clone(),
        },
        Pick::Default => AudioError::NoDefaultDevice { dir },
    })
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Format {
    F32,
    I32,
    I16,
}

impl Format {
    pub(super) const fn of(format: SampleFormat) -> Option<Self> {
        match format {
            SampleFormat::F32 => Some(Self::F32),
            SampleFormat::I32 => Some(Self::I32),
            SampleFormat::I16 => Some(Self::I16),
            _ => None,
        }
    }
}

type Mode = (Format, SupportedStreamConfigRange);

fn modes(ranges: impl Iterator<Item = SupportedStreamConfigRange>) -> Vec<Mode> {
    ranges
        .filter_map(|range| Some((Format::of(range.sample_format())?, range)))
        .collect()
}

fn rates(modes: &[Mode]) -> Vec<u32> {
    let common: Vec<u32> = COMMON_RATES
        .into_iter()
        .filter(|&rate| modes.iter().any(|(_, it)| it.contains_rate(rate)))
        .collect();

    if common.is_empty() {
        modes
            .iter()
            .flat_map(|(_, it)| [it.min_sample_rate(), it.max_sample_rate()])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    } else {
        common
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Caps {
    modes: Vec<Mode>,
    rates: Vec<u32>,
    unread: Option<Box<cpal::Error>>,
}

impl Caps {
    #[must_use]
    pub fn probe(dir: Dir, pick: &Pick) -> Self {
        device(dir, pick).map_or_default(|device| {
            match dir {
                Dir::Input => device
                    .supported_input_configs()
                    .map(|ranges| Self::from_modes(modes(ranges))),
                Dir::Output => device
                    .supported_output_configs()
                    .map(|ranges| Self::from_modes(modes(ranges))),
            }
            .unwrap_or_else(Self::unread)
        })
    }

    fn from_modes(modes: Vec<Mode>) -> Self {
        Self {
            rates: rates(&modes),
            modes,
            unread: None,
        }
    }

    fn unread(error: cpal::Error) -> Self {
        Self {
            unread: Some(Box::new(error)),
            ..Self::default()
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn of_ranges(ranges: &[SupportedStreamConfigRange]) -> Self {
        Self::from_modes(modes(ranges.iter().copied()))
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.modes.is_empty()
    }

    #[must_use]
    pub fn rates(&self) -> &[u32] {
        &self.rates
    }

    fn at(&self, rate: u32) -> impl Iterator<Item = &Mode> {
        self.modes
            .iter()
            .filter(move |(_, it)| it.contains_rate(rate))
    }

    #[must_use]
    pub fn channels(&self, rate: u32) -> usize {
        self.at(rate)
            .map(|(_, it)| usize::from(it.channels()))
            .max()
            .unwrap_or(0)
    }

    fn mode(&self, rate: u32, needed: usize) -> Option<&Mode> {
        self.at(rate)
            .filter(|(_, it)| usize::from(it.channels()) >= needed)
            .min_by_key(|(format, it)| (*format, it.channels()))
    }

    #[must_use]
    pub fn buffers(&self, settings: &Settings) -> Vec<u32> {
        self.mode(settings.rate, settings.needed())
            .map_or_default(|(_, it)| match *it.buffer_size() {
                SupportedBufferSize::Range { min, max } => COMMON_BUFFERS
                    .into_iter()
                    .filter(|it| (min..=max).contains(it))
                    .collect(),
                SupportedBufferSize::Unknown => Vec::new(),
            })
    }

    #[must_use]
    pub fn default_rate(&self) -> u32 {
        self.rates
            .iter()
            .copied()
            .min_by_key(|rate| rate.abs_diff(SAMPLE_RATE))
            .unwrap_or(SAMPLE_RATE)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    pick: Pick,
    rate: u32,
    buffer: Option<u32>,
    channels: Vec<DeviceChannel>,
}

impl Settings {
    #[must_use]
    pub fn unread(pick: Pick, plugin_channels: usize) -> Self {
        Self {
            pick,
            rate: SAMPLE_RATE,
            buffer: None,
            channels: (0..plugin_channels).map(DeviceChannel).collect(),
        }
    }

    /// Empty `caps` change nothing, so that the settings outlast a missing device.
    #[must_use]
    pub fn fitted(self, caps: &Caps) -> Self {
        if caps.is_empty() {
            return self;
        }

        let rate = if caps.rates.contains(&self.rate) {
            self.rate
        } else {
            caps.default_rate()
        };
        let last = DeviceChannel(caps.channels(rate).saturating_sub(1));
        let fitted = Self {
            rate,
            channels: self
                .channels
                .into_iter()
                .map(|channel| channel.min(last))
                .collect(),
            ..self
        };

        Self {
            buffer: fitted
                .buffer
                .filter(|buffer| caps.buffers(&fitted).contains(buffer)),
            ..fitted
        }
    }

    #[must_use]
    pub const fn pick(&self) -> &Pick {
        &self.pick
    }

    #[must_use]
    pub const fn rate(&self) -> u32 {
        self.rate
    }

    #[must_use]
    pub const fn buffer(&self) -> Option<u32> {
        self.buffer
    }

    #[must_use]
    pub fn channels(&self) -> &[DeviceChannel] {
        &self.channels
    }

    #[must_use]
    pub fn channel(&self, plugin: PluginChannel) -> DeviceChannel {
        self.channels
            .get(plugin.0)
            .copied()
            .unwrap_or(DeviceChannel(0))
    }

    #[must_use]
    pub fn with_rate(self, rate: u32) -> Self {
        Self { rate, ..self }
    }

    #[must_use]
    pub fn with_buffer(self, buffer: Option<u32>) -> Self {
        Self { buffer, ..self }
    }

    #[must_use]
    pub fn with_channel(mut self, plugin: PluginChannel, device: DeviceChannel) -> Self {
        if let Some(channel) = self.channels.get_mut(plugin.0) {
            *channel = device;
        }
        self
    }

    pub(super) fn needed(&self) -> usize {
        self.channels.iter().max().map_or(1, |it| it.0 + 1)
    }
}

impl fmt::Display for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.rate, buffer_label(self.buffer))
    }
}

#[must_use]
pub fn buffer_label(buffer: Option<u32>) -> String {
    buffer.map_or_else(|| "auto".to_owned(), |it| it.to_string())
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PerDir<T>([T; 2]);

impl<T> PerDir<T> {
    pub fn from_fn(value: impl FnMut(Dir) -> T) -> Self {
        Self(Dir::BOTH.map(value))
    }

    pub fn map<U>(self, value: impl FnMut(T) -> U) -> PerDir<U> {
        PerDir(self.0.map(value))
    }
}

impl<T> Index<Dir> for PerDir<T> {
    type Output = T;

    fn index(&self, dir: Dir) -> &T {
        &self.0[dir.index()]
    }
}

impl<T> IndexMut<Dir> for PerDir<T> {
    fn index_mut(&mut self, dir: Dir) -> &mut T {
        &mut self.0[dir.index()]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Io {
    pub input: Option<Settings>,
    pub output: Settings,
}

impl Io {
    #[must_use]
    pub const fn get(&self, dir: Dir) -> Option<&Settings> {
        match dir {
            Dir::Input => self.input.as_ref(),
            Dir::Output => Some(&self.output),
        }
    }

    pub const fn get_mut(&mut self, dir: Dir) -> Option<&mut Settings> {
        match dir {
            Dir::Input => self.input.as_mut(),
            Dir::Output => Some(&mut self.output),
        }
    }

    #[must_use]
    pub fn fitted(self, caps: &PerDir<Caps>) -> Self {
        Self {
            input: self.input.map(|it| it.fitted(&caps[Dir::Input])),
            output: self.output.fitted(&caps[Dir::Output]),
        }
    }
}

pub(super) fn stream_config(
    caps: &Caps,
    dir: Dir,
    settings: &Settings,
) -> Result<(StreamConfig, Format), AudioError> {
    let (needed, rate) = (settings.needed(), settings.rate);

    caps.mode(rate, needed)
        .map(|&(format, range)| {
            let config = StreamConfig {
                buffer_size: settings
                    .buffer
                    .map_or(BufferSize::Default, BufferSize::Fixed),
                ..range.with_sample_rate(rate).config()
            };

            (config, format)
        })
        .ok_or_else(|| {
            caps.unread.clone().map_or(
                AudioError::NoMode {
                    dir,
                    rate,
                    channels: needed,
                },
                |source| AudioError::Read {
                    dir,
                    source: *source,
                },
            )
        })
}

#[cfg(test)]
mod tests {
    use cpal::DeviceDescriptionBuilder;
    use rstest::rstest;

    use super::*;

    #[rstest]
    fn devices_of_one_card_are_told_apart() {
        let card = || DeviceDescriptionBuilder::new("card, ");

        assert_eq!(label(&card().driver("hw:0,1").build()), "card (hw:0,1)");
        assert_eq!(label(&card().build()), "card");
    }

    #[rstest]
    #[case("null", false)]
    #[case("hw:0,1", true)]
    fn the_device_that_does_nothing_is_left_out(#[case] driver: &str, #[case] listed: bool) {
        let description = DeviceDescriptionBuilder::new("card").driver(driver).build();

        assert_eq!(is_real(&description), listed);
    }

    fn range(channels: u16, rates: (u32, u32), buffers: (u32, u32)) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            rates.0,
            rates.1,
            SupportedBufferSize::Range {
                min: buffers.0,
                max: buffers.1,
            },
            SampleFormat::F32,
        )
    }

    #[rstest]
    fn channels_and_buffers_are_those_of_the_mode_a_stream_opens() {
        let caps = Caps::of_ranges(&[
            range(2, (44_100, 48_000), (64, 1024)),
            range(8, (96_000, 96_000), (256, 256)),
        ]);
        let mut settings = Settings::unread(Pick::Default, 2).fitted(&caps);

        assert_eq!((settings.rate, caps.channels(settings.rate)), (48_000, 2));
        assert_eq!(caps.buffers(&settings), [64, 128, 256, 512, 1024]);

        settings.rate = 96_000;
        assert_eq!(
            (caps.channels(96_000), caps.buffers(&settings)),
            (8, vec![256])
        );
    }

    #[rstest]
    fn settings_describe_their_rate_and_buffer() {
        let caps = Caps::of_ranges(&[range(2, (48_000, 48_000), (64, 64))]);

        assert_eq!(
            Settings::unread(Pick::Default, 1).fitted(&caps).to_string(),
            "48000/auto"
        );
    }

    fn channels(channels: &[usize]) -> Vec<DeviceChannel> {
        channels.iter().copied().map(DeviceChannel).collect()
    }

    #[rstest]
    fn fitting_keeps_every_setting_the_device_supports() {
        let caps = Caps::of_ranges(&[
            range(2, (44_100, 48_000), (64, 1024)),
            range(4, (96_000, 96_000), (256, 256)),
        ]);
        let chosen = Settings {
            pick: Pick::Default,
            rate: 96_000,
            buffer: Some(256),
            channels: channels(&[3, 1]),
        };

        assert_eq!(chosen.clone().fitted(&caps), chosen);
        assert_eq!(
            Settings {
                rate: 44_100,
                ..chosen.clone()
            }
            .fitted(&caps),
            Settings {
                rate: 44_100,
                channels: channels(&[1, 1]),
                ..chosen.clone()
            }
        );
        assert_eq!(
            Settings {
                rate: 22_050,
                buffer: Some(2_048),
                ..chosen.clone()
            }
            .fitted(&caps),
            Settings {
                rate: 48_000,
                buffer: None,
                channels: channels(&[1, 1]),
                ..chosen
            }
        );
    }

    #[rstest]
    fn unread_settings_fit_to_the_defaults_of_the_device() {
        let stereo = Caps::of_ranges(&[range(2, (44_100, 96_000), (64, 64))]);
        let mono = Caps::of_ranges(&[range(1, (44_100, 44_100), (64, 64))]);
        let unread = Settings::unread(Pick::Default, 2);

        assert_eq!(
            (
                unread.clone().fitted(&stereo).rate,
                unread.clone().fitted(&stereo).channels
            ),
            (48_000, channels(&[0, 1]))
        );
        assert_eq!(
            (
                unread.clone().fitted(&mono).rate,
                unread.fitted(&mono).channels
            ),
            (44_100, channels(&[0, 0]))
        );
    }

    #[rstest]
    fn a_device_that_cannot_be_read_keeps_the_settings_and_says_why() {
        let busy = Caps::unread(cpal::ErrorKind::DeviceBusy.into());
        let chosen = Settings {
            pick: Pick::Default,
            rate: 96_000,
            buffer: Some(256),
            channels: channels(&[0, 1]),
        };

        assert_eq!(chosen.clone().fitted(&busy), chosen);
        assert!(matches!(
            stream_config(&busy, Dir::Output, &chosen),
            Err(AudioError::Read {
                dir: Dir::Output,
                source,
            }) if source.kind() == cpal::ErrorKind::DeviceBusy
        ));
    }

    #[rstest]
    fn the_most_precise_convertible_format_ranks_first() {
        assert_eq!(Format::of(SampleFormat::I32), Some(Format::I32));

        let formats = [
            SampleFormat::U8,
            SampleFormat::I16,
            SampleFormat::F64,
            SampleFormat::I32,
            SampleFormat::F32,
        ];

        assert_eq!(
            formats.into_iter().filter_map(Format::of).min(),
            Some(Format::F32)
        );
        assert_eq!(
            formats.into_iter().filter_map(Format::of).max(),
            Some(Format::I16)
        );
        assert_eq!(Format::of(SampleFormat::U8), None);
    }
}
