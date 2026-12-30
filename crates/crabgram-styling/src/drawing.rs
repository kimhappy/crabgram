use crabgram::Control;

use crate::{
    Alignment, BlockImage, BlockSettings, Button, Bypass, Icons, Image, Overlays, Pagination,
    Parameter, Styling, TopBar, Widget,
};

/// One image of a block that draws its icon and its whole settings screen itself.
///
/// ```
/// use crabgram::Controls;
/// use crabgram_styling::Drawing;
///
/// #[derive(Controls)]
/// struct Params {
///     rate: f32,
/// }
///
/// let picture = |drawing| match drawing {
///     Drawing::Background { pages } => format!("{pages} pages of felt"),
///     Drawing::Panel { control, .. } => format!("a box called {}", control.name()),
///     _ => "a card".to_owned(),
/// };
///
/// for drawing in Drawing::all(Params::CONTROLS) {
///     println!("{}: {}", drawing.path(), picture(drawing));
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawing {
    BlockOn,
    BlockOff,
    /// On, then bypassed.
    Block,
    Background {
        pages: usize,
    },
    About,
    PaginationDots {
        pages: usize,
    },
    TopBar,
    BlockName,
    SceneControl {
        all_scenes: bool,
    },
    Button(Button),
    /// On, then off.
    Bypass,
    BypassBackground {
        scenes: bool,
    },
    Panel {
        control: Control,
        scenes: bool,
    },
    Frames(Control),
    Inactive(Control),
}

impl Drawing {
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

        [panel(false), Self::Frames(control)]
            .into_iter()
            .chain((!control.is_output()).then_some(Self::Inactive(control)))
            .chain(control.follows_scenes().then(|| panel(true)))
    }

    /// Relative to the bundle.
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
    let widget = Widget::new(Drawing::Frames(control).path()).with_background(panel(false));
    let widget = if control.is_output() {
        widget
    } else {
        widget.with_overlays(Overlays::default().with_inactive(Drawing::Inactive(control).path()))
    };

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
        #[control(output)]
        peak: f32,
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
    fn the_drawn_dots_sit_four_pixels_above_the_bottom() {
        let settings = BlockSettings::drawn(Params::CONTROLS);
        let Some(Pagination::Dots(dots)) = settings.pagination() else {
            panic!("the drawn settings have dots");
        };

        assert_eq!(
            (dots.alignment(), dots.offset()),
            (Some(Alignment::BottomMid), (0, -4))
        );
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
    #[case::an_output("peak", &["asset/panel-peak.png", "asset/control-peak.png"])]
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
