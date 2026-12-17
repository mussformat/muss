//! Pitch with spelling: `D♯` and `E♭` are different written pitches that sound the same. The MIDI
//! number is derived, never stored.

use core::fmt;

/// A natural step: the letter of a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Step {
    /// C.
    C,
    /// D.
    D,
    /// E.
    E,
    /// F.
    F,
    /// G.
    G,
    /// A.
    A,
    /// B.
    B,
}

/// The steps in order, `C D E F G A B`.
pub const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

/// Semitones of the natural steps above C.
const NATURAL_SEMITONES: [i64; 7] = [0, 2, 4, 5, 7, 9, 11];

impl Step {
    /// Position of the step in `C D E F G A B`, 0…6.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The step at a diatonic position; any integer, wraps around.
    pub const fn at(index: i64) -> Step {
        STEPS[index.rem_euclid(7) as usize]
    }

    /// Semitones of the natural step above C: `E` is 4.
    pub const fn natural_semitones(self) -> i64 {
        NATURAL_SEMITONES[self as usize]
    }

    /// The letter: `"C"` … `"B"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Step::C => "C",
            Step::D => "D",
            Step::E => "E",
            Step::F => "F",
            Step::G => "G",
            Step::A => "A",
            Step::B => "B",
        }
    }

    /// The step of an upper-case letter `A`…`G`.
    pub const fn from_letter(letter: char) -> Option<Step> {
        Some(match letter {
            'C' => Step::C,
            'D' => Step::D,
            'E' => Step::E,
            'F' => Step::F,
            'G' => Step::G,
            'A' => Step::A,
            'B' => Step::B,
            _ => return None,
        })
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Accidentals: −2 double flat … +2 double sharp. Wider values appear nowhere in real notation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "i8", into = "i8")
)]
#[repr(i8)]
pub enum Alter {
    /// −2, `𝄫`.
    DoubleFlat = -2,
    /// −1, `♭`.
    Flat = -1,
    /// 0.
    #[default]
    Natural = 0,
    /// +1, `♯`.
    Sharp = 1,
    /// +2, `𝄪`.
    DoubleSharp = 2,
}

impl Alter {
    /// The signed count of semitones.
    pub const fn value(self) -> i8 {
        self as i8
    }

    /// The accidental of a signed count, if it is in −2…2 (`isAlter`).
    pub const fn from_value(value: i64) -> Option<Alter> {
        Some(match value {
            -2 => Alter::DoubleFlat,
            -1 => Alter::Flat,
            0 => Alter::Natural,
            1 => Alter::Sharp,
            2 => Alter::DoubleSharp,
            _ => return None,
        })
    }
}

impl From<Alter> for i8 {
    fn from(alter: Alter) -> i8 {
        alter.value()
    }
}

impl TryFrom<i8> for Alter {
    type Error = &'static str;
    fn try_from(value: i8) -> Result<Alter, Self::Error> {
        Alter::from_value(i64::from(value)).ok_or("an accidental is -2..2")
    }
}

/// Whether `value` is an accidental the model can hold, −2…2.
pub const fn is_alter(value: i64) -> bool {
    Alter::from_value(value).is_some()
}

/// A pitch without octave: what a chord root or a key tonic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PitchClass {
    /// The letter.
    pub step: Step,
    /// The accidental.
    pub alter: Alter,
}

impl PitchClass {
    /// A pitch class of a step and an accidental.
    pub const fn new(step: Step, alter: Alter) -> PitchClass {
        PitchClass { step, alter }
    }
}

/// A pitch: a spelled pitch class and an octave.
///
/// Built with [`Pitch::new`]: the struct is `#[non_exhaustive]` so that a deviation in cents
/// (`requires: microtones`, reserved by the format) can join it without breaking its users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Pitch {
    /// The letter.
    pub step: Step,
    /// The accidental.
    pub alter: Alter,
    /// Scientific octave: C4 is middle C, A4 = 440 Hz by default.
    pub octave: i32,
}

impl Pitch {
    /// A pitch of a step, an accidental and an octave.
    pub const fn new(step: Step, alter: Alter, octave: i32) -> Pitch {
        Pitch {
            step,
            alter,
            octave,
        }
    }
}

/// Sounding class 0…11 (C = 0): `D♯` and `E♭` both give 3.
pub const fn chroma(pc: PitchClass) -> u8 {
    (pc.step.natural_semitones() + pc.alter.value() as i64).rem_euclid(12) as u8
}

/// MIDI number: C4 = 60, A4 = 69. `B♯3` gives 60, `C♭4` gives 59.
pub const fn midi(pitch: Pitch) -> i64 {
    12 * (pitch.octave as i64 + 1) + pitch.step.natural_semitones() + pitch.alter.value() as i64
}

/// Written equality of pitch classes: `D♯ ≠ E♭`.
pub fn same_pitch_class(a: PitchClass, b: PitchClass) -> bool {
    a == b
}

/// Written equality: same step, accidental and octave.
pub fn same_written(a: Pitch, b: Pitch) -> bool {
    a == b
}

/// Sounding equality: same key on a piano (`D♯4 = E♭4`).
pub const fn same_sounding(a: Pitch, b: Pitch) -> bool {
    midi(a) == midi(b)
}

/// The class of a pitch: the octave dropped, the spelling kept.
pub const fn pitch_class_of(pitch: Pitch) -> PitchClass {
    PitchClass {
        step: pitch.step,
        alter: pitch.alter,
    }
}

/// Default spelling of a sounding class when nothing else decides: naturals and sharps.
pub fn sharp_spelling(chroma_value: i64) -> PitchClass {
    let c = chroma_value.rem_euclid(12);
    let natural = |semitones: i64| {
        STEPS
            .iter()
            .copied()
            .find(|s| s.natural_semitones() == semitones)
    };
    match natural(c) {
        Some(step) => PitchClass::new(step, Alter::Natural),
        // Every chroma without a natural is a semitone above one (C♯ D♯ F♯ G♯ A♯).
        None => PitchClass::new(natural(c - 1).unwrap_or(Step::C), Alter::Sharp),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use alloc::vec::Vec;

    pub(crate) const fn p(step: Step, alter: i8, octave: i32) -> Pitch {
        Pitch::new(step, alter_of(alter), octave)
    }

    pub(crate) const fn pc(step: Step, alter: i8) -> PitchClass {
        PitchClass::new(step, alter_of(alter))
    }

    const fn alter_of(value: i8) -> Alter {
        match Alter::from_value(value as i64) {
            Some(a) => a,
            None => panic!("bad alter in a test"),
        }
    }

    use Step::*;

    #[test]
    fn midi_numbers() {
        assert_eq!(midi(p(C, 0, 4)), 60);
        assert_eq!(midi(p(A, 0, 4)), 69);
        assert_eq!(midi(p(B, 1, 3)), 60);
        assert_eq!(midi(p(C, -1, 4)), 59);
        assert_eq!(midi(p(E, 0, 2)), 40);
    }

    #[test]
    fn two_equalities() {
        assert!(same_sounding(p(D, 1, 4), p(E, -1, 4)));
        assert!(!same_written(p(D, 1, 4), p(E, -1, 4)));
        assert_eq!(chroma(pc(D, 1)), chroma(pc(E, -1)));
    }

    #[test]
    fn class_of_a_pitch() {
        assert_eq!(pitch_class_of(p(D, 1, 4)), pc(D, 1));
        assert_eq!(pitch_class_of(p(E, -1, 2)), pc(E, -1));
        assert_ne!(pitch_class_of(p(B, 1, 3)), pitch_class_of(p(C, 0, 4)));
    }

    #[test]
    fn default_spelling() {
        let got: Vec<PitchClass> = [0, 1, 3, 6, 10, 11, -1, 13]
            .iter()
            .map(|&c| sharp_spelling(c))
            .collect();
        assert_eq!(
            got,
            [
                pc(C, 0),
                pc(C, 1),
                pc(D, 1),
                pc(F, 1),
                pc(A, 1),
                pc(B, 0),
                pc(B, 0),
                pc(C, 1)
            ]
        );
    }

    #[test]
    fn steps_and_alters() {
        assert_eq!(Step::at(-1), B);
        assert_eq!(Step::at(7), C);
        assert_eq!(E.index(), 2);
        assert!(is_alter(-2) && is_alter(2) && !is_alter(3));
        assert_eq!(Step::from_letter('G'), Some(G));
        assert_eq!(Step::from_letter('H'), None);
    }
}
