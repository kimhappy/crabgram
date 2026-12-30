use core::fmt;
use std::{
    collections::{BTreeMap, HashMap},
    error::Report,
    path::PathBuf,
};

use crabgram::Control;
use crabgram_styling::{BlockImage, Framing, Mismatch, PathReason, Sprite, Styling};

use crate::{
    ASSET_DIRECTORY,
    assets::{asset_file, unnamed},
    error::Error,
    images, preset,
    project::{Project, asset_directory, controls, package, prepare},
    turtle,
};

#[derive(Clone, Debug, Eq, PartialEq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum BundleProblem {
    #[error(transparent)]
    Styling(#[from] crabgram_styling::Problem),
    #[error("the package {package:?} takes the name of {file}, which the bundle needs for itself")]
    ReservedPackage {
        package: &'static str,
        file: &'static str,
    },
    /// The short name counts where there is one. An input and an output may share a name.
    #[error("the controls {} and {} both show the name {name:?}", symbols[0], symbols[1])]
    RepeatedControlName {
        name: &'static str,
        symbols: [&'static str; 2],
    },
    #[error("a preset name cannot be blank")]
    BlankPresetName,
    #[error("two presets are named {name:?}")]
    RepeatedPresetName { name: String },
    #[error("the preset {preset:?} sets {symbol} to {value}, outside {range}")]
    PresetOutsideRange {
        preset: String,
        symbol: &'static str,
        value: String,
        range: String,
    },
    #[error("the styling names {path:?}, but `Project::ASSETS` is `None`")]
    NoAssetDirectory { path: String },
    #[error(
        "{path:?} lies outside {ASSET_DIRECTORY}/, the only directory of images the bundle ships"
    )]
    OutsideAssetDirectory { path: String },
    #[error("{error}")]
    PrepareFailed { error: String },
    #[error("{path:?} names {ASSET_DIRECTORY}/ itself, not an image in it")]
    NamesAssetDirectory { path: String },
    #[error("the styling names {path:?}, but {} does not exist", file.display())]
    MissingImage { path: String, file: PathBuf },
    #[error("opening {}: {error}", file.display())]
    ImageUnopenable { file: PathBuf, error: String },
    #[error("{} is no PNG: {error}", file.display())]
    NotPng { file: PathBuf, error: String },
    #[error("{} is {depth}-bit {color}, but every image must be 8-bit RGBA", file.display())]
    NotRgba8 {
        file: PathBuf,
        color: &'static str,
        depth: u8,
    },
    #[error("{path:?} is {mismatch}")]
    WrongFraming { path: String, mismatch: Mismatch },
    #[error(
        "{path:?} puts a {}x{} frame at {}, {}, which reaches past the {block}x{block} block image",
        frame.0,
        frame.1,
        position.0,
        position.1,
        block = crabgram_styling::host::BLOCK_IMAGE
    )]
    SpriteOutsideBlock {
        path: String,
        position: (u32, u32),
        frame: (u32, u32),
    },
    #[error("reading {}: {error}", directory.display())]
    AssetDirectoryUnreadable { directory: PathBuf, error: String },
    #[error("{} is in the asset directory, but the styling never names it", file.display())]
    UnnamedAsset { file: PathBuf },
}

/// Displays one problem per line.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Problems(Vec<BundleProblem>);

impl Problems {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &BundleProblem> {
        self.0.iter()
    }
}

impl FromIterator<BundleProblem> for Problems {
    fn from_iter<I: IntoIterator<Item = BundleProblem>>(problems: I) -> Self {
        Self(problems.into_iter().collect())
    }
}

impl fmt::Display for Problems {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.iter().enumerate().try_for_each(|(position, problem)| {
            let separator = if position == 0 { "" } else { "\n" };

            write!(formatter, "{separator}{problem}")
        })
    }
}

pub fn ensure_sound<P: Project>(styling: &Styling) -> Result<(), Error> {
    let problems = problems_in::<P>(styling);

    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Unsound { problems })
    }
}

/// Runs the [`Prepare`](crate::Prepare) step first.
#[must_use]
pub fn problems<P: Project>() -> Problems {
    match prepare::<P>() {
        Ok(()) => problems_in::<P>(&P::styling()),
        Err(error) => Problems(vec![BundleProblem::PrepareFailed {
            error: Report::new(error).to_string(),
        }]),
    }
}

fn repeated_names(controls: &'static [Control]) -> impl Iterator<Item = BundleProblem> {
    let mut shown = HashMap::new();

    controls
        .iter()
        .filter(|control| !control.is_hidden())
        .filter_map(move |control| {
            let name = control.short_name().unwrap_or_else(|| control.name());

            shown
                .insert((name, control.is_output()), control.symbol())
                .map(|earlier| BundleProblem::RepeatedControlName {
                    name,
                    symbols: [earlier, control.symbol()],
                })
        })
}

pub fn problems_in<P: Project>(styling: &Styling) -> Problems {
    let controls = controls::<P>();
    let named = styling.images(controls);
    let images: BTreeMap<&str, Vec<Framing>> = named
        .iter()
        .filter(|(path, _)| PathReason::of(path).is_none())
        .map(|(&path, framings)| (path, framings.clone()))
        .collect();
    let sprites: Vec<&Sprite> = styling
        .block_image()
        .into_iter()
        .flat_map(BlockImage::sprites)
        .collect();
    let package = package::<P>();
    let reserved = [
        turtle::MANIFEST,
        turtle::PRESETS,
        crabgram_styling::turtle::FILE,
        ASSET_DIRECTORY,
    ]
    .into_iter()
    .filter(|file| file.strip_suffix(".ttl").unwrap_or(file) == package)
    .map(|file| BundleProblem::ReservedPackage { package, file });
    let assets = asset_directory::<P>();
    let assets: Vec<BundleProblem> =
        images::problems(&images, &sprites, |path| asset_file(assets, path))
            .into_iter()
            .chain(unnamed(assets, named.keys().copied()))
            .collect();

    styling
        .problems(controls)
        .into_iter()
        .map(BundleProblem::from)
        .chain(reserved)
        .chain(repeated_names(controls))
        .chain(preset::problems(&P::presets()))
        .chain(assets)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{error::Report, fs, path::Path};

    use crabgram::Controls;
    use crabgram_styling::{BlockSettings, Framing, Parameter, Styling, Widget};
    use rstest::rstest;

    use super::{BundleProblem, Problems, ensure_sound, problems_in, repeated_names};
    use crate::{
        error::Error,
        fixture::{Knobbed, Params, Reserved, Xtask},
    };

    fn messages(problems: &Problems) -> Vec<String> {
        problems.iter().map(ToString::to_string).collect()
    }

    fn two_problems() -> Problems {
        [
            BundleProblem::NoAssetDirectory {
                path: "asset/knob.png".to_owned(),
            },
            BundleProblem::OutsideAssetDirectory {
                path: "knob.png".to_owned(),
            },
        ]
        .into_iter()
        .collect()
    }

    #[rstest]
    fn the_problems_show_one_per_line() {
        assert_eq!(
            two_problems().to_string(),
            "the styling names \"asset/knob.png\", but `Project::ASSETS` is `None`\n\
             \"knob.png\" lies outside asset/, the only directory of images the bundle ships"
        );
        assert_eq!(Problems::default().to_string(), "");
    }

    #[rstest]
    fn an_unsound_result_reports_every_problem() {
        let unsound = Error::Unsound {
            problems: two_problems(),
        };

        assert_eq!(
            Report::new(&unsound).to_string(),
            "the project is unsound:\n  the styling names \"asset/knob.png\", but \
             `Project::ASSETS` is `None`\n  \"knob.png\" lies outside asset/, the only \
             directory of images the bundle ships"
        );
    }

    #[rstest]
    fn a_wrong_framing_names_the_path_and_what_it_needs() {
        let problem = BundleProblem::WrongFraming {
            path: "asset/top-bar.png".to_owned(),
            mismatch: Framing::image((800, 60)).mismatch((800, 50)).unwrap(),
        };

        assert_eq!(
            problem.to_string(),
            r#""asset/top-bar.png" is 800x50, but it needs a 800x60 image"#
        );
    }

    #[rstest]
    fn every_issue_is_reported_once() {
        let knob = || Widget::new("asset/knob.png");
        let styling = Styling::default().with_block_settings(
            BlockSettings::default()
                .with_knob(knob())
                .with_parameter(Parameter::of(Params::GAIN).with_widget(knob())),
        );

        assert_eq!(
            messages(&problems_in::<Xtask>(&styling)),
            [r#"the styling names "asset/knob.png", but `Project::ASSETS` is `None`"#]
        );
    }

    #[rstest]
    fn only_a_styling_without_problems_is_sound() {
        let unsound = Styling::default()
            .with_block_settings(BlockSettings::default().with_background("../background.png"));

        assert!(ensure_sound::<Xtask>(&Styling::default()).is_ok());
        assert!(matches!(
            ensure_sound::<Xtask>(&unsound),
            Err(Error::Unsound { ref problems }) if !problems.is_empty()
        ));
    }

    #[derive(Controls)]
    struct Repeated {
        gain: f32,
        #[control(name = "Gain")]
        makeup: f32,
        #[control(name = "Low Frequency Gain", short_name = "Low")]
        low: f32,
        #[control(name = "Low Frequency Cut", short_name = "Low")]
        cut: f32,
        #[control(name = "Low Frequency Gain")]
        unshortened: f32,
        #[control(name = "Gain", hidden)]
        kept: f32,
        #[control(name = "Gain", output)]
        meter: f32,
    }

    #[rstest]
    fn two_inputs_that_show_the_same_name_are_a_problem() {
        assert_eq!(
            messages(&repeated_names(Repeated::CONTROLS).collect()),
            [
                r#"the controls gain and makeup both show the name "Gain""#,
                r#"the controls low and cut both show the name "Low""#,
            ]
        );
        assert_eq!(repeated_names(Params::CONTROLS).count(), 0);
    }

    #[rstest]
    fn a_package_named_like_a_file_of_the_bundle_is_refused() {
        assert_eq!(
            messages(&problems_in::<Reserved<1>>(&Styling::default())),
            [
                r#"the package "manifest" takes the name of manifest.ttl, which the bundle needs for itself"#
            ]
        );
        assert_eq!(
            messages(&problems_in::<Reserved<2>>(&Styling::default())),
            [r#"the package "asset" takes the name of asset, which the bundle needs for itself"#]
        );
    }

    #[rstest]
    fn a_file_named_by_a_path_the_styling_rejects_is_not_unnamed_too() {
        let directory = Path::new(Knobbed::DIRECTORY);
        let styling = Styling::default().with_block_settings(
            BlockSettings::default().with_knob(Widget::new("asset/./knob.png")),
        );

        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("knob.png"), "").unwrap();

        assert_eq!(
            messages(&problems_in::<Knobbed>(&styling)),
            [
                r#""asset/./knob.png" holds an empty or `.` component: name the file plainly, as asset/<file>"#
            ]
        );
    }

    #[rstest]
    fn a_path_the_styling_rejects_is_not_looked_up_in_the_asset_directory() {
        let styling = Styling::default()
            .with_block_settings(BlockSettings::default().with_background("../background.png"));

        assert_eq!(
            messages(&problems_in::<Xtask>(&styling)),
            [r#""../background.png" leaves the bundle"#]
        );
    }
}
