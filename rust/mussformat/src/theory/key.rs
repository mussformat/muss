//! Keys: naming, signatures and the spelling of a transposition.

use super::interval::{Interval, between};
use super::pitch::{Alter, Pitch, PitchClass, STEPS, Step, chroma, midi, sharp_spelling};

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

/// The key of a MIDI key signature (the inverse of [`key_signature`]): `sharps` −7…7 (negative —
/// flats) and the mode. `key_from_signature(-3, false)` is E♭ major, `(3, true)` F♯ minor; `None`
/// outside −7…7.
pub fn key_from_signature(sharps: i8, minor: bool) -> Option<Key> {
    if !(-7..=7).contains(&sharps) {
        return None;
    }
    // The tonic's place on the circle of fifths, counted from F: F C G D A E B, then sharps.
    let place = i64::from(sharps) + if minor { 3 } else { 0 } + 1;
    let tonic = PitchClass::new(
        SHARP_ORDER[place.rem_euclid(7) as usize],
        Alter::from_value(place.div_euclid(7))?,
    );
    let mode = if minor { Mode::Minor } else { Mode::Major };
    Some(Key { tonic, mode })
}

/// The steps a signature alters, in order: sharps `F C G D A E B`, flats the other way.
const SHARP_ORDER: [Step; 7] = [
    Step::F,
    Step::C,
    Step::G,
    Step::D,
    Step::A,
    Step::E,
    Step::B,
];

/// The spelling of chroma `c` (0…11) by the key's scale: its seven steps with the signature's
/// accidentals (beyond seven, a step takes a second one), and in a minor key the raised seventh,
/// the leading tone. `None` when `c` is outside them.
fn in_key(c: i64, key: Key) -> Option<PitchClass> {
    let sig = key_signature(key);
    let of = |step: Step, alter: i64| {
        let alter = Alter::from_value(alter)?;
        let pc = PitchClass::new(step, alter);
        (i64::from(chroma(pc)) == c).then_some(pc)
    };
    let found = STEPS.iter().find_map(|&step| {
        let place = SHARP_ORDER.iter().position(|s| *s == step).unwrap_or(0) as i64;
        let alter = if sig >= 0 {
            // Sharps reach the step at its place in F C G D A E B, then 7 places later again.
            (sig - place + 6).div_euclid(7)
        } else {
            -((-sig - (6 - place) + 6).div_euclid(7))
        };
        of(step, alter)
    });
    found.or_else(|| {
        let leading = (i64::from(chroma(key.tonic)) + 11).rem_euclid(12);
        if key.mode != Mode::Minor || c != leading {
            return None;
        }
        let step = Step::at(key.tonic.step.index() as i64 + 6);
        let alter = (c - step.natural_semitones() + 6).rem_euclid(12) - 6;
        of(step, alter)
    })
}

/// Chroma `c` with flats: a natural, else the step above lowered.
fn flat_spelling(c: i64) -> PitchClass {
    let sharp = sharp_spelling(c);
    if sharp.alter == Alter::Natural {
        return sharp;
    }
    PitchClass::new(Step::at(sharp.step.index() as i64 + 1), Alter::Flat)
}

/// MIDI note `number` (60 is `C4`) as a spelled pitch, `midi(spell_midi(n, key)) == n`.
///
/// In a key: a note of the key's scale is spelled as the scale spells it (`F#` in D major, `Bb` in F
/// major, `Cb` in G♭ major, `E#` in C♯ major), in a minor key the leading tone as the raised seventh
/// (`G#` in A minor, `C#` in D minor); any other note with sharps in a key of sharps or none (C major,
/// A minor), with flats in a key of flats (`Db` in E♭ major). Without a key: sharps (`C#`, `D#`, `F#`,
/// `G#`, `A#`). The octave follows the written step: 71 in G♭ major is `Cb5`, 60 is never `B#3` here
/// unless the key spells it so (C♯ major).
pub fn spell_midi(number: i32, key: Option<&Key>) -> Pitch {
    let n = i64::from(number);
    let c = n.rem_euclid(12);
    let class = key
        .and_then(|k| in_key(c, *k))
        .unwrap_or_else(|| match key {
            Some(k) if key_signature(*k) < 0 => flat_spelling(c),
            _ => sharp_spelling(c),
        });
    let octave =
        (n - class.step.natural_semitones() - i64::from(class.alter.value())).div_euclid(12) - 1;
    // |n| < 2^31, so the octave fits.
    Pitch::new(class.step, class.alter, octave as i32)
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

    fn spelled(n: i32, k: Option<Key>) -> alloc::string::String {
        let p = spell_midi(n, k.as_ref());
        let alter = match p.alter.value() {
            -2 => "bb",
            -1 => "b",
            1 => "#",
            2 => "##",
            _ => "",
        };
        alloc::format!("{}{alter}{}", p.step.as_str(), p.octave)
    }

    #[test]
    fn midi_numbers_spelled_in_a_key() {
        assert_eq!(spelled(60, None), "C4");
        assert_eq!(spelled(61, None), "C#4");
        assert_eq!(spelled(0, None), "C-1");
        assert_eq!(spelled(-1, None), "B-2");
        let some = |step, alter, mode| Some(key(step, alter, mode));
        assert_eq!(spelled(66, some(D, 0, Mode::Major)), "F#4");
        assert_eq!(spelled(70, some(F, 0, Mode::Major)), "Bb4");
        assert_eq!(spelled(61, some(E, -1, Mode::Major)), "Db4");
        assert_eq!(spelled(61, some(C, 0, Mode::Major)), "C#4");
        assert_eq!(spelled(68, some(A, 0, Mode::Minor)), "G#4");
        assert_eq!(spelled(61, some(D, 0, Mode::Minor)), "C#4");
        assert_eq!(spelled(70, some(D, 0, Mode::Minor)), "Bb4");
        assert_eq!(spelled(71, some(G, -1, Mode::Major)), "Cb5");
        assert_eq!(spelled(60, some(C, 1, Mode::Major)), "B#3");
        assert_eq!(spelled(65, some(C, 1, Mode::Major)), "E#4");
        // G# minor: the leading tone is F double sharp.
        assert_eq!(spelled(67, some(G, 1, Mode::Minor)), "F##4");
        // A key beyond seven sharps: the step takes a second one.
        assert_eq!(spelled(67, some(G, 1, Mode::Major)), "F##4");
        assert_eq!(spelled(62, some(A, -1, Mode::Minor)), "D4");
        assert_eq!(spelled(64, some(F, 0, Mode::Minor)), "E4");
        assert_eq!(spelled(64, some(F, -1, Mode::Minor)), "Fb4");
    }

    proptest! {
        #[test]
        fn spelling_a_midi_number_keeps_it(
            n in -200i32..=327,
            step in prop::sample::select(STEPS.to_vec()),
            alter in -2i8..=2,
            minor in any::<bool>(),
            keyed in any::<bool>(),
        ) {
            let k = keyed.then(|| key(step, alter, if minor { Mode::Minor } else { Mode::Major }));
            let p = spell_midi(n, k.as_ref());
            prop_assert_eq!(midi(p), i64::from(n));
            prop_assert!(p.alter.value().abs() <= 2);
            if k.is_none() {
                prop_assert!(p.alter == Alter::Natural || p.alter == Alter::Sharp);
            }
        }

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
