use std::collections::BTreeMap;

use crabgram::{Control, Controls, Field, WidgetKind, access::Output};

use crate::{Axis, Image, Sprite};

macro_rules! setters {
    () => {};
    ($name:ident($($value:ident: $ty:ty),+) => $field:ident = $set:expr; $($rest:tt)*) => {
        setters! {
            #[doc = concat!("Sets [`", stringify!($field), "`](Self::", stringify!($field), "()).")]
            $name($($value: $ty),+) => $field = $set;
            $($rest)*
        }
    };
    ($(#[$doc:meta])+ $name:ident($($value:ident: $ty:ty),+) => $field:ident = $set:expr; $($rest:tt)*) => {
        $(#[$doc])+
        #[must_use]
        pub fn $name(self, $($value: $ty),+) -> Self {
            Self { $field: $set, ..self }
        }

        setters! { $($rest)* }
    };
}

macro_rules! getters {
    () => {};
    ($(#[$doc:meta])* const $name:ident -> $ty:ty = |$this:ident| $get:expr; $($rest:tt)*) => {
        $(#[$doc])*
        #[must_use]
        pub const fn $name(&self) -> $ty {
            let $this = self;

            $get
        }

        getters! { $($rest)* }
    };
    ($(#[$doc:meta])* $name:ident -> $ty:ty = |$this:ident| $get:expr; $($rest:tt)*) => {
        $(#[$doc])*
        #[must_use]
        pub fn $name(&self) -> $ty {
            let $this = self;

            $get
        }

        getters! { $($rest)* }
    };
}

pub(crate) use getters;
pub(crate) use setters;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Icons {
    pub(crate) on: String,
    pub(crate) off: String,
}

impl Icons {
    #[must_use]
    pub fn new(on: impl Into<String>, off: impl Into<String>) -> Self {
        Self {
            on: on.into(),
            off: off.into(),
        }
    }

    getters! {
        const on -> &str = |it| it.on.as_str();

        const off -> &str = |it| it.off.as_str();
    }
}

/// Every sprite has to stay inside the [`BLOCK_IMAGE`](crate::host::BLOCK_IMAGE) square.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BlockImage {
    pub(crate) path: String,
    pub(crate) bypass: Option<Sprite>,
    pub(crate) animations: Vec<Animation>,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Animation {
    pub(crate) symbol: String,
    pub(crate) sprite: Sprite,
}

impl Animation {
    getters! {
        const symbol -> &str = |it| it.symbol.as_str();

        const sprite -> &Sprite = |it| &it.sprite;
    }
}

impl BlockImage {
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            bypass: None,
            animations: Vec::new(),
        }
    }

    getters! {
        const path -> &str = |it| it.path.as_str();

        const bypass -> Option<&Sprite> = |it| it.bypass.as_ref();

        const animations -> &[Animation] = |it| it.animations.as_slice();
    }

    setters! {
        with_bypass(sprite: Sprite) => bypass = Some(sprite);
    }

    #[must_use]
    pub fn with_animation<C: Controls, V>(
        mut self,
        output: Field<C, Output, V>,
        sprite: Sprite,
    ) -> Self {
        self.animations.push(Animation {
            symbol: output.as_ref().symbol().to_owned(),
            sprite,
        });
        self
    }

    pub fn sprites(&self) -> impl Iterator<Item = &Sprite> {
        self.bypass
            .iter()
            .chain(self.animations.iter().map(|it| &it.sprite))
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Overlays {
    pub(crate) blocked: Option<String>,
    pub(crate) inactive: Option<String>,
    pub(crate) in_use: Option<String>,
    pub(crate) unavailable: Option<String>,
}

impl Overlays {
    getters! {
        blocked -> Option<&str> = |it| it.blocked.as_deref();

        inactive -> Option<&str> = |it| it.inactive.as_deref();

        /// The host decides when.
        in_use -> Option<&str> = |it| it.in_use.as_deref();

        /// The host decides when.
        unavailable -> Option<&str> = |it| it.unavailable.as_deref();
    }

    setters! {
        with_blocked(path: impl Into<String>) => blocked = Some(path.into());
        with_inactive(path: impl Into<String>) => inactive = Some(path.into());
        with_in_use(path: impl Into<String>) => in_use = Some(path.into());
        with_unavailable(path: impl Into<String>) => unavailable = Some(path.into());
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [
            ("dgcs:blocked", &self.blocked),
            ("dgcs:inactive", &self.inactive),
            ("dgcs:inUse", &self.in_use),
            ("dgcs:unavailable", &self.unavailable),
        ]
        .into_iter()
        .filter_map(|(predicate, path)| Some((predicate, path.as_deref()?)))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Widget {
    pub(crate) background: Option<Image>,
    pub(crate) background_scenes: Option<Image>,
    pub(crate) control: Image,
    pub(crate) overlays: Overlays,
}

impl Widget {
    #[must_use]
    pub fn new(control: impl Into<Image>) -> Self {
        Self {
            background: None,
            background_scenes: None,
            control: control.into(),
            overlays: Overlays::default(),
        }
    }

    getters! {
        const background -> Option<&Image> = |it| it.background.as_ref();

        /// While the control follows scenes.
        const background_scenes -> Option<&Image> = |it| it.background_scenes.as_ref();

        const control -> &Image = |it| &it.control;

        const overlays -> &Overlays = |it| &it.overlays;
    }

    setters! {
        with_background(image: impl Into<Image>) => background = Some(image.into());
        with_background_scenes(image: impl Into<Image>) => background_scenes = Some(image.into());
        with_overlays(overlays: Overlays) => overlays = overlays;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum HostStyle {
    Fader,
    ListWith2Slots,
    ListWith3Slots,
}

impl HostStyle {
    pub(crate) const fn curie(self) -> &'static str {
        match self {
            Self::Fader => "dgcs:fader",
            Self::ListWith2Slots => "dgcs:listWith2Slots",
            Self::ListWith3Slots => "dgcs:listWith3Slots",
        }
    }

    #[must_use]
    pub const fn slots(self) -> u32 {
        match self {
            Self::Fader => 1,
            Self::ListWith2Slots => 2,
            Self::ListWith3Slots => 3,
        }
    }

    #[must_use]
    pub const fn kind(self) -> WidgetKind {
        match self {
            Self::Fader => WidgetKind::Knob,
            Self::ListWith2Slots | Self::ListWith3Slots => WidgetKind::List,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Parameter {
    pub(crate) symbol: String,
    pub(crate) pin: Option<u32>,
    look: Option<Look>,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
enum Look {
    Stock(HostStyle),
    Images(Box<Widget>),
}

impl Parameter {
    #[must_use]
    pub fn of(control: impl AsRef<Control>) -> Self {
        Self {
            symbol: control.as_ref().symbol().to_owned(),
            pin: None,
            look: None,
        }
    }

    getters! {
        const symbol -> &str = |it| it.symbol.as_str();

        /// A slot from 0 across pages, padding included, not a port index.
        const pin -> Option<u32> = |it| it.pin;

        const style -> Option<HostStyle> = |it| match &it.look {
            Some(Look::Stock(style)) => Some(*style),
            Some(Look::Images(_)) | None => None,
        };

        const widget -> Option<&Widget> = |it| match &it.look {
            Some(Look::Images(widget)) => Some(&**widget),
            Some(Look::Stock(_)) | None => None,
        };
    }

    setters! {
        with_pin(slot: u32) => pin = Some(slot);

        /// Replaces any images.
        with_style(style: HostStyle) => look = Some(Look::Stock(style));

        /// Replaces any style.
        with_widget(widget: Widget) => look = Some(Look::Images(Box::new(widget)));
    }

    #[must_use]
    pub const fn slots(&self) -> u32 {
        match &self.look {
            Some(Look::Stock(style)) => style.slots(),
            Some(Look::Images(_)) | None => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Button {
    Back,
    Close,
    More,
    Remove,
    Swap,
}

impl Button {
    pub const ALL: [Self; 5] = [
        Self::Back,
        Self::Close,
        Self::More,
        Self::Remove,
        Self::Swap,
    ];

    pub(crate) const fn curie(self) -> &'static str {
        match self {
            Self::Back => "dgcs:buttonBack",
            Self::Close => "dgcs:buttonClose",
            Self::More => "dgcs:buttonMore",
            Self::Remove => "dgcs:buttonRemove",
            Self::Swap => "dgcs:buttonSwap",
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Close => "close",
            Self::More => "more",
            Self::Remove => "remove",
            Self::Swap => "swap",
        }
    }

    #[must_use]
    pub const fn frame(self) -> (u32, u32) {
        match self {
            Self::Back | Self::Close => (85, 50),
            Self::More | Self::Remove | Self::Swap => (50, 50),
        }
    }

    #[must_use]
    pub const fn axis(self) -> Axis {
        let (width, height) = self.frame();

        if width <= height {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SceneControl {
    pub(crate) active_scene: Image,
    pub(crate) all_scenes: Image,
}

impl SceneControl {
    getters! {
        const active_scene -> &Image = |it| &it.active_scene;

        const all_scenes -> &Image = |it| &it.all_scenes;
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TopBar {
    pub(crate) background: Option<Image>,
    pub(crate) block_name: Option<Image>,
    pub(crate) buttons: BTreeMap<Button, String>,
    pub(crate) scene_control: Option<SceneControl>,
    pub(crate) templates_button: Option<Image>,
}

impl TopBar {
    getters! {
        const background -> Option<&Image> = |it| it.background.as_ref();

        const block_name -> Option<&Image> = |it| it.block_name.as_ref();

        const buttons -> &BTreeMap<Button, String> = |it| &it.buttons;

        const scene_control -> Option<&SceneControl> = |it| it.scene_control.as_ref();

        const templates_button -> Option<&Image> = |it| it.templates_button.as_ref();
    }

    setters! {
        with_background(image: impl Into<Image>) => background = Some(image.into());
        with_block_name(image: impl Into<Image>) => block_name = Some(image.into());
        with_scene_control(active_scene: impl Into<Image>, all_scenes: impl Into<Image>) =>
            scene_control = Some(SceneControl {
                active_scene: active_scene.into(),
                all_scenes: all_scenes.into(),
            });

        /// Needs an alignment and an offset: the host has no place of its own for it.
        with_templates_button(image: impl Into<Image>) => templates_button = Some(image.into());
    }

    #[must_use]
    pub fn with_button(mut self, button: Button, path: impl Into<String>) -> Self {
        self.buttons.insert(button, path.into());
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Pagination {
    Dots(Image),
    Button(Image),
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bypass {
    pub(crate) background: Option<Image>,
    pub(crate) background_scenes: Option<Image>,
    pub(crate) control: String,
    pub(crate) in_use: Option<String>,
}

impl Bypass {
    pub fn new(control: impl Into<String>) -> Self {
        Self {
            background: None,
            background_scenes: None,
            control: control.into(),
            in_use: None,
        }
    }

    getters! {
        const background -> Option<&Image> = |it| it.background.as_ref();

        /// While the bypass follows scenes.
        const background_scenes -> Option<&Image> = |it| it.background_scenes.as_ref();

        control -> &str = |it| &it.control;

        /// The host decides when.
        in_use -> Option<&str> = |it| it.in_use.as_deref();
    }

    setters! {
        with_background(image: impl Into<Image>) => background = Some(image.into());
        with_background_scenes(image: impl Into<Image>) => background_scenes = Some(image.into());
        with_in_use(path: impl Into<String>) => in_use = Some(path.into());
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BlockSettings {
    pub(crate) background: Option<Image>,
    pub(crate) about: Option<Image>,
    pub(crate) pagination: Option<Pagination>,
    pub(crate) top_bar: Option<TopBar>,
    pub(crate) bypass: Option<Bypass>,
    pub(crate) start_padding: u32,
    pub(crate) knob: Option<Widget>,
    pub(crate) list: Option<Widget>,
    pub(crate) toggle: Option<Widget>,
    pub(crate) meter: Option<Widget>,
    pub(crate) parameters: Vec<Parameter>,
}

impl BlockSettings {
    getters! {
        const background -> Option<&Image> = |it| it.background.as_ref();

        const about -> Option<&Image> = |it| it.about.as_ref();

        const pagination -> Option<&Pagination> = |it| it.pagination.as_ref();

        const top_bar -> Option<&TopBar> = |it| it.top_bar.as_ref();

        const bypass -> Option<&Bypass> = |it| it.bypass.as_ref();

        /// In slots, at most [`MAX_START_PADDING`](crate::host::MAX_START_PADDING).
        const start_padding -> u32 = |it| it.start_padding;

        const knob -> Option<&Widget> = |it| it.knob.as_ref();

        const list -> Option<&Widget> = |it| it.list.as_ref();

        const toggle -> Option<&Widget> = |it| it.toggle.as_ref();

        const meter -> Option<&Widget> = |it| it.meter.as_ref();

        const parameters -> &[Parameter] = |it| it.parameters.as_slice();
    }

    setters! {
        with_background(image: impl Into<Image>) => background = Some(image.into());
        with_about(image: impl Into<Image>) => about = Some(image.into());
        with_pagination(pagination: Pagination) => pagination = Some(pagination);
        with_top_bar(top_bar: TopBar) => top_bar = Some(top_bar);
        with_bypass(bypass: Bypass) => bypass = Some(bypass);

        with_start_padding(slots: u32) => start_padding = slots;

        with_knob(widget: Widget) => knob = Some(widget);
        with_list(widget: Widget) => list = Some(widget);
        with_toggle(widget: Widget) => toggle = Some(widget);
        with_meter(widget: Widget) => meter = Some(widget);
    }

    /// Replaces an earlier parameter of the same control. One with neither a pin nor a look only
    /// removes it.
    #[must_use]
    pub fn with_parameter(mut self, parameter: Parameter) -> Self {
        let earlier = self
            .parameters
            .iter()
            .position(|it| it.symbol == parameter.symbol);

        match (earlier, parameter.pin.is_some() || parameter.look.is_some()) {
            (Some(index), true) => self.parameters[index] = parameter,
            (Some(index), false) => {
                self.parameters.remove(index);
            }
            (None, true) => self.parameters.push(parameter),
            (None, false) => {}
        }

        self
    }

    /// The background of the default widget, which a stock widget keeps.
    #[must_use]
    pub fn stock_background(&self, control: impl AsRef<Control>) -> Option<&Image> {
        let control = control.as_ref();
        let kind = self
            .parameter_of(control)
            .and_then(Parameter::style)
            .map_or_else(|| control.widget(), HostStyle::kind);

        self.default_widget(kind)?.background.as_ref()
    }

    pub(crate) fn defaults(&self) -> impl Iterator<Item = (WidgetKind, &Widget)> {
        [
            WidgetKind::Knob,
            WidgetKind::List,
            WidgetKind::Toggle,
            WidgetKind::Meter,
        ]
        .into_iter()
        .filter_map(|kind| Some((kind, self.default_widget(kind)?)))
    }

    const fn default_widget(&self, kind: WidgetKind) -> Option<&Widget> {
        match kind {
            WidgetKind::Knob => self.knob.as_ref(),
            WidgetKind::List => self.list.as_ref(),
            WidgetKind::Toggle => self.toggle.as_ref(),
            WidgetKind::Meter => self.meter.as_ref(),
        }
    }

    fn parameter_index(&self, control: &Control) -> Option<usize> {
        self.parameters
            .iter()
            .position(|it| it.symbol == control.symbol())
    }

    #[must_use]
    pub fn parameter_of(&self, control: impl AsRef<Control>) -> Option<&Parameter> {
        Some(&self.parameters[self.parameter_index(control.as_ref())?])
    }

    pub(crate) fn sourced_widget_of(&self, control: &Control) -> Option<(WidgetSource, &Widget)> {
        let (source, widget) = self.parameter_index(control).map_or_else(
            || {
                let kind = control.widget();

                (WidgetSource::Default(kind), self.default_widget(kind))
            },
            |index| {
                (
                    WidgetSource::Parameter(index),
                    self.parameters[index].widget(),
                )
            },
        );

        widget.map(|it| (source, it))
    }

    /// `None` for a stock widget, as for a [`Parameter`] without images.
    #[must_use]
    pub fn widget_of(&self, control: impl AsRef<Control>) -> Option<&Widget> {
        self.sourced_widget_of(control.as_ref())
            .map(|(_, widget)| widget)
    }

    pub(crate) fn sourced_widgets(&self) -> impl Iterator<Item = (WidgetSource, &Widget)> {
        self.defaults()
            .map(|(kind, widget)| (WidgetSource::Default(kind), widget))
            .chain(
                self.parameters
                    .iter()
                    .enumerate()
                    .filter_map(|(index, it)| Some((WidgetSource::Parameter(index), it.widget()?))),
            )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WidgetSource {
    Default(WidgetKind),
    Parameter(usize),
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Styling {
    pub(crate) icons: Option<Icons>,
    pub(crate) block_image: Option<BlockImage>,
    pub(crate) block_settings: Option<BlockSettings>,
}

impl Styling {
    getters! {
        /// Written to the main Turtle file of the plugin, not to `styling.ttl`.
        const icons -> Option<&Icons> = |it| it.icons.as_ref();

        const block_image -> Option<&BlockImage> = |it| it.block_image.as_ref();

        const block_settings -> Option<&BlockSettings> = |it| it.block_settings.as_ref();
    }

    setters! {
        with_icons(icons: Icons) => icons = Some(icons);
        with_block_image(block_image: BlockImage) => block_image = Some(block_image);
        with_block_settings(settings: BlockSettings) => block_settings = Some(settings);
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crabgram::Controls;
    use rstest::rstest;

    use super::{BlockImage, BlockSettings, HostStyle, Parameter};
    use crate::{Frame, Sprite};

    #[derive(Controls)]
    struct Params {
        rate: f32,
        depth: f32,
        #[control(output)]
        level: f32,
    }

    #[rstest]
    fn a_parameter_of_a_field_and_of_its_control_are_the_same() {
        assert_eq!(
            Parameter::of(Params::RATE),
            Parameter::of(Params::CONTROLS[0])
        );
        assert_eq!(Parameter::of(Params::RATE).symbol, "rate");
    }

    #[rstest]
    fn a_parameter_is_found_by_its_control() {
        let settings = BlockSettings::default()
            .with_parameter(Parameter::of(Params::DEPTH).with_style(HostStyle::Fader))
            .with_parameter(Parameter::of(Params::RATE));

        assert!(settings.parameter_of(Params::DEPTH).is_some());
        assert!(settings.parameter_of(Params::RATE).is_none());
        assert!(settings.parameter_of(Params::CONTROLS[2]).is_none());
    }

    #[rstest]
    fn a_later_parameter_of_a_symbol_replaces_the_earlier_one_in_place() {
        let settings = BlockSettings::default()
            .with_parameter(Parameter::of(Params::RATE).with_pin(1))
            .with_parameter(Parameter::of(Params::DEPTH).with_pin(2))
            .with_parameter(Parameter::of(Params::RATE).with_pin(3));

        assert_eq!(
            settings.parameters(),
            [
                Parameter::of(Params::RATE).with_pin(3),
                Parameter::of(Params::DEPTH).with_pin(2),
            ]
        );
    }

    #[rstest]
    fn a_parameter_without_a_pin_or_a_look_removes_the_earlier_one() {
        let settings = BlockSettings::default()
            .with_parameter(Parameter::of(Params::RATE).with_pin(1))
            .with_parameter(Parameter::of(Params::DEPTH).with_style(HostStyle::Fader))
            .with_parameter(Parameter::of(Params::RATE));

        assert_eq!(
            settings.parameters(),
            [Parameter::of(Params::DEPTH).with_style(HostStyle::Fader)]
        );
    }

    #[rstest]
    fn the_sprites_of_a_block_image_are_its_bypass_and_its_animations() {
        let sprite = |path: &str| Sprite::new(path, Frame::horizontal(NonZeroU32::MIN));
        let block = BlockImage::new("asset/block.png")
            .with_bypass(sprite("asset/bypass.png"))
            .with_animation(Params::LEVEL, sprite("asset/level.png"));

        assert_eq!(
            block.sprites().map(Sprite::path).collect::<Vec<_>>(),
            ["asset/bypass.png", "asset/level.png"]
        );
    }

    #[rstest]
    fn a_block_image_draws_a_control_by_its_symbol() {
        let block = BlockImage::new("asset/block.png").with_animation(
            Params::LEVEL,
            Sprite::new(
                "asset/level.png",
                Frame::horizontal(NonZeroU32::new(40).unwrap()),
            )
            .with_position(1, 2),
        );

        assert_eq!(block.animations[0].symbol, "level");
    }
}
