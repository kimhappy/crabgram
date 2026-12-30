use rstest::rstest;

use super::{
    Control, ControlProblem, Direction, EXACT_INTEGERS, Flags, Kind, Unit, WidgetKind, make,
};

pub(super) fn input(symbol: &'static str, kind: Kind, unit: Option<Unit>) -> Control {
    make::control(
        symbol,
        symbol,
        None,
        Direction::Input,
        kind,
        unit,
        Flags::default(),
    )
}

#[rstest]
#[case::default_at_the_minimum(-1.0, -1.0, 1.0, None)]
#[case::default_at_the_maximum(1.0, -1.0, 1.0, None)]
#[case::default_below(-1.5, -1.0, 1.0, Some(ControlProblem::DefaultOutsideRange))]
#[case::default_above(1.5, -1.0, 1.0, Some(ControlProblem::DefaultOutsideRange))]
#[case::default_nan(f32::NAN, -1.0, 1.0, Some(ControlProblem::DefaultOutsideRange))]
#[case::no_minimum(0.0, f32::NEG_INFINITY, 1.0, Some(ControlProblem::NonFiniteBound))]
#[case::no_maximum(0.0, 0.0, f32::INFINITY, Some(ControlProblem::NonFiniteBound))]
#[case::one_value(1.0, 1.0, 1.0, Some(ControlProblem::EmptyRange))]
fn a_float_range_is_finite_not_empty_and_holds_its_default(
    #[case] default: f32,
    #[case] min: f32,
    #[case] max: f32,
    #[case] problem: Option<ControlProblem>,
) {
    let level = Kind::Float {
        default,
        min,
        max,
        logarithmic: false,
    };

    assert_eq!(level.problem(), problem);
}

#[rstest]
#[case::up_to_every_integer_of_an_f32(0, -EXACT_INTEGERS, EXACT_INTEGERS, None)]
#[case::one_below(0, -EXACT_INTEGERS - 1, 0, Some(ControlProblem::PastExactIntegers))]
#[case::one_above(0, 0, EXACT_INTEGERS + 1, Some(ControlProblem::PastExactIntegers))]
#[case::one_value(3, 3, 3, Some(ControlProblem::EmptyRange))]
#[case::default_at_the_minimum(-4, -4, 4, None)]
#[case::default_at_the_maximum(4, -4, 4, None)]
#[case::default_below(-5, -4, 4, Some(ControlProblem::DefaultOutsideRange))]
#[case::default_above(5, -4, 4, Some(ControlProblem::DefaultOutsideRange))]
fn an_integer_range_is_exact_not_empty_and_holds_its_default(
    #[case] default: i32,
    #[case] min: i32,
    #[case] max: i32,
    #[case] problem: Option<ControlProblem>,
) {
    assert_eq!(Kind::Integer { default, min, max }.problem(), problem);
}

#[rstest]
#[case::last(1, None)]
#[case::past_the_last(2, Some(ControlProblem::DefaultPastLastLabel))]
fn a_list_defaults_to_one_of_its_labels(
    #[case] default: usize,
    #[case] problem: Option<ControlProblem>,
) {
    let labels = &["Sine", "Saw"];

    assert_eq!(Kind::Choice { default, labels }.problem(), problem);
}

#[rstest]
#[case::linear(input("level", make::float(0.0, -24.0, 12.0, false), None))]
#[case::logarithmic(input("rate", make::float(1.0, 0.1, 20.0, true), Some(Unit::Hertz)))]
fn denormalizing_undoes_normalizing(#[case] control: Control) {
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0e-5 * a.abs().max(1.0);

    assert!((-40..=40).map(|step| step as f32 * 0.75).all(|raw| {
        near(
            control.denormalized(control.normalized(raw)),
            control.clamp(raw),
        )
    }));
    assert!((0..=20).map(|step| step as f32 / 20.0).all(|normalized| {
        near(
            control.normalized(control.denormalized(normalized)),
            normalized,
        )
    }));
}

#[rstest]
#[case(0.25, 0.25)]
#[case(-1.0, -1.0)]
#[case(2.0, 2.0)]
#[case(-3.0, -1.0)]
#[case(5.0, 2.0)]
#[case(f32::NEG_INFINITY, -1.0)]
#[case(f32::INFINITY, 2.0)]
#[case(f32::NAN, 0.5)]
fn clamping_keeps_a_float_inside_the_range(#[case] raw: f32, #[case] clamped: f32) {
    let level = input("level", make::float(0.5, -1.0, 2.0, false), None);

    assert_eq!(level.clamp(raw), clamped);
}

#[rstest]
#[case(-9.0, -4.0)]
#[case(3.5, 3.5)]
#[case(9.0, 4.0)]
#[case(f32::NAN, 0.0)]
fn clamping_keeps_an_integer_inside_the_range(#[case] raw: f32, #[case] clamped: f32) {
    let steps = input("steps", make::integer(0, -4, 4), None);

    assert_eq!(steps.clamp(raw), clamped);
}

#[rstest]
#[case::plain(Direction::Input, Flags::default(), true)]
#[case::expensive(Direction::Input, Flags { expensive: true, ..Flags::default() }, false)]
#[case::blockable(Direction::Input, Flags { blockable: true, ..Flags::default() }, false)]
#[case::output(Direction::Output, Flags::default(), false)]
fn only_a_cheap_unblockable_input_follows_scenes(
    #[case] direction: Direction,
    #[case] flags: Flags,
    #[case] follows: bool,
) {
    let kind = make::float(0.0, 0.0, 1.0, false);
    let level = make::control("level", "Level", None, direction, kind, None, flags);

    assert_eq!(level.follows_scenes(), follows);
}

#[rstest]
#[case::float(make::float(0.0, -1.0, 1.0, false), None, WidgetKind::Knob)]
#[case::integer(make::integer(0, -4, 4), Some(9), WidgetKind::Knob)]
#[case::toggle(make::toggle(false), Some(2), WidgetKind::Toggle)]
#[case::choice(make::choice(0, &["A", "B", "C"]), Some(3), WidgetKind::List)]
fn the_kind_gives_the_values_and_the_widget(
    #[case] kind: Kind,
    #[case] values: Option<u32>,
    #[case] widget: WidgetKind,
) {
    let control = input("control", kind, None);

    assert_eq!(control.value_count(), values);
    assert_eq!(control.widget(), widget);
}

#[rstest]
#[case::float(make::float(0.0, -1.0, 1.0, false), 0.3, 0.3)]
#[case::float_past_the_range(make::float(0.0, -1.0, 1.0, false), 3.0, 1.0)]
#[case::integer(make::integer(0, -4, 4), 2.6, 3.0)]
#[case::toggle(make::toggle(false), 0.1, 1.0)]
#[case::choice(make::choice(0, &["A", "B", "C"]), 1.4, 1.0)]
fn quantizing_gives_a_value_of_the_kind(#[case] kind: Kind, #[case] raw: f32, #[case] value: f32) {
    assert_eq!(input("control", kind, None).quantize(raw), value);
}

#[rstest]
#[case::linear(false, 5050.0)]
#[case::logarithmic(true, 1000.0)]
fn the_middle_of_a_range_follows_its_scale(#[case] logarithmic: bool, #[case] middle: f32) {
    let kind = make::float(100.0, 100.0, 10000.0, logarithmic);
    let control = input("frequency", kind, Some(Unit::Hertz));

    assert!((control.normalized(middle) - 0.5).abs() < 1.0e-6);
}
