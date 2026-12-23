//! How a `Choice` field reads a port value.

use crabgram::{Choice, Controls, Value};
use rstest::rstest;

#[derive(Debug, PartialEq, Eq, Choice)]
enum Wave {
    Sine,
    Square,
    Saw,
}

#[derive(Controls)]
struct Params {
    #[control(default = Wave::Square)]
    wave: Wave,
}

#[rstest]
#[case(0.0, Wave::Sine)]
#[case(1.0, Wave::Square)]
#[case(2.0, Wave::Saw)]
#[case(0.4, Wave::Sine)]
#[case(0.6, Wave::Square)]
#[case(1.5, Wave::Saw)]
#[case(2.4, Wave::Saw)]
#[case(-1.0, Wave::Sine)]
#[case(3.0, Wave::Saw)]
#[case(f32::NEG_INFINITY, Wave::Sine)]
#[case(f32::INFINITY, Wave::Saw)]
#[case::a_nan_reads_the_default(f32::NAN, Wave::Square)]
fn every_port_value_reads_the_nearest_variant(#[case] raw: f32, #[case] wave: Wave) {
    assert_eq!(Wave::from_port(raw, Params::WAVE.as_ref()), wave);
}

#[derive(Controls)]
struct Wide {
    #[control(min = 0.0, max = 100.0)]
    amount: f32,
}

#[rstest]
fn a_control_past_the_variants_reads_the_last() {
    assert_eq!(Wave::from_port(50.0, Wide::AMOUNT.as_ref()), Wave::Saw);
}

#[rstest]
fn a_variant_names_its_label() {
    assert!(
        Wave::ALL
            .iter()
            .map(|it| it.label())
            .eq(["Sine", "Square", "Saw"])
    );
}

mod without_the_trait {
    use rstest::rstest;

    #[derive(Debug, PartialEq, Eq, crabgram::Choice)]
    enum Mode {
        Boost,
        #[choice(label = "Cut Off")]
        Cut,
    }

    const CUT: &str = Mode::Cut.label();

    #[rstest]
    fn the_derive_gives_the_enum_a_const_label() {
        assert_eq!(CUT, "Cut Off");
        assert_eq!(Mode::Boost.label(), "Boost");
    }
}
