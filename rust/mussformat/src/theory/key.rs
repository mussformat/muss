//! Keys: naming, signatures and the spelling of a transposition.

use super::interval::{Interval, between};
use super::pitch::{Alter, Pitch, PitchClass, STEPS, Step, chroma, midi};

/// The mode of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Mode {
    /// `major`.
    Major,
    /// `minor`.
    Minor,
}

impl Mode {
    /// The word: `major` or `minor`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Mode::Major => "major",
            Mode::Minor => "minor",
        }
    }
}

/// A key: tonic and mode. Enough for naming (`A minor`) and for spelling a transposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Key {
    /// The tonic, spelled.
    pub tonic: PitchClass,
    /// Major or minor.
    pub mode: Mode,
}

/// Position on the circle of fifths of the natural steps (C = 0, G = 1, F = −1).
const fn step_fifths(step: Step) -> i64 {
    match step {
        Step::F => -1,
        Step::C => 0,
        Step::G => 1,
        Step::D => 2,
        Step::A => 3,
        Step::E => 4,
        Step::B => 5,
    }
}

/// Key signature as a signed count: +3 is three sharps (A major, F♯ minor), −2 two flats.
pub const fn key_signature(key: Key) -> i64 {
    let fifths = step_fifths(key.tonic.step) + 7 * key.tonic.alter.value() as i64;
    match key.mode {
        Mode::Major => fifths,
        Mode::Minor => fifths - 3,
    }
}

/// The interval to transpose a piece in `key` by `semitones`.
///
/// Of the target tonics that sound `semitones` away (spelled with at most one accidental), the one
/// whose key has the fewest accidentals; the interval is whatever spells the way there. `C` up 1 →
/// `D♭` (5 flats) rather than `C♯` (7 sharps); `C♯` down 1 → `C`, not `B♯` (12 sharps) — a
/// diminished octave is a fine interval when the key it lands in is simple. A tie keeps the flat side.
pub fn interval_in_key(key: Key, semitones: i32) -> Interval {
    let start = Pitch::new(key.tonic.step, key.tonic.alter, 4);
    let target = midi(start) + i64::from(semitones);
    let mut best: Option<(Interval, i64)> = None;
    for step in STEPS {
        for alter in [Alter::Flat, Alter::Natural, Alter::Sharp] {
            let tonic = PitchClass::new(step, alter);
            if i64::from(chroma(tonic)) != target.rem_euclid(12) {
                continue;
            }
            // The octave follows the written step: B♯3 sounds as C4.
            let octave = (target - i64::from(alter.value())).div_euclid(12) - 1;
            // |target| < 2^32, so the octave fits.
            let octave = i32::try_from(octave).unwrap_or(0);
            let iv = between(start, Pitch::new(step, alter, octave));
            let signature = key_signature(Key {
                tonic,
                mode: key.mode,
            });
            if best.is_none_or(|(_, current)| better(signature, current)) {
                best = Some((iv, signature));
            }
        }
    }
    // Every sounding class has a spelling with at most one accidental.
    best.map_or(
        Interval {
            degrees: 0,
            semitones: i64::from(semitones),
        },
        |(iv, _)| iv,
    )
}

/// Fewer accidentals wins; on a tie the flat side (lower signed signature).
fn better(candidate: i64, current: i64) -> bool {
    let (a, b) = (candidate.abs(), current.abs());
    a < b || (a == b && candidate < current)
}

/// The same key: mode and tonic as written (`Gb major` is not `F# major`).
pub fn same_key(a: Key, b: Key) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::super::interval::transpose_pitch_class;
    use super::super::pitch::Step::*;
    use super::super::pitch::tests::pc;
    use super::*;
    use proptest::prelude::*;

    fn key(step: Step, alter: i8, mode: Mode) -> Key {
        Key {
            tonic: pc(step, alter),
            mode,
        }
    }

    #[test]
    fn signatures() {
        assert_eq!(key_signature(key(G, 0, Mode::Major)), 1);
        assert_eq!(key_signature(key(F, 0, Mode::Major)), -1);
        assert_eq!(key_signature(key(A, 0, Mode::Minor)), 0);
        assert_eq!(key_signature(key(F, 1, Mode::Minor)), 3);
        assert_eq!(key_signature(key(B, -1, Mode::Minor)), -5);
    }

    #[test]
    fn the_interval_picks_the_key_with_fewer_accidentals() {
        let c = key(C, 0, Mode::Major);
        let a = key(A, 0, Mode::Major);
        let up = |k: Key, s: i32| transpose_pitch_class(k.tonic, interval_in_key(k, s)).unwrap();
        assert_eq!(up(c, 1), pc(D, -1));
        assert_eq!(up(c, 3), pc(E, -1));
        assert_eq!(up(c, 6), pc(G, -1)); // tritone tie → flat side
        assert_eq!(up(a, 1), pc(B, -1));
        assert_eq!(up(c, 0), pc(C, 0));
        // From a sharp key the simple target wins, whatever the interval.
        let cs = key(C, 1, Mode::Major);
        assert_eq!(up(cs, -1), pc(C, 0));
        assert_eq!(up(cs, 2), pc(E, -1));
        assert_eq!(
            interval_in_key(c, 13),
            Interval {
                degrees: 8,
                semitones: 13
            }
        );
        assert_eq!(
            interval_in_key(c, -11),
            Interval {
                degrees: -6,
                semitones: -11
            }
        );
    }

    #[test]
    fn extreme_semitones_stay_in_range() {
        let c = key(C, 0, Mode::Major);
        assert_eq!(interval_in_key(c, i32::MAX).semitones, i64::from(i32::MAX));
        assert_eq!(interval_in_key(c, i32::MIN).semitones, i64::from(i32::MIN));
    }

    fn mode_arb() -> impl Strategy<Value = Mode> {
        prop_oneof![Just(Mode::Major), Just(Mode::Minor)]
    }

    proptest! {
        #[test]
        fn the_target_key_never_has_more_than_7_accidentals(
            alter in -1i8..=1,
            step in proptest::sample::select(STEPS.to_vec()),
            mode in mode_arb(),
            semitones in -24i32..=24,
        ) {
            let k = key(step, alter, mode);
            let tonic = transpose_pitch_class(k.tonic, interval_in_key(k, semitones)).unwrap();
            let signature = key_signature(Key { tonic, mode });
            prop_assert!(signature.abs() <= 7);
        }

        #[test]
        fn the_chosen_interval_spans_the_semitones(
            alter in -1i8..=1,
            step in proptest::sample::select(STEPS.to_vec()),
            mode in mode_arb(),
            semitones in -24i32..=24,
        ) {
            prop_assert_eq!(interval_in_key(key(step, alter, mode), semitones).semitones, i64::from(semitones));
        }
    }
}
