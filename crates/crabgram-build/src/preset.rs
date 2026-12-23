//! The presets of a plugin, which the Anagram lists as templates.

use std::collections::HashSet;

use crabgram::{Control, Controls};

use crate::BundleProblem;

/// The values of every control under a name, from [`Project::presets`](crate::Project::presets).
///
/// The bundle ships the inputs the host saves: outputs and `hidden` inputs without `saved` are left
/// out.
///
/// ```
/// use crabgram::Controls;
/// use crabgram_build::Preset;
///
/// #[derive(Controls)]
/// struct Params {
///     drive: f32,
/// }
///
/// let preset = Preset::new("Heavy", Params { drive: 0.9 }).with_comment("For picked bass.");
///
/// assert_eq!(preset.name(), "Heavy");
/// assert_eq!(preset.comment(), Some("For picked bass."));
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Preset<C> {
    name: String,
    comment: Option<String>,
    controls: C,
}

impl<C: Controls> Preset<C> {
    /// `controls` as the preset `name`, without a comment.
    #[must_use]
    pub fn new(name: impl Into<String>, controls: C) -> Self {
        Self {
            name: name.into(),
            comment: None,
            controls,
        }
    }

    /// Describes the preset.
    #[must_use]
    pub fn with_comment(self, comment: impl Into<String>) -> Self {
        Self {
            comment: Some(comment.into()),
            ..self
        }
    }

    /// `rdfs:label`, unique among the presets of the plugin.
    #[must_use]
    pub const fn name(&self) -> &str {
        self.name.as_str()
    }

    /// `rdfs:comment`.
    #[must_use]
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// The values.
    #[must_use]
    pub const fn controls(&self) -> &C {
        &self.controls
    }

    /// Every input the host saves, with its port value.
    pub(crate) fn values(&self) -> Vec<(&'static Control, f32)> {
        C::CONTROLS
            .iter()
            .zip(self.controls.to_ports().as_ref().iter().copied())
            .filter(|(control, _)| {
                !control.is_output() && (!control.is_hidden() || control.is_saved())
            })
            .collect()
    }

    fn problems(&self) -> impl Iterator<Item = BundleProblem> {
        let blank = self
            .name
            .trim()
            .is_empty()
            .then_some(BundleProblem::BlankPresetName);
        let outside = self
            .values()
            .into_iter()
            .filter(|(control, value)| !(control.min()..=control.max()).contains(value))
            .map(|(control, value)| BundleProblem::PresetOutsideRange {
                preset: self.name.clone(),
                symbol: control.symbol(),
                value: value.to_string(),
            });

        blank.into_iter().chain(outside)
    }
}

/// The IRI of every preset of the plugin `uri`, numbered in order: the host sorts presets by IRI.
pub fn iris(uri: &str, count: usize) -> impl Iterator<Item = String> {
    let separator = if uri.contains('#') { '/' } else { '#' };
    let width = count.to_string().len().max(3);

    (1..=count).map(move |number| format!("{uri}{separator}preset-{number:0width$}"))
}

/// Everything wrong with `presets`.
pub fn problems<C: Controls>(presets: &[Preset<C>]) -> Vec<BundleProblem> {
    let mut names = HashSet::new();

    presets
        .iter()
        .flat_map(|preset| {
            let repeated =
                (!names.insert(preset.name())).then(|| BundleProblem::RepeatedPresetName {
                    name: preset.name.clone(),
                });

            repeated.into_iter().chain(preset.problems())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crabgram::Controls;
    use rstest::rstest;

    use super::{Preset, iris, problems};

    #[derive(Controls)]
    struct Params {
        gain: f32,
        #[control(hidden)]
        seen: bool,
        #[control(hidden, saved, min = 0, max = 4)]
        kept: u8,
        #[control(output)]
        peak: f32,
    }

    fn messages(presets: &[Preset<Params>]) -> Vec<String> {
        problems(presets).iter().map(ToString::to_string).collect()
    }

    fn gain(gain: f32) -> Params {
        Params {
            gain,
            ..Params::default()
        }
    }

    #[rstest]
    fn a_preset_holds_the_inputs_the_host_saves() {
        let symbols: Vec<_> = Preset::new("Default", Params::default())
            .values()
            .into_iter()
            .map(|(control, _)| control.symbol())
            .collect();

        assert_eq!(symbols, ["gain", "kept"]);
    }

    #[rstest]
    #[case::urn("urn:example:gain", "urn:example:gain#preset-002")]
    #[case::fragment("https://example.com/#gain", "https://example.com/#gain/preset-002")]
    fn a_preset_is_numbered_under_the_plugin(#[case] uri: &str, #[case] second: &str) {
        assert_eq!(iris(uri, 2).last().as_deref(), Some(second));
    }

    #[rstest]
    fn the_presets_sort_by_iri_in_their_order() {
        assert!(iris("urn:example:gain", 1000).is_sorted());
    }

    #[rstest]
    fn sound_presets_have_no_problem() {
        let presets = [
            Preset::new("Off", gain(0.0)),
            Preset::new("Full", gain(1.0)),
        ];

        assert_eq!(messages(&presets), Vec::<String>::new());
    }

    #[rstest]
    #[case::above(gain(1.5), "the preset \"Loud\" sets gain to 1.5, outside its range")]
    #[case::not_a_number(
        gain(f32::NAN),
        "the preset \"Loud\" sets gain to NaN, outside its range"
    )]
    #[case::integer(
        Params { kept: 9, ..Params::default() },
        "the preset \"Loud\" sets kept to 9, outside its range"
    )]
    fn a_value_outside_the_range_is_a_problem(#[case] controls: Params, #[case] message: &str) {
        assert_eq!(messages(&[Preset::new("Loud", controls)]), [message]);
    }

    #[rstest]
    fn a_blank_or_repeated_name_is_a_problem() {
        let presets = ["Loud", " ", "Loud"].map(|name| Preset::new(name, Params::default()));

        assert_eq!(
            messages(&presets),
            [
                "a preset name cannot be blank",
                "two presets are named \"Loud\""
            ]
        );
    }
}
