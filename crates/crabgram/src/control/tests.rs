use rstest::rstest;

use super::{Control, Direction, Flags, Kind, Unit, make};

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
