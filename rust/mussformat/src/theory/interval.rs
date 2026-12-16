//! Intervals with spelling, and transposition that keeps it.

use core::fmt;

use super::pitch::{Alter, Pitch, PitchClass, Step, midi};

/// Interval with spelling: a number of diatonic steps plus a number of semitones.
///
/// `A1` (C → C♯) and `m2` (C → D♭) both span one semitone but spell differently — this is what keeps
/// the spelling through transposition. Directed: negative values go down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Interval {
    /// Diatonic steps: 0 unison, 2 third, 7 octave.
    pub degrees: i64,
    /// Semitones.
    pub semitones: i64,
}

/// Why an interval name does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntervalError {
    /// Not `-?<number><quality>` with a quality of `P M m A AA d dd`.
    Malformed,
    /// The number is 0 or too large.
    BadNumber,
    /// The quality does not exist for the number (`3P`, `5M`).
    ImpossibleQuality,
}

impl fmt::Display for IntervalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            IntervalError::Malformed => "bad interval notation",
            IntervalError::BadNumber => "bad interval number",
            IntervalError::ImpossibleQuality => "the quality is impossible for the number",
        })
    }
}

/// Why a transposition has no result in the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransposeError {
    /// The result would need a triple accidental (`B♯♯ + A1`): `respell` first.
    TripleAccidental {
        /// The step the result lands on.
        step: Step,
        /// The accidental it would need.
        alter: i64,
    },
    /// The result leaves the range of the model's numbers.
    OutOfRange,
}

impl fmt::Display for TransposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransposeError::TripleAccidental { step, alter } => write!(
                f,
                "transposition needs a triple accidental: alter {alter} on {step}"
            ),
            TransposeError::OutOfRange => f.write_str("transposition leaves the range"),
        }
    }
}

/// Perfect simple intervals by degree (unison, fourth, fifth); the rest are major/minor.
const fn is_perfect(simple: i64) -> bool {
    matches!(simple, 0 | 3 | 4)
}

/// Reads the notation used in chord tables: `"1P"`, `"3m"`, `"5d"`, `"9M"`, `"11A"`, `"-3m"`.
pub fn interval(name: &str) -> Result<Interval, IntervalError> {
    let (negative, rest) = match name.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, name),
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let (num, quality) = rest.split_at(digits);
    if digits == 0 || !matches!(quality, "P" | "M" | "m" | "A" | "AA" | "d" | "dd") {
        return Err(IntervalError::Malformed);
    }
    let number: i64 = num.parse().map_err(|_| IntervalError::BadNumber)?;
    if number < 1 {
        return Err(IntervalError::BadNumber);
    }
    let degrees = number - 1;
    let simple = degrees % 7;
    let octaves = degrees / 7;
    let base = octaves
        .checked_mul(12)
        .and_then(|b| b.checked_add(Step::at(simple).natural_semitones()))
        .ok_or(IntervalError::BadNumber)?;
    let offset =
        quality_offset(quality, is_perfect(simple)).ok_or(IntervalError::ImpossibleQuality)?;
    let result = Interval {
        degrees,
        semitones: base + offset,
    };
    Ok(if negative { negate(result) } else { result })
}

fn quality_offset(quality: &str, perfect: bool) -> Option<i64> {
    if perfect {
        match quality {
            "P" => Some(0),
            "A" => Some(1),
            "AA" => Some(2),
            "d" => Some(-1),
            "dd" => Some(-2),
            _ => None,
        }
    } else {
        match quality {
            "M" => Some(0),
            "m" => Some(-1),
            "A" => Some(1),
            "AA" => Some(2),
            "d" => Some(-2),
            "dd" => Some(-3),
            _ => None,
        }
    }
}

/// The interval of no motion.
pub const UNISON: Interval = Interval {
    degrees: 0,
    semitones: 0,
};

/// The same interval in the other direction.
pub const fn negate(iv: Interval) -> Interval {
    Interval {
        degrees: iv.degrees.saturating_neg(),
        semitones: iv.semitones.saturating_neg(),
    }
}

/// The sum of two intervals: `M3 + m3 = P5`.
pub const fn add_intervals(a: Interval, b: Interval) -> Interval {
    Interval {
        degrees: a.degrees.saturating_add(b.degrees),
        semitones: a.semitones.saturating_add(b.semitones),
    }
}

/// Equality of intervals, spelling included.
pub fn same_interval(a: Interval, b: Interval) -> bool {
    a == b
}

/// Interval from `a` up (or down) to `b`, spelling included.
pub const fn between(a: Pitch, b: Pitch) -> Interval {
    Interval {
        degrees: b.step.index() as i64 + 7 * b.octave as i64
            - (a.step.index() as i64 + 7 * a.octave as i64),
        semitones: midi(b) - midi(a),
    }
}

/// Transposes a pitch keeping the spelling: `D♯4 + m2 = E4`, `E♭4 + A1 = E4`, `C4 + A1 = C♯4`.
///
/// Fails when the result would need a triple accidental (e.g. `B♯♯ + A1`): use `respell` first. Such
/// pitches appear only from chains of transpositions, never in real notation.
pub fn transpose_pitch(pitch: Pitch, iv: Interval) -> Result<Pitch, TransposeError> {
    let position = (pitch.step.index() as i64 + 7 * i64::from(pitch.octave))
        .checked_add(iv.degrees)
        .ok_or(TransposeError::OutOfRange)?;
    let octave = position.div_euclid(7);
    let step = Step::at(position);
    let target = midi(pitch)
        .checked_add(iv.semitones)
        .ok_or(TransposeError::OutOfRange)?;
    let octave32 = i32::try_from(octave).map_err(|_| TransposeError::OutOfRange)?;
    let alter = target
        .checked_sub(12 * (octave + 1) + step.natural_semitones())
        .ok_or(TransposeError::OutOfRange)?;
    match Alter::from_value(alter) {
        Some(alter) => Ok(Pitch {
            step,
            alter,
            octave: octave32,
        }),
        None => Err(TransposeError::TripleAccidental { step, alter }),
    }
}

/// Same as [`transpose_pitch`], for a pitch class (the octave is irrelevant to the spelling).
pub fn transpose_pitch_class(pc: PitchClass, iv: Interval) -> Result<PitchClass, TransposeError> {
    let moved = transpose_pitch(Pitch::new(pc.step, pc.alter, 4), iv)?;
    Ok(PitchClass::new(moved.step, moved.alter))
}

/// Removes a double accidental: `F𝄪 → G`, `B𝄫 → A`, `E𝄪 → F♯`. Single accidentals stay as written
/// (`C♭`, `E♯` are legitimate spellings in their keys).
pub fn respell(pc: PitchClass) -> PitchClass {
    let direction = match pc.alter {
        Alter::DoubleSharp => 1,
        Alter::DoubleFlat => -1,
        _ => return pc,
    };
    // A double accidental moved by a step with no semitones always lands within one accidental.
    transpose_pitch_class(
        pc,
        Interval {
            degrees: direction,
            semitones: 0,
        },
    )
    .unwrap_or(pc)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::pitch::tests::{p, pc};
    use super::super::pitch::{Step::*, same_written};
    use super::*;
    use alloc::vec::Vec;
    use proptest::prelude::*;

    fn iv(name: &str) -> Interval {
        interval(name).unwrap()
    }

    /// Simple intervals that keep |alter| ≤ 2 when applied to pitches with |alter| ≤ 1.
    pub(crate) fn simple_intervals() -> Vec<Interval> {
        [
            "1P", "2m", "2M", "3m", "3M", "4P", "4A", "5d", "5P", "6m", "6M", "7m", "7M", "8P",
        ]
        .iter()
        .map(|n| iv(n))
        .collect()
    }

    pub(crate) fn interval_arb() -> impl Strategy<Value = Interval> {
        proptest::sample::select(simple_intervals())
    }

    pub(crate) fn pitch_arb() -> impl Strategy<Value = Pitch> {
        (
            proptest::sample::select(super::super::pitch::STEPS.to_vec()),
            -2i64..=2,
            0i32..=8,
        )
            .prop_map(|(step, alter, octave)| {
                Pitch::new(step, Alter::from_value(alter).unwrap(), octave)
            })
    }

    #[test]
    fn reads_the_table_notation() {
        let d = |degrees, semitones| Interval { degrees, semitones };
        assert_eq!(iv("1P"), d(0, 0));
        assert_eq!(iv("3m"), d(2, 3));
        assert_eq!(iv("5d"), d(4, 6));
        assert_eq!(iv("4A"), d(3, 6));
        assert_eq!(iv("7d"), d(6, 9));
        assert_eq!(iv("9M"), d(8, 14));
        assert_eq!(iv("11A"), d(10, 18));
        assert_eq!(iv("13M"), d(12, 21));
        assert_eq!(iv("-3m"), d(-2, -3));
    }

    #[test]
    fn rejects_malformed_or_impossible_names() {
        for bad in [
            "",
            "3",
            "m3",
            "0P",
            "3P",
            "5M",
            "3x",
            "-",
            "+3m",
            "3mm",
            "99999999999999999999P",
        ] {
            assert!(interval(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn transposition_keeps_spelling() {
        assert_eq!(transpose_pitch(p(C, 0, 4), iv("1A")), Ok(p(C, 1, 4)));
        assert_eq!(transpose_pitch(p(C, 0, 4), iv("2m")), Ok(p(D, -1, 4)));
        assert_eq!(transpose_pitch(p(D, 1, 4), iv("2m")), Ok(p(E, 0, 4)));
        assert_eq!(transpose_pitch(p(E, -1, 4), iv("1A")), Ok(p(E, 0, 4)));
        assert_eq!(transpose_pitch(p(B, 0, 3), iv("2m")), Ok(p(C, 0, 4)));
        assert_eq!(transpose_pitch(p(C, 0, 4), iv("-2M")), Ok(p(B, -1, 3)));
    }

    #[test]
    fn a_triple_accidental_is_an_error() {
        assert_eq!(
            transpose_pitch(p(B, 2, 4), iv("1A")),
            Err(TransposeError::TripleAccidental { step: B, alter: 3 })
        );
        let huge = Interval {
            degrees: i64::MAX,
            semitones: 0,
        };
        assert_eq!(
            transpose_pitch(p(C, 0, 4), huge),
            Err(TransposeError::OutOfRange)
        );
    }

    #[test]
    fn between_is_the_inverse_of_transposition() {
        assert_eq!(between(p(C, 0, 4), p(E, -1, 4)), iv("3m"));
        assert_eq!(between(p(C, 0, 4), p(D, 1, 4)), iv("2A"));
    }

    #[test]
    fn respell_removes_double_accidentals_only() {
        assert_eq!(respell(pc(F, 2)), pc(G, 0));
        assert_eq!(respell(pc(B, -2)), pc(A, 0));
        assert_eq!(respell(pc(E, 2)), pc(F, 1));
        assert_eq!(respell(pc(C, -1)), pc(C, -1));
    }

    proptest! {
        #[test]
        fn transposition_moves_the_sound_by_the_semitones(pitch in pitch_arb(), iv in interval_arb()) {
            prop_assume!(pitch.alter.value().abs() <= 1);
            prop_assert_eq!(midi(transpose_pitch(pitch, iv).unwrap()), midi(pitch) + iv.semitones);
        }

        #[test]
        fn there_and_back_restores_the_written_pitch(pitch in pitch_arb(), iv in interval_arb()) {
            prop_assume!(pitch.alter.value().abs() <= 1);
            let back = transpose_pitch(transpose_pitch(pitch, iv).unwrap(), negate(iv)).unwrap();
            prop_assert!(same_written(back, pitch));
        }

        #[test]
        fn between_a_and_its_transposition_is_the_interval(pitch in pitch_arb(), iv in interval_arb()) {
            prop_assume!(pitch.alter.value().abs() <= 1);
            prop_assert!(same_interval(between(pitch, transpose_pitch(pitch, iv).unwrap()), iv));
        }
    }
}
