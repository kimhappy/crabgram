//! Writing Turtle: [`Styling::turtle`] writes `styling.ttl`, [`FILE`].
//!
//! The hidden items write any Turtle; `crabgram-build` writes the plugin description with them.

mod syntax;

use core::iter;

use crabgram::WidgetKind;

#[doc(hidden)]
pub use self::syntax::{Entry, Prefix, Term, entry, nonempty, prefixes, statement};
use crate::{
    Animation, Axis, BlockImage, BlockSettings, Bypass, Frame, Image, Pagination, Parameter,
    Sprite, Styling, TopBar, Widget, host,
};

const fn default_widget_predicate(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Knob => "dgcs:knob",
        WidgetKind::List => "dgcs:list",
        WidgetKind::Toggle => "dgcs:toggle",
        WidgetKind::Meter => "dgcs:meter",
    }
}

/// The file [`Styling::turtle`] is written to, listed in `manifest.ttl`.
pub const FILE: &str = "styling.ttl";

fn image(image: &Image) -> Term {
    let nonzero = |offset: i32| (offset != 0).then_some(offset);
    let (x, y) = image.offset;

    Term::node(
        &["dgcs:Image"],
        iter::once(("dgcs:path", Term::Iri(image.path.clone())))
            .chain(entry("dgcs:alignment", image.alignment, |it| {
                Term::Name(it.curie())
            }))
            .chain(entry("dgcs:offsetX", nonzero(x), |it| {
                Term::Integer(it.into())
            }))
            .chain(entry("dgcs:offsetY", nonzero(y), |it| {
                Term::Integer(it.into())
            })),
    )
}

fn images<'a>(
    images: impl IntoIterator<Item = (&'static str, &'a Option<Image>)>,
) -> impl Iterator<Item = Entry> {
    images
        .into_iter()
        .filter_map(|(predicate, it)| entry(predicate, it.as_ref(), image))
}

fn overlay(path: &str) -> Term {
    Term::node(
        &["dgcs:Overlay"],
        [("dgcs:path", Term::Iri(path.to_owned()))],
    )
}

fn frame(frame: Frame) -> Entry {
    let predicate = match frame.axis {
        Axis::Horizontal => "dgcs:width",
        Axis::Vertical => "dgcs:height",
    };

    (predicate, Term::Integer(frame.size.into()))
}

fn sprite(sprite: &Sprite) -> [Entry; 4] {
    [
        ("dgcs:path", Term::Iri(sprite.path.clone())),
        ("dgcs:x", Term::Integer(sprite.position.0.into())),
        ("dgcs:y", Term::Integer(sprite.position.1.into())),
        frame(sprite.frame),
    ]
}

fn widget(widget: &Widget) -> impl Iterator<Item = Entry> + '_ {
    images([
        ("dgcs:background", &widget.background),
        ("dgcs:backgroundScenes", &widget.background_scenes),
    ])
    .chain([("dgcs:control", image(&widget.control))])
    .chain(
        widget
            .overlays
            .paths()
            .map(|(predicate, path)| (predicate, overlay(path))),
    )
}

fn parameter(parameter: &Parameter) -> Term {
    Term::node(
        &["dgcs:BlockSettingsParameterWidget"],
        iter::once(("lv2:symbol", Term::Literal(parameter.symbol.clone())))
            .chain(entry("lv2:index", parameter.pin, |it| {
                Term::Integer(it.into())
            }))
            .chain(entry("dgcs:style", parameter.style(), |it| {
                Term::Name(it.curie())
            }))
            .chain(parameter.widget().into_iter().flat_map(widget)),
    )
}

/// The top bar, with the pagination button when there is one.
fn top_bar(bar: Option<&TopBar>, button: Option<&Image>) -> Option<Term> {
    let block_name = entry(
        "dgcs:topBarBlockName",
        bar.and_then(|it| it.block_name.as_ref()),
        |it| {
            Term::node(
                &["dgcs:BlockSettingsTopBarBlockName"],
                [("dgcs:background", image(it))],
            )
        },
    );
    let buttons = entry(
        "dgcs:topBarButtons",
        bar.map(|it| &it.buttons).filter(|it| !it.is_empty()),
        |buttons| {
            Term::node(
                &["dgcs:BlockSettingsTopBarButtons"],
                buttons
                    .iter()
                    .map(|(button, path)| (button.curie(), Term::Iri(path.clone()))),
            )
        },
    );
    let scene_control = entry(
        "dgcs:topBarSceneControl",
        bar.and_then(|it| it.scene_control.as_ref()),
        |it| {
            Term::node(
                &["dgcs:BlockSettingsTopBarSceneControl"],
                [
                    ("dgcs:sceneControlActiveScene", image(&it.active_scene)),
                    ("dgcs:sceneControlAllScenes", image(&it.all_scenes)),
                ],
            )
        },
    );

    (bar.is_some() || button.is_some()).then(|| {
        Term::node(
            &["dgcs:BlockSettingsTopBar"],
            entry(
                "dgcs:background",
                bar.and_then(|it| it.background.as_ref()),
                image,
            )
            .into_iter()
            .chain(block_name)
            .chain(buttons)
            .chain(scene_control)
            .chain(entry(
                "dgcs:templatesButton",
                bar.and_then(|it| it.templates_button.as_ref()),
                image,
            ))
            .chain(entry("dgcs:paginationButton", button, image)),
        )
    })
}

fn bypass(bypass: &Bypass) -> Term {
    let control = Term::node(
        &["dgcs:BlockSettingsBypassControlImage"],
        [
            ("dgcs:path", Term::Iri(bypass.control.clone())),
            frame(Frame {
                axis: Axis::Horizontal,
                size: host::BYPASS.0,
            }),
        ],
    );

    Term::node(
        &["dgcs:BlockSettingsBypass"],
        images([
            ("dgcs:background", &bypass.background),
            ("dgcs:backgroundScenes", &bypass.background_scenes),
        ])
        .chain([("dgcs:control", control)])
        .chain(entry("dgcs:inUse", bypass.in_use.as_deref(), overlay)),
    )
}

fn block_settings(settings: &BlockSettings) -> Term {
    let padding = (settings.start_padding > 0).then_some(settings.start_padding);
    let defaults = settings.defaults().map(|(kind, it)| {
        (
            default_widget_predicate(kind),
            Term::node(&["dgcs:BlockSettingsDefaultWidget"], widget(it)),
        )
    });
    let (dots, button) = match &settings.pagination {
        Some(Pagination::Dots(image)) => (Some(image), None),
        Some(Pagination::Button(image)) => (None, Some(image)),
        None => (None, None),
    };
    let styled: Vec<Term> = settings.parameters.iter().map(parameter).collect();

    Term::node(
        &["dgcs:BlockSettings"],
        images([
            ("dgcs:about", &settings.about),
            ("dgcs:background", &settings.background),
        ])
        .chain(entry("dgcs:paginationDots", dots, image))
        .chain(top_bar(settings.top_bar.as_ref(), button).map(|it| ("dgcs:topBar", it)))
        .chain(entry("dgcs:bypass", settings.bypass.as_ref(), bypass))
        .chain(entry("dgcs:parameterStartPadding", padding, |it| {
            Term::Integer(it.into())
        }))
        .chain(defaults)
        .chain(entry("dgcs:parameters", nonempty(styled), Term::List)),
    )
}

fn block_image(block: &BlockImage) -> Term {
    let bypass = entry("dgcs:bypass", block.bypass.as_ref(), |it| {
        Term::node(&["dgcs:BlockImageBypass"], sprite(it))
    });
    let animations = block
        .animations
        .iter()
        .map(|Animation { symbol, sprite: it }| {
            Term::node(
                &["dgcs:BlockImageParameter"],
                iter::once(("lv2:symbol", Term::Literal(symbol.clone()))).chain(sprite(it)),
            )
        })
        .collect();

    Term::node(
        &["dgcs:BlockImage"],
        iter::once(("dgcs:path", Term::Iri(block.path.clone())))
            .chain(bypass)
            .chain(entry("dgcs:parameters", nonempty(animations), Term::List)),
    )
}

impl Styling {
    /// The `dgcs:` styling of plugin `uri` for [`FILE`], or `None` without a block image or block
    /// settings.
    ///
    /// [`Icons`](crate::Icons) go in the main Turtle file and are left out.
    ///
    /// ```
    /// use crabgram_styling::{Alignment, BlockSettings, Image, Pagination, Styling};
    ///
    /// let styling = Styling::default().with_block_settings(
    ///     BlockSettings::default().with_pagination(Pagination::Dots(
    ///         Image::new("asset/dots.png")
    ///             .with_alignment(Alignment::BottomMid)
    ///             .with_offset(0, -4),
    ///     )),
    /// );
    ///
    /// assert!(
    ///     styling
    ///         .turtle("urn:example:gain")
    ///         .unwrap()
    ///         .contains("dgcs:offsetY -4 ;")
    /// );
    /// assert_eq!(Styling::default().turtle("urn:example:gain"), None);
    /// ```
    #[must_use]
    pub fn turtle(&self, uri: &str) -> Option<String> {
        (self.block_image.is_some() || self.block_settings.is_some())
            .then(|| self.write_turtle(uri))
    }

    fn write_turtle(&self, uri: &str) -> String {
        let properties = [
            entry("dgcs:blockImage", self.block_image.as_ref(), block_image),
            entry(
                "dgcs:blockSettings",
                self.block_settings.as_ref(),
                block_settings,
            ),
        ]
        .into_iter()
        .flatten();

        format!(
            "{}\n{}",
            prefixes(&[Prefix::DGCS, Prefix::LV2]),
            statement(uri, properties)
        )
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crabgram::{Choice, Controls, WidgetKind};
    use rstest::rstest;

    use super::default_widget_predicate;
    use crate::{
        Alignment, BlockImage, BlockSettings, Button, Bypass, Frame, HostStyle, Image, Overlays,
        Pagination, Parameter, Sprite, Styling, TopBar, Widget,
    };

    fn size(size: u32) -> NonZeroU32 {
        NonZeroU32::new(size).unwrap()
    }

    #[derive(Choice)]
    enum Shape {
        Sine,
        Square,
    }

    #[derive(Controls)]
    struct Params {
        sync: bool,
        rate: f32,
        wave: Shape,
        #[control(output)]
        lfo: f32,
    }

    #[rstest]
    fn a_default_widget_predicate_names_the_widget(
        #[values(
            WidgetKind::Knob,
            WidgetKind::List,
            WidgetKind::Toggle,
            WidgetKind::Meter
        )]
        kind: WidgetKind,
    ) {
        assert_eq!(
            default_widget_predicate(kind),
            format!("dgcs:{}", kind.name())
        );
    }

    #[rstest]
    fn a_parameter_that_says_nothing_is_left_out() {
        let styling = Styling {
            block_settings: Some(
                BlockSettings::default()
                    .with_parameter(Parameter::of(Params::SYNC))
                    .with_parameter(Parameter::of(Params::RATE).with_pin(2)),
            ),
            ..Styling::default()
        };
        let written = styling
            .turtle("urn:example:x")
            .expect("block settings make a styling file");

        assert!(!written.contains("\"sync\""));
        assert!(written.contains("\"rate\""));
    }

    #[rstest]
    fn a_style_set_after_images_writes_no_image() {
        let styling = Styling::default().with_block_settings(
            BlockSettings::default().with_parameter(
                Parameter::of(Params::WAVE)
                    .with_widget(
                        Widget::new("asset/wave.png")
                            .with_overlays(Overlays::default().with_blocked("asset/blocked.png")),
                    )
                    .with_style(HostStyle::ListWith2Slots),
            ),
        );
        let written = styling.turtle("urn:example:x").unwrap();

        assert!(written.contains("dgcs:style dgcs:listWith2Slots"));
        assert!(!written.contains("dgcs:blocked"));
        assert!(!written.contains("dgcs:control"));
    }

    #[rstest]
    fn a_pagination_button_goes_in_the_top_bar() {
        let styling = Styling::default().with_block_settings(
            BlockSettings::default().with_pagination(Pagination::Button("asset/pages.png".into())),
        );
        let written = styling.turtle("urn:example:x").unwrap();

        assert!(written.ends_with(
            "        dgcs:topBar [\n            a dgcs:BlockSettingsTopBar ;\n            \
             dgcs:paginationButton [\n                a dgcs:Image ;\n                dgcs:path \
             <asset/pages.png> ;\n            ] ;\n        ] ;\n    ] .\n"
        ));
        assert!(!written.contains("dgcs:paginationDots"));
    }

    #[rstest]
    fn a_templates_button_goes_in_the_top_bar_itself() {
        let styling = Styling::default().with_block_settings(
            BlockSettings::default().with_top_bar(
                TopBar::default().with_templates_button(
                    Image::new("asset/templates.png")
                        .with_alignment(Alignment::LeftMid)
                        .with_offset(425, 0),
                ),
            ),
        );

        assert!(styling.turtle("urn:example:x").unwrap().ends_with(
            "        dgcs:topBar [
            a dgcs:BlockSettingsTopBar ;
            dgcs:templatesButton [
                a dgcs:Image ;
                dgcs:path <asset/templates.png> ;
                dgcs:alignment dgcs:alignLeftMid ;
                dgcs:offsetX 425 ;
            ] ;
        ] ;
    ] .\n"
        ));
    }

    #[rstest]
    fn an_overlay_in_use_goes_on_the_widget_and_on_the_bypass() {
        let styling = Styling::default().with_block_settings(
            BlockSettings::default()
                .with_bypass(Bypass::new("asset/bypass.png").with_in_use("asset/bypass-in-use.png"))
                .with_knob(
                    Widget::new("asset/knob.png").with_overlays(
                        Overlays::default()
                            .with_in_use("asset/in-use.png")
                            .with_unavailable("asset/unavailable.png"),
                    ),
                ),
        );
        let written = styling.turtle("urn:example:x").unwrap();

        assert!(
            [
                ("inUse", "bypass-in-use"),
                ("inUse", "in-use"),
                ("unavailable", "unavailable"),
            ]
            .into_iter()
            .all(|(predicate, name)| written.contains(&format!(
                "            dgcs:{predicate} [
                a dgcs:Overlay ;
                dgcs:path <asset/{name}.png> ;
            ] ;"
            ))),
            "{written}"
        );
    }

    #[rstest]
    fn the_whole_styling_nests_every_node() {
        let styling = Styling {
            icons: None,
            block_image: Some(
                BlockImage::new("asset/block.png")
                    .with_bypass(
                        Sprite::new("asset/block-bypass.png", Frame::horizontal(size(30)))
                            .with_position(158, 12),
                    )
                    .with_animation(
                        Params::LFO,
                        Sprite::new("asset/block-lfo.png", Frame::horizontal(size(60)))
                            .with_position(70, 50),
                    ),
            ),
            block_settings: Some(
                BlockSettings::default()
                    .with_about("asset/about.png")
                    .with_background("asset/background.png")
                    .with_pagination(Pagination::Dots(
                        Image::new("asset/dots.png").with_alignment(Alignment::BottomMid),
                    ))
                    .with_top_bar(
                        TopBar::default()
                            .with_background("asset/top-bar.png")
                            .with_block_name("asset/block-name.png")
                            .with_button(Button::Close, "asset/close.png")
                            .with_scene_control("asset/active.png", "asset/all.png"),
                    )
                    .with_bypass(Bypass::new("asset/bypass.png"))
                    .with_start_padding(1)
                    .with_knob(
                        Widget::new("asset/knob.png")
                            .with_background("asset/panel.png")
                            .with_overlays(Overlays {
                                blocked: Some("asset/blocked.png".into()),
                                ..Overlays::default()
                            }),
                    )
                    .with_parameter(
                        Parameter::of(Params::WAVE)
                            .with_pin(2)
                            .with_style(HostStyle::ListWith2Slots),
                    ),
            ),
        };

        assert_eq!(styling.turtle("urn:example:lfo").unwrap(), GOLDEN);
    }

    const GOLDEN: &str = r#"@prefix dgcs: <http://www.darkglass.com/lv2/ns/lv2ext/custom-styling#> .
@prefix lv2:  <http://lv2plug.in/ns/lv2core#> .

<urn:example:lfo>
    dgcs:blockImage [
        a dgcs:BlockImage ;
        dgcs:path <asset/block.png> ;
        dgcs:bypass [
            a dgcs:BlockImageBypass ;
            dgcs:path <asset/block-bypass.png> ;
            dgcs:x 158 ;
            dgcs:y 12 ;
            dgcs:width 30 ;
        ] ;
        dgcs:parameters [
            a dgcs:BlockImageParameter ;
            lv2:symbol "lfo" ;
            dgcs:path <asset/block-lfo.png> ;
            dgcs:x 70 ;
            dgcs:y 50 ;
            dgcs:width 60 ;
        ] ;
    ] ;
    dgcs:blockSettings [
        a dgcs:BlockSettings ;
        dgcs:about [
            a dgcs:Image ;
            dgcs:path <asset/about.png> ;
        ] ;
        dgcs:background [
            a dgcs:Image ;
            dgcs:path <asset/background.png> ;
        ] ;
        dgcs:paginationDots [
            a dgcs:Image ;
            dgcs:path <asset/dots.png> ;
            dgcs:alignment dgcs:alignBottomMid ;
        ] ;
        dgcs:topBar [
            a dgcs:BlockSettingsTopBar ;
            dgcs:background [
                a dgcs:Image ;
                dgcs:path <asset/top-bar.png> ;
            ] ;
            dgcs:topBarBlockName [
                a dgcs:BlockSettingsTopBarBlockName ;
                dgcs:background [
                    a dgcs:Image ;
                    dgcs:path <asset/block-name.png> ;
                ] ;
            ] ;
            dgcs:topBarButtons [
                a dgcs:BlockSettingsTopBarButtons ;
                dgcs:buttonClose <asset/close.png> ;
            ] ;
            dgcs:topBarSceneControl [
                a dgcs:BlockSettingsTopBarSceneControl ;
                dgcs:sceneControlActiveScene [
                    a dgcs:Image ;
                    dgcs:path <asset/active.png> ;
                ] ;
                dgcs:sceneControlAllScenes [
                    a dgcs:Image ;
                    dgcs:path <asset/all.png> ;
                ] ;
            ] ;
        ] ;
        dgcs:bypass [
            a dgcs:BlockSettingsBypass ;
            dgcs:control [
                a dgcs:BlockSettingsBypassControlImage ;
                dgcs:path <asset/bypass.png> ;
                dgcs:width 107 ;
            ] ;
        ] ;
        dgcs:parameterStartPadding 1 ;
        dgcs:knob [
            a dgcs:BlockSettingsDefaultWidget ;
            dgcs:background [
                a dgcs:Image ;
                dgcs:path <asset/panel.png> ;
            ] ;
            dgcs:control [
                a dgcs:Image ;
                dgcs:path <asset/knob.png> ;
            ] ;
            dgcs:blocked [
                a dgcs:Overlay ;
                dgcs:path <asset/blocked.png> ;
            ] ;
        ] ;
        dgcs:parameters [
            a dgcs:BlockSettingsParameterWidget ;
            lv2:symbol "wave" ;
            lv2:index 2 ;
            dgcs:style dgcs:listWith2Slots ;
        ] ;
    ] .
"#;
}
