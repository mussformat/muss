//! Roman numerals (specification, Appendix E, non-normative): a chord by its place in a key — `I`,
//! `vi`, `V7`, `bVII`, `ii7`, `vii°`, `Imaj7`, `iiø7`.
//!
//! The root is the degree of the NATURAL scale of the key's mode (major; natural minor), moved by the
//! accidental; the quality comes from the case and the suffix. So `V` in A minor is `E` and `VII` is
//! `G`: `i VII VI V` and `i iv V i` need no harmonic minor. The spelling follows from spelled
//! intervals: `bVII` in G is `F`, not `E♯`.

use alloc::string::String;
use core::fmt;

use super::chord::{Chord, is_spellable};
use super::chord_types::ChordTypeId;
use super::interval::{Interval, interval, respell, transpose_pitch_class};
use super::key::{Key, Mode};
use super::pitch::{Alter, PitchClass};
use crate::js;

/// A numeral as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Numeral {
    /// The degree of the scale, 1 to 7.
    pub degree: u8,
    /// Chromatic shift of the root: `bVII` is a flat. Never a double accidental.
    pub alter: Alter,
    /// The type (`type` in the reference model).
    #[cfg_attr(feature = "serde", serde(rename = "type"))]
    pub kind: ChordTypeId,
}

/// Why a numeral does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum NumeralErrorCode {
    /// Nothing but whitespace.
    Empty,
    /// No numeral from I to VII in one case.
    UnknownDegree,
    /// A suffix that is not in the table, or not for this case.
    UnknownSuffix,
}

impl NumeralErrorCode {
    /// The code as written in data.
    pub const fn as_str(self) -> &'static str {
        match self {
            NumeralErrorCode::Empty => "empty",
            NumeralErrorCode::UnknownDegree => "unknown-degree",
            NumeralErrorCode::UnknownSuffix => "unknown-suffix",
        }
    }
}

/// A failure as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NumeralError {
    /// What is wrong.
    pub code: NumeralErrorCode,
    /// Offset of the offending part in the trimmed input, in code points.
    pub offset: usize,
    /// Its length in code points.
    pub length: usize,
}

impl fmt::Display for NumeralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at {}+{}",
            self.code.as_str(),
            self.offset,
            self.length
        )
    }
}

struct SuffixRow {
    /// The first spelling is the printed one.
    suffixes: &'static [&'static str],
    upper: Option<ChordTypeId>,
    lower: Option<ChordTypeId>,
}

const fn row(
    suffixes: &'static [&'static str],
    upper: Option<ChordTypeId>,
    lower: Option<ChordTypeId>,
) -> SuffixRow {
    SuffixRow {
        suffixes,
        upper,
        lower,
    }
}

/// Every type appears once, so printing is unambiguous.
const SUFFIXES: [SuffixRow; 17] = {
    use ChordTypeId::*;
    [
        row(&[""], Some(Maj), Some(Min)),
        row(&["5"], Some(Five), None),
        row(&["+"], Some(Aug), None),
        row(&["°", "o"], None, Some(Dim)),
        row(&["°7", "o7"], None, Some(Dim7)),
        row(&["ø7", "ø"], None, Some(Min7Flat5)),
        row(&["6"], Some(Six), Some(Min6)),
        row(&["7"], Some(Seven), Some(Min7)),
        row(&["maj7"], Some(Maj7), Some(MinMaj7)),
        row(&["9"], Some(Nine), Some(Min9)),
        row(&["maj9"], Some(Maj9), Some(MinMaj9)),
        row(&["11"], Some(Eleven), Some(Min11)),
        row(&["13"], Some(Thirteen), None),
        row(&["add9"], Some(Add9), Some(MinAdd9)),
        row(&["sus2"], Some(Sus2), None),
        row(&["sus4"], Some(Sus4), None),
        row(&["7sus4"], Some(SevenSus4), None),
    ]
};

const ROMANS: [(&str, &str); 7] = [
    ("I", "i"),
    ("II", "ii"),
    ("III", "iii"),
    ("IV", "iv"),
    ("V", "v"),
    ("VI", "vi"),
    ("VII", "vii"),
];

/// Reads a numeral; whitespace around it is trimmed.
pub fn parse_numeral(input: &str) -> Result<Numeral, NumeralError> {
    let text = js::trim(input);
    let fail = |code, offset, length| NumeralError {
        code,
        offset,
        length,
    };
    let Some(first) = text.chars().next() else {
        return Err(fail(NumeralErrorCode::Empty, 0, 0));
    };
    let (alter, start, rest) = match first {
        'b' | '♭' => (Alter::Flat, 1, &text[first.len_utf8()..]),
        '#' | '♯' => (Alter::Sharp, 1, &text[first.len_utf8()..]),
        _ => (Alter::Natural, 0, text),
    };
    // The longest numeral first, so `VII` is not read as `V` + `II`.
    let found = (1..=7u8)
        .zip(ROMANS)
        .flat_map(|(degree, (upper, lower))| [(degree, upper, true), (degree, lower, false)])
        .filter(|(_, roman, _)| rest.starts_with(roman))
        .max_by_key(|(_, roman, _)| roman.len());
    let Some((degree, roman, upper)) = found else {
        let length = rest.chars().count().max(1);
        return Err(fail(NumeralErrorCode::UnknownDegree, start, length));
    };
    let suffix = &rest[roman.len()..];
    // Mixed case (`Vi`, `vI`) is neither: the case is the quality.
    if suffix.starts_with(['I', 'V', 'i', 'v']) {
        let length = roman.len() + 1;
        return Err(fail(NumeralErrorCode::UnknownDegree, start, length));
    }
    SUFFIXES
        .iter()
        .find(|r| r.suffixes.contains(&suffix))
        .and_then(|r| if upper { r.upper } else { r.lower })
        .map(|kind| Numeral {
            degree,
            alter,
            kind,
        })
        .ok_or_else(|| {
            let length = suffix.chars().count();
            fail(NumeralErrorCode::UnknownSuffix, start + roman.len(), length)
        })
}

/// The canonical spelling: `b` for a flat, `#` for a sharp, `°` and `ø7`. `None` for a chord type
/// without a numeral, a degree outside 1 to 7 or a double accidental.
pub fn print_numeral(n: &Numeral) -> Option<String> {
    let row = SUFFIXES
        .iter()
        .find(|r| r.upper == Some(n.kind) || r.lower == Some(n.kind))?;
    let (upper, lower) = ROMANS.get(usize::from(n.degree).checked_sub(1)?)?;
    let mut out = String::from(match n.alter {
        Alter::Flat => "b",
        Alter::Natural => "",
        Alter::Sharp => "#",
        Alter::DoubleFlat | Alter::DoubleSharp => return None,
    });
    out.push_str(if row.upper == Some(n.kind) {
        upper
    } else {
        lower
    });
    out.push_str(row.suffixes[0]);
    Some(out)
}

/// Whether a chord type has a numeral.
pub fn has_numeral(kind: ChordTypeId) -> bool {
    SUFFIXES
        .iter()
        .any(|r| r.upper == Some(kind) || r.lower == Some(kind))
}

/// The interval from the tonic to a degree of the natural scale.
fn degree_interval(mode: Mode, degree: u8) -> Option<Interval> {
    let scale = match mode {
        Mode::Major => ["1P", "2M", "3M", "4P", "5P", "6M", "7M"],
        Mode::Minor => ["1P", "2M", "3m", "4P", "5P", "6m", "7m"],
    };
    interval(scale.get(usize::from(degree).checked_sub(1)?)?).ok()
}

/// The degree of the key's natural scale: `scale_degree(A minor, 7)` is `G`. `None` outside 1 to 7, and
/// for a tonic whose scale needs a triple accidental.
pub fn scale_degree(key: Key, degree: u8) -> Option<PitchClass> {
    transpose_pitch_class(key.tonic, degree_interval(key.mode, degree)?).ok()
}

/// The chord of a numeral in a key: `V7` in E♭ minor is `B♭7`, `bVII` in G is `F`. A root that needs a
/// double accidental is respelled (`bIII` in B♭ minor is D♭♭ → C); a chord whose tones would not fit
/// the model takes the natural name of its root (`C♭dim7` → `Bdim7`). `None` when nothing spells it.
pub fn chord_of_numeral(key: Key, n: &Numeral) -> Option<Chord> {
    let shift = Interval {
        degrees: 0,
        semitones: i64::from(n.alter.value()),
    };
    let natural = scale_degree(key, n.degree)?;
    // The 6th of D♭ minor is B♭♭: a flat on it fits the model only from its simple name, A.
    let triple = (natural.alter.value() + n.alter.value()).abs() > 2;
    let degree = if triple { respell(natural) } else { natural };
    let written = transpose_pitch_class(degree, shift).ok()?;
    let respelled = respell(written);
    [
        Some(written),
        Some(respelled),
        enharmonic_natural(respelled),
    ]
    .into_iter()
    .flatten()
    .filter(|root| root.alter.value().abs() <= 1)
    .map(|root| Chord::new(root, n.kind))
    .find(is_spellable)
}

/// `E♯ → F`, `C♭ → B`; otherwise `None`.
fn enharmonic_natural(pc: PitchClass) -> Option<PitchClass> {
    let degrees = i64::from(pc.alter.value().signum());
    if degrees == 0 {
        return None;
    }
    let other = transpose_pitch_class(
        pc,
        Interval {
            degrees,
            semitones: 0,
        },
    )
    .ok()?;
    (other.alter == Alter::Natural).then_some(other)
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use alloc::vec::Vec;

    use super::*;
    use crate::theory::chord_id::chord_to_id;
    use crate::theory::chord_types::CHORD_TYPES;

    fn play(key: &str, numerals: &str) -> Vec<String> {
        let key = crate::parse_key(key).unwrap();
        numerals
            .split(' ')
            .map(|n| chord_to_id(&chord_of_numeral(key, &parse_numeral(n).unwrap()).unwrap()))
            .collect()
    }

    #[test]
    fn golden_progressions() {
        assert_eq!(play("C major", "I V vi IV"), ["C", "G", "A-m", "F"]);
        assert_eq!(play("G major", "I bVII IV I"), ["G", "F", "C", "G"]);
        assert_eq!(play("A minor", "i VII VI V"), ["A-m", "G", "F", "E"]);
        assert_eq!(play("Bb minor", "bIII"), ["C"]);
        assert_eq!(play("Gb major", "bvii°7"), ["E-dim7"]);
        assert_eq!(play("Db minor", "VI bVI"), ["A", "Ab"]);
        assert_eq!(play("Gb minor", "bIII bVI"), ["Ab", "Db"]);
        assert_eq!(play("G# major", "#VII"), ["Gsharp"]);
    }

    #[test]
    fn errors_say_where() {
        let error = |text| parse_numeral(text).unwrap_err().to_string();
        assert_eq!(error(" "), "empty at 0+0");
        assert_eq!(error("b"), "unknown-degree at 1+1");
        assert_eq!(error("♭Vi"), "unknown-degree at 1+2");
        assert_eq!(error("V7b9"), "unknown-suffix at 1+3");
        assert_eq!(error("vi+"), "unknown-suffix at 2+1");
    }

    #[test]
    fn every_numeral_prints_reads_back_and_spells_in_every_key() {
        let mut keys = Vec::new();
        for step in "ABCDEFG".chars() {
            for sign in ["", "b", "#"] {
                for mode in ["major", "minor"] {
                    keys.push(crate::parse_key(&alloc::format!("{step}{sign} {mode}")).unwrap());
                }
            }
        }
        for kind in CHORD_TYPES
            .map(|r| r.id)
            .into_iter()
            .filter(|k| has_numeral(*k))
        {
            for degree in 1..=7 {
                for alter in [Alter::Flat, Alter::Natural, Alter::Sharp] {
                    let n = Numeral {
                        degree,
                        alter,
                        kind,
                    };
                    assert_eq!(parse_numeral(&print_numeral(&n).unwrap()), Ok(n));
                    for key in &keys {
                        assert!(chord_of_numeral(*key, &n).is_some(), "{n:?} in {key:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_has_no_numeral() {
        let n = |degree, alter, kind| {
            print_numeral(&Numeral {
                degree,
                alter,
                kind,
            })
        };
        assert_eq!(n(0, Alter::Natural, ChordTypeId::Maj), None);
        assert_eq!(n(8, Alter::Natural, ChordTypeId::Maj), None);
        assert_eq!(n(1, Alter::DoubleFlat, ChordTypeId::Maj), None);
        let altered = ChordTypeId::from_id("7sharp9").unwrap();
        assert_eq!(n(5, Alter::Natural, altered), None);
        assert!(!has_numeral(altered));
        let key = crate::parse_key("C major").unwrap();
        assert_eq!(scale_degree(key, 0), None);
        assert_eq!(scale_degree(key, 8), None);
    }
}
