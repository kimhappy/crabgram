use std::{io, num::NonZeroU32};

use crabgram::{Control, port::Layout};
use serde::{Deserialize, Serialize};

use crate::{BlockSettings, model::getters};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    uri: String,
    name: String,
    channels: NonZeroU32,
    controls: Vec<Control>,
    settings: BlockSettings,
}

pub const FILE: &str = "ui.json";

impl Model {
    /// `controls` are in port order.
    #[must_use]
    pub fn new(
        uri: impl Into<String>,
        name: impl Into<String>,
        channels: NonZeroU32,
        controls: Vec<Control>,
        settings: BlockSettings,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            channels,
            controls,
            settings,
        }
    }

    getters! {
        const uri -> &str = |it| it.uri.as_str();

        const name -> &str = |it| it.name.as_str();

        const channels -> NonZeroU32 = |it| it.channels;

        const controls -> &[Control] = |it| it.controls.as_slice();

        const settings -> &BlockSettings = |it| &it.settings;
    }

    #[must_use]
    pub const fn layout(&self) -> Layout {
        Layout::new(self.channels.get(), self.controls.len() as u32)
    }

    /// # Errors
    ///
    /// When `writer` fails, or a control cannot be written as JSON.
    pub fn write(&self, writer: impl io::Write) -> serde_json::Result<()> {
        serde_json::to_writer_pretty(writer, self)
    }

    /// Leaks the strings of the controls.
    ///
    /// # Errors
    ///
    /// When `json` is malformed, has no channels, or a control holds values no port takes.
    pub fn read(json: &[u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(json)
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;

    use crabgram::{Controls, port::Layout};
    use rstest::rstest;

    use super::Model;
    use crate::BlockSettings;

    #[derive(Controls)]
    struct Params {
        #[control(default = 2.0, min = 1.0, max = 4.0)]
        level: f32,
    }

    fn written() -> serde_json::Value {
        let model = Model::new(
            "urn:crabgram:test",
            "Test",
            NonZeroU32::MIN,
            vec![*Params::LEVEL.as_ref()],
            BlockSettings::default(),
        );
        let mut json = Vec::new();

        model.write(&mut json).unwrap();
        serde_json::from_slice(&json).unwrap()
    }

    #[rstest]
    fn a_written_model_reads_back() {
        let model = Model::read(written().to_string().as_bytes()).unwrap();

        assert_eq!(model.controls(), [*Params::LEVEL.as_ref()]);
        assert_eq!(model.uri(), "urn:crabgram:test");
    }

    #[rstest]
    fn the_layout_follows_the_channels_and_the_controls() {
        let model = Model::read(written().to_string().as_bytes()).unwrap();

        assert_eq!(model.layout(), Layout::new(1, 1));
    }

    #[rstest]
    fn the_json_keeps_its_keys() {
        let json = written();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();

        keys.sort_unstable();

        assert_eq!(keys, ["channels", "controls", "name", "settings", "uri"]);
        assert_eq!(json["controls"][0]["kind"]["Float"]["max"], 4.0);
    }

    #[rstest]
    fn the_settings_read_back_as_written() {
        let model = Model::new(
            "urn:crabgram:test",
            "Test",
            NonZeroU32::MIN,
            vec![*Params::LEVEL.as_ref()],
            BlockSettings::default()
                .with_parameter(crate::Parameter::of(Params::LEVEL).with_pin(3)),
        );
        let mut json = Vec::new();

        model.write(&mut json).unwrap();

        assert_eq!(Model::read(&json).unwrap().settings(), model.settings());
    }

    #[rstest]
    fn a_model_without_a_uri_fails_to_read() {
        let mut json = written();

        json.as_object_mut().unwrap().remove("uri");

        assert!(Model::read(json.to_string().as_bytes()).is_err());
    }

    #[rstest]
    fn a_model_without_channels_fails_to_read() {
        let mut json = written();

        json["channels"] = 0.into();

        assert!(Model::read(json.to_string().as_bytes()).is_err());
    }

    #[rstest]
    fn a_minimum_above_the_maximum_fails_to_read() {
        let mut json = written();

        json["controls"][0]["kind"]["Float"]["min"] = 8.0.into();

        let error = Model::read(json.to_string().as_bytes()).unwrap_err();

        assert!(error.to_string().contains("level"), "{error}");
    }

    #[rstest]
    fn an_expensive_output_fails_to_read() {
        let mut json = written();

        json["controls"][0]["direction"] = "Output".into();
        json["controls"][0]["expensive"] = true.into();

        let error = Model::read(json.to_string().as_bytes()).unwrap_err();

        assert!(error.to_string().contains("level"), "{error}");
    }
}
