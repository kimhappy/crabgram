//! The derives and `info!` take the values a `macro_rules!` macro passes on.

#![feature(generic_const_exprs)]

use crabgram::prelude::*;
use rstest::rstest;

macro_rules! gain {
    ($uri:expr, $category:expr, $min:expr, $max:expr) => {
        #[derive(Controls)]
        struct Params {
            #[control(min = $min, max = $max)]
            gain: f32,
        }

        struct Gain;

        impl Plugin for Gain {
            type Controls = Params;

            const INFO: Info = info! {
                uri: $uri,
                name: "Gain",
                description: "",
                abbreviation: "GN",
                category: $category,
                channels: 1,
            };

            fn new() -> Self {
                Self
            }

            fn run(&mut self, _: &Params, _: &mut Context<'_, Self>) {}
        }
    };
}

gain!(c"urn:crabgram:test:gain", Utility, -24, 12);

#[rstest]
fn a_description_takes_a_uri_and_a_category_from_a_macro() {
    assert_eq!(Gain::INFO.uri(), "urn:crabgram:test:gain");
    assert_eq!(Gain::INFO.category(), crabgram::Category::Utility);
}

#[rstest]
fn a_float_range_takes_integer_literals_from_a_macro() {
    let gain = Params::GAIN.as_ref();

    assert_eq!((gain.min(), gain.max()), (-24.0, 12.0));
}
