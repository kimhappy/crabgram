//! Note lengths at a tempo.

use crabgram::Choice;

/// The share of a straight note that a dotted and a triplet note last, in variant order.
const FEELS: [f64; 3] = [1.0, 1.5, 2.0 / 3.0];

/// A note length: seven notes from a whole to a sixty-fourth, each straight, dotted and triplet.
#[derive(Debug, Eq, PartialEq, Hash, Choice)]
#[expect(missing_docs, reason = "each label names its variant")]
pub enum Division {
    #[choice(label = "1/1")]
    Whole,
    #[choice(label = "1/1 D")]
    WholeDotted,
    #[choice(label = "1/1 T")]
    WholeTriplet,
    #[choice(label = "1/2")]
    Half,
    #[choice(label = "1/2 D")]
    HalfDotted,
    #[choice(label = "1/2 T")]
    HalfTriplet,
    #[choice(label = "1/4")]
    Quarter,
    #[choice(label = "1/4 D")]
    QuarterDotted,
    #[choice(label = "1/4 T")]
    QuarterTriplet,
    #[choice(label = "1/8")]
    Eighth,
    #[choice(label = "1/8 D")]
    EighthDotted,
    #[choice(label = "1/8 T")]
    EighthTriplet,
    #[choice(label = "1/16")]
    Sixteenth,
    #[choice(label = "1/16 D")]
    SixteenthDotted,
    #[choice(label = "1/16 T")]
    SixteenthTriplet,
    #[choice(label = "1/32")]
    ThirtySecond,
    #[choice(label = "1/32 D")]
    ThirtySecondDotted,
    #[choice(label = "1/32 T")]
    ThirtySecondTriplet,
    #[choice(label = "1/64")]
    SixtyFourth,
    #[choice(label = "1/64 D")]
    SixtyFourthDotted,
    #[choice(label = "1/64 T")]
    SixtyFourthTriplet,
}

impl Division {
    /// The length in beats: `4 / n` for a `1/n` note, times its feel.
    #[must_use]
    pub const fn beats(self) -> f64 {
        let index = self as usize;
        let note = 1_u32 << (index / FEELS.len());

        4.0 / note as f64 * FEELS[index % FEELS.len()]
    }

    /// The length in seconds at `bpm`.
    #[must_use]
    pub const fn seconds(self, bpm: f32) -> f64 {
        self.beats() * 60.0 / bpm as f64
    }

    /// The length in milliseconds at `bpm`.
    #[must_use]
    pub const fn milliseconds(self, bpm: f32) -> f32 {
        (self.seconds(bpm) * 1000.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const NOTES: usize = 7;

    fn assert_near(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() < tolerance,
            "expected {expected} +- {tolerance}, got {actual}"
        );
    }

    #[rstest]
    fn there_are_seven_notes_in_three_feels() {
        assert_eq!(Division::ALL.len(), NOTES * FEELS.len());
        assert_eq!(
            Division::LABELS,
            [
                "1/1", "1/1 D", "1/1 T", "1/2", "1/2 D", "1/2 T", "1/4", "1/4 D", "1/4 T", "1/8",
                "1/8 D", "1/8 T", "1/16", "1/16 D", "1/16 T", "1/32", "1/32 D", "1/32 T", "1/64",
                "1/64 D", "1/64 T",
            ]
        );
    }

    #[rstest]
    #[case(Division::Quarter, 120.0, 0.5)]
    #[case(Division::WholeDotted, 40.0, 9.0)]
    #[case(Division::SixtyFourthTriplet, 300.0, 1.0 / 120.0)]
    fn known_lengths_in_seconds(
        #[case] division: Division,
        #[case] bpm: f32,
        #[case] seconds: f64,
    ) {
        assert_near(division.seconds(bpm), seconds, 1.0e-9);
    }

    #[rstest]
    fn every_length_is_positive_and_finite() {
        assert!(
            Division::ALL
                .iter()
                .map(|division| division.seconds(120.0))
                .all(|seconds| seconds.is_finite() && seconds > 0.0)
        );
    }

    #[rstest]
    fn dotted_and_triplet_notes_scale_the_straight_one() {
        let (notes, []) = Division::ALL.as_chunks::<{ FEELS.len() }>() else {
            panic!("some note lacks one of the three feels");
        };

        for [straight, dotted, triplet] in notes {
            assert_near(dotted.beats(), straight.beats() * 1.5, 1.0e-12);
            assert_near(triplet.beats(), straight.beats() * 2.0 / 3.0, 1.0e-12);
        }
    }

    #[rstest]
    fn each_straight_note_halves_the_one_before() {
        let straight: Vec<f64> = Division::ALL
            .iter()
            .step_by(FEELS.len())
            .copied()
            .map(Division::beats)
            .collect();

        assert_eq!(straight.len(), NOTES);
        assert_eq!(straight[0], 4.0);
        for &[longer, shorter] in straight.array_windows() {
            assert_eq!(shorter, longer / 2.0);
        }
    }

    #[rstest]
    fn the_longest_is_a_dotted_whole_and_the_shortest_a_sixty_fourth_triplet() {
        let beats = |division: &&Division| division.beats();
        let longest = Division::ALL
            .iter()
            .max_by(|a, b| beats(a).total_cmp(&beats(b)));
        let shortest = Division::ALL
            .iter()
            .min_by(|a, b| beats(a).total_cmp(&beats(b)));

        assert_eq!(longest, Some(&Division::WholeDotted));
        assert_eq!(shortest, Some(&Division::SixtyFourthTriplet));
    }

    #[rstest]
    fn a_division_lasts_its_beats() {
        assert_eq!(Division::Quarter.beats(), 1.0);
        assert_eq!(Division::HalfDotted.beats(), 3.0);
    }

    #[rstest]
    fn a_division_lasts_its_beats_at_the_tempo_in_milliseconds() {
        assert_eq!(Division::Eighth.milliseconds(120.0), 250.0);
    }
}
