use crabgram::Control;

use crate::{
    Alignment, BlockImage, BlockSettings, Button, Bypass, Icons, Image, Overlays, Pagination,
    Parameter, Styling, TopBar, Widget,
};

/// One image of a block that draws its icon and its whole settings screen itself.
///
/// [`Drawing::all`] lists them, [`Drawing::path`] names each file and [`Styling::drawn`] uses all
/// of them, so an xtask only matches each to its picture:
/// ```
/// use crabgram::Controls;
/// use crabgram_styling::{Drawing, Styling};
///
/// #[derive(Controls)]
/// struct Params {
///     rate: f32,
/// }
///
/// fn picture(drawing: Drawing) -> String {
///     match drawing {
///         Drawing::Background { pages } => format!("{pages} pages of felt"),
///         Drawing::Panel { control, .. } => format!("a box called {}", control.name()),
///         _ => "a card".to_owned(),
///     }
/// }
///
/// let images: Vec<(String, String)> = Drawing::all(Params::CONTROLS)
///     .map(|drawing| (drawing.path(), picture(drawing)))
///     .collect();
/// let named = |path: &str| images.iter().any(|(it, _)| it == path);
///
/// assert!(named("asset/background.png") && named("asset/panel-rate.png"));
/// assert!(
///     Styling::drawn(Params::CONTROLS)
///         .problems(Params::CONTROLS)
///         .is_empty()
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawing {
    /// The still image of the block while on.
    BlockOn,
    /// The still image of the block while bypassed.
    BlockOff,
    /// The block in the signal chain: on, then bypassed.
    Block,
    /// The screen behind the widgets, one frame per page.
    Background {
        /// The pages the controls fill.
        pages: usize,
    },
    /// The about page.
    About,
    /// The mark of the current page, one frame per page.
    PaginationDots {
        /// The pages the controls fill.
        pages: usize,
    },
    /// The top bar behind its buttons.
    TopBar,
    /// The name of the block in the top bar.
    BlockName,
    /// The scene control of the top bar.
    SceneControl {
        /// Whether edits apply to all scenes or to the active one only.
        all_scenes: bool,
    },
    /// The two frames of a top bar button.
    Button(Button),
    /// The bypass switch: on, then off.
    Bypass,
    /// The image behind the bypass switch.
    BypassBackground {
        /// Whether the bypass follows scenes.
        scenes: bool,
    },
    /// The image behind a control.
    Panel {
        /// The control in front of it.
        control: Control,
        /// Whether the control follows scenes at the moment.
        scenes: bool,
    },
    /// The frames of a control.
    Frames(Control),
    /// The overlay of a control that has no effect at the moment.
    Inactive(Control),
}

impl Drawing {
    /// Every drawing of a block with `controls`: a hidden control has none, and only a control
    /// that follows scenes has a [`Panel`](Self::Panel) for them.
    pub fn all(controls: &[Control]) -> impl Iterator<Item = Self> {
        let pages = BlockSettings::default().pages(controls) as usize;

        [
            Self::BlockOn,
            Self::BlockOff,
            Self::Block,
            Self::Background { pages },
            Self::About,
            Self::PaginationDots { pages },
            Self::TopBar,
            Self::BlockName,
            Self::SceneControl { all_scenes: false },
            Self::SceneControl { all_scenes: true },
            Self::Bypass,
            Self::BypassBackground { scenes: false },
            Self::BypassBackground { scenes: true },
        ]
        .into_iter()
        .chain(Button::ALL.map(Self::Button))
        .chain(shown(controls).flat_map(Self::of_control))
    }

    fn of_control(control: Control) -> impl Iterator<Item = Self> {
        let panel = |scenes| Self::Panel { control, scenes };

        [panel(false), Self::Frames(control), Self::Inactive(control)]
            .into_iter()
            .chain(control.follows_scenes().then(|| panel(true)))
    }

    /// The path of the image in the bundle, `asset/<name>.png`.
    #[must_use]
    pub fn path(self) -> String {
        format!("asset/{}.png", self.name())
    }

    fn name(self) -> String {
        match self {
            Self::BlockOn => "block-on".to_owned(),
            Self::BlockOff => "block-off".to_owned(),
            Self::Block => "block".to_owned(),
            Self::Background { .. } => "background".to_owned(),
            Self::About => "about".to_owned(),
            Self::PaginationDots { .. } => "pagination-dots".to_owned(),
            Self::TopBar => "top-bar".to_owned(),
            Self::BlockName => "block-name".to_owned(),
            Self::SceneControl { all_scenes: false } => "scene-active".to_owned(),
            Self::SceneControl { all_scenes: true } => "scene-all".to_owned(),
            Self::Button(button) => format!("button-{}", button.name()),
            Self::Bypass => "bypass".to_owned(),
            Self::BypassBackground { scenes } => format!("bypass-background{}", suffix(scenes)),
            Self::Panel { control, scenes } => {
                format!("panel-{}{}", control.symbol(), suffix(scenes))
            }
            Self::Frames(control) => format!("control-{}", control.symbol()),
            Self::Inactive(control) => format!("overlay-{}-inactive", control.symbol()),
        }
    }
}

const fn suffix(scenes: bool) -> &'static str {
    if scenes { "-scenes" } else { "" }
}

fn shown(controls: &[Control]) -> impl Iterator<Item = Control> {
    controls.iter().copied().filter(|it| !it.is_hidden())
}

fn widget(control: Control) -> Widget {
    let panel = |scenes| Drawing::Panel { control, scenes }.path();
    let widget = Widget::new(Drawing::Frames(control).path())
        .with_background(panel(false))
        .with_overlays(Overlays::default().with_inactive(Drawing::Inactive(control).path()));

    if control.follows_scenes() {
        widget.with_background_scenes(panel(true))
    } else {
        widget
    }
}

impl TopBar {
    fn drawn() -> Self {
        let scene_control = |all_scenes| Drawing::SceneControl { all_scenes }.path();

        Button::ALL
            .into_iter()
            .fold(Self::default(), |bar, button| {
                bar.with_button(button, Drawing::Button(button).path())
            })
            .with_background(Drawing::TopBar.path())
            .with_block_name(Drawing::BlockName.path())
            .with_scene_control(scene_control(false), scene_control(true))
    }
}

impl BlockSettings {
    /// A settings screen made of every [`Drawing`] of `controls`, the pagination dots centred 4
    /// pixels above the bottom.
    #[must_use]
    pub fn drawn(controls: &[Control]) -> Self {
        let pages = Self::default().pages(controls) as usize;
        let bypass_background = |scenes| Drawing::BypassBackground { scenes }.path();
        let settings = Self::default()
            .with_about(Drawing::About.path())
            .with_background(Drawing::Background { pages }.path())
            .with_pagination(Pagination::Dots(
                Image::new(Drawing::PaginationDots { pages }.path())
                    .with_alignment(Alignment::BottomMid)
                    .with_offset(0, -4),
            ))
            .with_top_bar(TopBar::drawn())
            .with_bypass(
                Bypass::new(Drawing::Bypass.path())
                    .with_background(bypass_background(false))
                    .with_background_scenes(bypass_background(true)),
            );

        shown(controls).fold(settings, |settings, control| {
            settings.with_parameter(Parameter::of(control).with_widget(widget(control)))
        })
    }
}

impl Styling {
    /// The styling that uses every [`Drawing`] of `controls`. Change a part with the builder
    /// methods, such as [`Styling::with_block_image`] for an animated block.
    #[must_use]
    pub fn drawn(controls: &[Control]) -> Self {
        Self::default()
            .with_icons(Icons::new(
                Drawing::BlockOn.path(),
                Drawing::BlockOff.path(),
            ))
            .with_block_image(BlockImage::new(Drawing::Block.path()))
            .with_block_settings(BlockSettings::drawn(controls))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crabgram::Controls;
    use rstest::rstest;

    use super::*;

    #[derive(Controls)]
    struct Params {
        depth: f32,
        #[control(expensive)]
        steady: bool,
        #[control(output, hidden)]
        level: f32,
    }

    fn drawn_for(symbol: &str) -> Vec<String> {
        Drawing::all(Params::CONTROLS)
            .map(Drawing::path)
            .filter(|path| path.contains(symbol))
            .collect()
    }

    #[rstest]
    fn the_styling_names_exactly_the_drawings() {
        let styling = Styling::drawn(Params::CONTROLS);
        let paths: Vec<String> = Drawing::all(Params::CONTROLS).map(Drawing::path).collect();
        let distinct: BTreeSet<&str> = paths.iter().map(String::as_str).collect();

        assert_eq!(distinct.len(), paths.len());
        assert_eq!(
            styling
                .images(Params::CONTROLS)
                .into_keys()
                .collect::<BTreeSet<_>>(),
            distinct
        );
        assert_eq!(styling.problems(Params::CONTROLS), []);
    }

    #[rstest]
    #[case::following_scenes("depth", &[
        "asset/panel-depth.png",
        "asset/control-depth.png",
        "asset/overlay-depth-inactive.png",
        "asset/panel-depth-scenes.png",
    ])]
    #[case::the_same_in_all_scenes("steady", &[
        "asset/panel-steady.png",
        "asset/control-steady.png",
        "asset/overlay-steady-inactive.png",
    ])]
    #[case::hidden("level", &[])]
    fn a_control_is_drawn_as_far_as_it_shows(#[case] symbol: &str, #[case] paths: &[&str]) {
        assert_eq!(drawn_for(symbol), paths);
    }

    #[rstest]
    #[case::one_page(6, 1)]
    #[case::two_pages(7, 2)]
    fn the_background_has_a_frame_per_page(#[case] controls: usize, #[case] expected: usize) {
        let controls = vec![Params::CONTROLS[0]; controls];

        assert!(Drawing::all(&controls).any(|it| it == Drawing::Background { pages: expected }));
    }
}
