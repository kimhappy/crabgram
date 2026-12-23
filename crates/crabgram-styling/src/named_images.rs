//! Every image a styling names, with the framing it must fit.

use core::iter;
use std::collections::{BTreeMap, BTreeSet};

use crabgram::Control;

use crate::{
    Animation, Axis, BlockImage, BlockSettings, Bypass, Frame, FrameCount, FrameSize, Framing,
    Image, Pagination, Styling, TopBar, Widget, host, model::WidgetSource,
};

type Framed<'a> = (&'a str, Framing);

const BLOCK: (u32, u32) = (host::BLOCK_IMAGE, host::BLOCK_IMAGE);

fn framed(framing: Framing) -> impl for<'a> Fn(&'a Image) -> Framed<'a> {
    move |image| (image.path.as_str(), framing)
}

fn block_framings<'a>(
    block: &'a BlockImage,
    controls: &[Control],
) -> impl Iterator<Item = Framed<'a>> {
    let sprites = block.animations.iter().map(|Animation { symbol, sprite }| {
        let frames = controls
            .iter()
            .find(|it| it.symbol() == symbol)
            .and_then(Control::value_count);
        (
            sprite.path.as_str(),
            Framing::Strip {
                frame: FrameSize::Along(sprite.frame),
                frames: frames.map_or(FrameCount::Any, FrameCount::Exactly),
            },
        )
    });

    let block_image = Framing::Strip {
        frame: FrameSize::Fixed(BLOCK),
        frames: FrameCount::AtMost(2),
    };

    iter::once((block.path.as_str(), block_image))
        .chain(
            block
                .bypass
                .iter()
                .map(|bypass| (bypass.path.as_str(), Framing::switch(bypass.frame))),
        )
        .chain(sprites)
}

fn top_bar_framings(bar: &TopBar) -> impl Iterator<Item = Framed<'_>> {
    let images = [
        bar.background
            .as_ref()
            .map(framed(Framing::image(host::TOP_BAR))),
        bar.block_name
            .as_ref()
            .map(framed(Framing::image(host::BLOCK_NAME))),
    ]
    .into_iter()
    .flatten();
    let buttons = bar
        .buttons
        .iter()
        .map(|(button, path)| (path.as_str(), button.framing()));
    let scenes = bar
        .scene_control
        .iter()
        .flat_map(|scenes| [&scenes.active_scene, &scenes.all_scenes])
        .map(|image| (image.path.as_str(), Framing::image(host::SCENE_CONTROL)));
    let templates = bar
        .templates_button
        .as_ref()
        .map(framed(Framing::switch(Frame {
            axis: Axis::Vertical,
            size: host::TEMPLATES_BUTTON,
        })));

    images.chain(buttons).chain(scenes).chain(templates)
}

fn bypass_framings(bypass: &Bypass) -> impl Iterator<Item = Framed<'_>> {
    [
        bypass
            .background
            .as_ref()
            .map(framed(Framing::image(host::BYPASS))),
        bypass
            .background_scenes
            .as_ref()
            .map(framed(Framing::image(host::BYPASS))),
        Some(bypass.switch_framing()),
        bypass
            .in_use
            .as_deref()
            .map(|path| (path, Framing::image(host::BYPASS))),
    ]
    .into_iter()
    .flatten()
}

/// The source of the widget each visible control shows, with the control's value count.
fn shown(settings: &BlockSettings, controls: &[Control]) -> Vec<(WidgetSource, Option<u32>)> {
    controls
        .iter()
        .filter(|control| !control.is_hidden())
        .filter_map(|control| {
            let (source, _) = settings.sourced_widget_of(control)?;

            Some((source, control.value_count()))
        })
        .collect()
}

/// Value counts of the visible controls showing the widget of `source`, or any count when none
/// does.
fn frame_counts(
    source: WidgetSource,
    shown: &[(WidgetSource, Option<u32>)],
) -> BTreeSet<Option<u32>> {
    let counts: BTreeSet<_> = shown
        .iter()
        .filter(|(it, _)| *it == source)
        .map(|(_, count)| *count)
        .collect();

    if counts.is_empty() {
        BTreeSet::from([None])
    } else {
        counts
    }
}

/// Lists the control image once per value count of the controls showing `widget`, from `source`.
fn widget_framings<'a>(
    source: WidgetSource,
    widget: &'a Widget,
    shown: &[(WidgetSource, Option<u32>)],
) -> impl Iterator<Item = Framed<'a>> + use<'a> {
    let backgrounds = [&widget.background, &widget.background_scenes]
        .into_iter()
        .filter_map(Option::as_ref)
        .map(framed(Framing::image(host::WIDGET)));
    let control = frame_counts(source, shown).into_iter().map(|count| {
        (
            widget.control.path.as_str(),
            Framing::control(FrameCount::of(count)),
        )
    });
    let overlays = widget
        .overlays
        .paths()
        .map(|(_, path)| (path, Framing::image(host::WIDGET)));

    backgrounds.chain(control).chain(overlays)
}

fn settings_framings<'a, 'c>(
    settings: &'a BlockSettings,
    controls: &'c [Control],
) -> impl Iterator<Item = Framed<'a>> + use<'a, 'c> {
    let pages = settings.pages(controls);
    let screen = [
        settings
            .background
            .as_ref()
            .map(framed(Framing::pages(pages))),
        settings
            .about
            .as_ref()
            .map(framed(Framing::image(host::ABOUT))),
        settings
            .pagination
            .as_ref()
            .map(|pagination| match pagination {
                Pagination::Dots(image) => (image.path.as_str(), Framing::row(pages)),
                Pagination::Button(image) => (image.path.as_str(), Framing::along_long_side(pages)),
            }),
    ]
    .into_iter()
    .flatten();
    let bar = settings.top_bar.iter().flat_map(top_bar_framings);
    let bypass = settings.bypass.iter().flat_map(bypass_framings);
    let shown = shown(settings, controls);
    let widgets = settings
        .sourced_widgets()
        .flat_map(move |(source, widget)| widget_framings(source, widget, &shown));

    screen.chain(bar).chain(bypass).chain(widgets)
}

impl Styling {
    /// Every named image in naming order, repeats included.
    #[must_use]
    pub(crate) fn framings(&self, controls: &[Control]) -> Vec<(&str, Framing)> {
        let icons = self
            .icons
            .iter()
            .flat_map(|it| [it.off.as_str(), it.on.as_str()])
            .map(|path| (path, Framing::image(BLOCK)));
        let block = self
            .block_image
            .iter()
            .flat_map(|block| block_framings(block, controls));
        let settings = self
            .block_settings
            .iter()
            .flat_map(|settings| settings_framings(settings, controls));

        icons.chain(block).chain(settings).collect()
    }

    /// Every named image once, with the framings it must fit in naming order, none twice.
    ///
    /// ```
    /// use crabgram::Controls;
    /// use crabgram_styling::{BlockSettings, FrameCount, Framing, Parameter, Styling, Widget};
    ///
    /// #[derive(Controls)]
    /// struct Params {
    ///     gain: f32,
    ///     level: f32,
    /// }
    ///
    /// let knob = || Widget::new("asset/knob.png");
    /// let styling = Styling::default().with_block_settings(
    ///     BlockSettings::default()
    ///         .with_knob(knob())
    ///         .with_parameter(Parameter::of(Params::LEVEL).with_widget(knob())),
    /// );
    ///
    /// assert_eq!(
    ///     styling.images(Params::CONTROLS),
    ///     [(
    ///         "asset/knob.png",
    ///         vec![Framing::control(FrameCount::AtLeast(2))]
    ///     )]
    ///     .into()
    /// );
    /// ```
    #[must_use]
    pub fn images(&self, controls: &[Control]) -> BTreeMap<&str, Vec<Framing>> {
        self.framings(controls)
            .into_iter()
            .fold(BTreeMap::new(), |mut images, (path, framing)| {
                let framings: &mut Vec<_> = images.entry(path).or_default();

                if !framings.contains(&framing) {
                    framings.push(framing);
                }

                images
            })
    }
}

#[cfg(test)]
mod tests {
    use crabgram::Controls;
    use rstest::rstest;

    use crate::{BlockSettings, FrameCount, Framing, Pagination, Parameter, Styling, Widget, host};

    #[rstest]
    fn a_hidden_control_puts_no_frame_count_on_its_widget() {
        #[derive(Controls)]
        struct Params {
            gain: f32,
            #[control(hidden, min = 0, max = 4)]
            steps: u32,
        }

        let styling = Styling {
            block_settings: Some(BlockSettings::default().with_knob(Widget::new("asset/knob.png"))),
            ..Styling::default()
        };

        assert_eq!(
            styling.framings(Params::CONTROLS),
            [("asset/knob.png", Framing::control(FrameCount::AtLeast(2)))]
        );
    }

    #[rstest]
    fn the_images_group_the_framings_of_a_path_without_repeats() {
        #[derive(Controls)]
        struct Params {
            gain: f32,
            #[control(min = 0, max = 4)]
            steps: u32,
        }

        let knob = || Widget::new("asset/knob.png");
        let styling = Styling::default().with_block_settings(
            BlockSettings::default()
                .with_pagination(Pagination::Dots("asset/dots.png".into()))
                .with_knob(knob())
                .with_parameter(Parameter::of(Params::STEPS).with_widget(knob())),
        );
        let steps = Framing::control(FrameCount::Exactly(5));

        assert_eq!(
            styling.images(Params::CONTROLS),
            [
                ("asset/dots.png", vec![Framing::row(1)]),
                (
                    "asset/knob.png",
                    vec![Framing::control(FrameCount::AtLeast(2)), steps]
                ),
            ]
            .into()
        );
    }

    #[rstest]
    fn a_widget_lists_its_image_once_per_number_of_values() {
        #[derive(Controls)]
        struct Params {
            gain: f32,
            level: f32,
            #[control(min = 0, max = 4)]
            steps: u32,
        }

        let styling = Styling {
            block_settings: Some(BlockSettings::default().with_knob(Widget::new("asset/knob.png"))),
            ..Styling::default()
        };

        assert_eq!(
            styling.framings(Params::CONTROLS),
            [
                ("asset/knob.png", Framing::control(FrameCount::AtLeast(2))),
                ("asset/knob.png", Framing::control(FrameCount::Exactly(5))),
            ]
        );
    }

    #[rstest]
    fn the_overlays_are_widget_sized() {
        let overlays = crate::Overlays::default()
            .with_blocked("asset/blocked.png")
            .with_inactive("asset/inactive.png")
            .with_in_use("asset/in-use.png")
            .with_unavailable("asset/unavailable.png");
        let styling = Styling {
            block_settings: Some(
                BlockSettings::default()
                    .with_knob(Widget::new("asset/knob.png").with_overlays(overlays)),
            ),
            ..Styling::default()
        };
        let framings = styling.framings(&[]);

        assert_eq!(
            framings[1..],
            [
                ("asset/blocked.png", Framing::image(host::WIDGET)),
                ("asset/inactive.png", Framing::image(host::WIDGET)),
                ("asset/in-use.png", Framing::image(host::WIDGET)),
                ("asset/unavailable.png", Framing::image(host::WIDGET)),
            ]
        );
    }

    #[rstest]
    #[case::as_wide_as_wanted((151, 100), true)]
    #[case::wide((300, 100), true)]
    #[case::one_frame((151, 50), false)]
    #[case::side_by_side((302, 50), false)]
    fn a_templates_button_is_two_frames_one_above_the_other(
        #[case] size: (u32, u32),
        #[case] admitted: bool,
    ) {
        let styling =
            Styling::default().with_block_settings(BlockSettings::default().with_top_bar(
                crate::TopBar::default().with_templates_button("asset/templates.png"),
            ));
        let framings = styling.framings(&[]);
        let [("asset/templates.png", framing)] = framings[..] else {
            panic!("{framings:?}");
        };

        assert_eq!(framing.admits(size), admitted);
    }

    #[rstest]
    fn the_overlay_of_the_bypass_is_as_big_as_the_switch() {
        let styling =
            Styling::default().with_block_settings(BlockSettings::default().with_bypass(
                crate::Bypass::new("asset/bypass.png").with_in_use("asset/in-use.png"),
            ));

        assert_eq!(
            styling.framings(&[]).last(),
            Some(&("asset/in-use.png", Framing::image(host::BYPASS)))
        );
    }
}
