use serde::{Deserialize, Deserializer, de::Error};

use super::{Control, ControlProblem, Direction, Flags, Kind, Unit};

fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

pub(super) fn leaked_labels<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<&'static [&'static str], D::Error> {
    Vec::<String>::deserialize(deserializer)
        .map(|labels| &*Box::leak(labels.into_iter().map(leak).collect::<Box<[_]>>()))
}

#[derive(Deserialize)]
pub(super) struct Unchecked {
    symbol: String,
    name: String,
    short_name: Option<String>,
    direction: Direction,
    kind: Kind,
    unit: Option<Unit>,
    #[serde(flatten)]
    flags: Flags,
}

#[derive(Debug, thiserror::Error)]
#[error("control {symbol}: {problem}")]
pub(super) struct Rejected {
    symbol: String,
    problem: ControlProblem,
}

impl TryFrom<Unchecked> for Control {
    type Error = Rejected;

    fn try_from(fields: Unchecked) -> Result<Self, Rejected> {
        let Unchecked {
            symbol,
            name,
            short_name,
            direction,
            kind,
            unit,
            flags,
        } = fields;

        let control = Self::unchecked(
            leak(symbol),
            leak(name),
            short_name.map(leak),
            direction,
            kind,
            unit,
            flags,
        );

        ControlProblem::of(&control).map_or(Ok(control), |problem| {
            Err(Rejected {
                symbol: control.symbol().to_owned(),
                problem,
            })
        })
    }
}

impl<'de> Deserialize<'de> for Control {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Unchecked::deserialize(deserializer)
            .and_then(|fields| Self::try_from(fields).map_err(D::Error::custom))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{Control, ControlProblem, Direction, Flags, Kind};
    use crate::control::{make, tests::input};

    fn round_trip(control: &Control) -> serde_json::Result<Control> {
        serde_json::from_value(serde_json::to_value(control)?)
    }

    fn assert_refused(json: &str, problem: Option<ControlProblem>) {
        match (serde_json::from_str::<Control>(json), problem) {
            (Ok(_), None) => {}

            (Err(error), Some(problem)) => {
                assert!(error.to_string().ends_with(problem.message()), "{error}");
            }

            (read, problem) => panic!("{read:?}, but expected {problem:?}"),
        }
    }

    #[rstest]
    fn every_kind_survives_a_round_trip() {
        let controls = [
            input("level", make::float(0.5, -1.0, 2.0, false), None),
            make::control(
                "steps",
                "Steps",
                None,
                Direction::Output,
                make::integer(1, -4, 4),
                None,
                Flags::default(),
            ),
            input("sync", make::toggle(true), None),
            input("shape", make::choice(1, &["Sine", "Saw", "Square"]), None),
            make::control(
                "gain",
                "Gain",
                Some("G"),
                Direction::Input,
                make::float(0.0, -24.0, 12.0, false),
                None,
                Flags {
                    hidden: true,
                    saved: true,
                    ..Flags::default()
                },
            ),
        ];

        assert!(
            controls
                .iter()
                .all(|control| round_trip(control).is_ok_and(|read| read == *control))
        );
    }

    #[rstest]
    #[case(r#""Drive""#, "{}", None)]
    #[case(r#""Sixteen letters!""#, "{}", None)]
    #[case(r#"" ""#, "{}", Some(ControlProblem::BlankShortName))]
    #[case(r#""Seventeen letters""#, "{}", Some(ControlProblem::LongShortName))]
    #[case("null", r#"{"expression_pedal":true}"#, None)]
    #[case(
        "null",
        r#"{"expression_pedal":true,"hidden":true}"#,
        Some(ControlProblem::HiddenExpressionPedal)
    )]
    #[case(
        "null",
        r#"{"expression_pedal":true,"blockable":true}"#,
        Some(ControlProblem::BlockableExpressionPedal)
    )]
    #[case(
        "null",
        r#"{"expression_pedal":true,"direction":"Output"}"#,
        Some(ControlProblem::ExpressionPedalOutput)
    )]
    #[case("null", r#"{"saved":true,"hidden":true}"#, None)]
    #[case("null", r#"{"saved":true}"#, Some(ControlProblem::SavedWithoutHidden))]
    #[case(
        "null",
        r#"{"saved":true,"hidden":true,"direction":"Output"}"#,
        Some(ControlProblem::SavedOutput)
    )]
    #[case(
        "null",
        r#"{"blockable":true,"direction":"Output"}"#,
        Some(ControlProblem::BlockableOutput)
    )]
    #[case(
        "null",
        r#"{"expensive":true,"direction":"Output"}"#,
        Some(ControlProblem::ExpensiveOutput)
    )]
    fn a_short_name_or_a_flag_the_derive_refuses_is_not_read(
        #[case] short_name: &str,
        #[case] changes: &str,
        #[case] problem: Option<ControlProblem>,
    ) {
        let mut json: serde_json::Value = serde_json::from_str(&format!(
            r#"{{"symbol":"sync","name":"Sync","short_name":{short_name},"direction":"Input",
            "unit":null,"kind":{{"Toggle":{{"default":false}}}}}}"#
        ))
        .unwrap();
        let changes: serde_json::Map<_, _> = serde_json::from_str(changes).unwrap();

        json.as_object_mut().unwrap().extend(changes);
        assert_refused(&json.to_string(), problem);
    }

    #[rstest]
    fn a_missing_flag_reads_as_off() {
        let json = r#"{"symbol":"level","name":"Level","direction":"Input","unit":null,
            "kind":{"Float":{"default":0.0,"min":0.0,"max":1.0,"logarithmic":false}}}"#;
        let control: Control = serde_json::from_str(json).unwrap();

        assert_eq!(control.flags(), Flags::default());
    }

    #[rstest]
    fn a_control_no_port_takes_is_not_read() {
        let json = r#"{"symbol":"shape","name":"Shape","direction":"Input","unit":null,
            "kind":{"Choice":{"default":0,"labels":["Only"]}}}"#;
        let error = serde_json::from_str::<Control>(json).unwrap_err();

        assert!(error.to_string().starts_with("control shape: a list needs"));
    }

    #[rstest]
    #[case::sound("null", r#"{"Choice":{"default":0,"labels":["Sine","Saw"]}}"#, None)]
    #[case::blank_label(
        "null",
        r#"{"Choice":{"default":0,"labels":["Sine"," "]}}"#,
        Some(ControlProblem::BlankLabel)
    )]
    #[case::repeated_label(
        "null",
        r#"{"Choice":{"default":0,"labels":["Saw","Saw"]}}"#,
        Some(ControlProblem::RepeatedLabel)
    )]
    #[case::choice_with_a_unit(
        r#""Hertz""#,
        r#"{"Choice":{"default":0,"labels":["Sine","Saw"]}}"#,
        Some(ControlProblem::UnitOnChoice)
    )]
    #[case::toggle_with_a_unit(
        r#""Hertz""#,
        r#"{"Toggle":{"default":false}}"#,
        Some(ControlProblem::UnitOnToggle)
    )]
    fn labels_or_a_unit_the_derive_refuses_are_not_read(
        #[case] unit: &str,
        #[case] kind: &str,
        #[case] problem: Option<ControlProblem>,
    ) {
        assert_refused(
            &format!(
                r#"{{"symbol":"shape","name":"Shape","direction":"Input","unit":{unit},"kind":{kind}}}"#
            ),
            problem,
        );
    }

    #[rstest]
    #[case("sync", "Sync", None)]
    #[case("lv2_audio_in_", "Sync", None)]
    #[case("lv2_audio_in_1x", "Sync", None)]
    #[case("lv2_audio_in_x1", "Sync", None)]
    #[case("", "Sync", Some(ControlProblem::InvalidSymbol))]
    #[case("2x", "Sync", Some(ControlProblem::InvalidSymbol))]
    #[case("größe", "Sync", Some(ControlProblem::InvalidSymbol))]
    #[case("a-b", "Sync", Some(ControlProblem::InvalidSymbol))]
    #[case("reset", "Sync", Some(ControlProblem::FixedPortSymbol))]
    #[case("lv2_bpm", "Sync", Some(ControlProblem::FixedPortSymbol))]
    #[case("lv2_audio_out_2", "Sync", Some(ControlProblem::FixedPortSymbol))]
    #[case("sync", " ", Some(ControlProblem::BlankName))]
    fn a_symbol_or_name_the_derive_refuses_is_not_read(
        #[case] symbol: &str,
        #[case] name: &str,
        #[case] problem: Option<ControlProblem>,
    ) {
        assert_refused(
            &format!(
                r#"{{"symbol":"{symbol}","name":"{name}","direction":"Input","unit":null,
                "kind":{{"Toggle":{{"default":false}}}}}}"#
            ),
            problem,
        );
    }

    #[rstest]
    fn a_kind_reads_without_a_check() {
        let kind: Kind =
            serde_json::from_str(r#"{"Choice":{"default":9,"labels":["A","B"]}}"#).unwrap();

        assert_eq!(
            kind,
            Kind::Choice {
                default: 9,
                labels: &["A", "B"]
            }
        );
    }
}
