//! Chords as data: a spelled root, a type from the closed table, an optional bass.

use alloc::vec::Vec;

use super::chord_types::ChordTypeId;
use super::interval::{Interval, TransposeError, interval, transpose_pitch_class};
use super::pitch::PitchClass;

/// A chord symbol as data: spelled root, a type from the closed table, optional bass.
/// `C#m7/G#` is `{ root: C♯, kind: m7, bass: G♯ }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Chord {
    /// The root, spelled.
    pub root: PitchClass,
    /// The type (`type` in the reference model).
    #[cfg_attr(feature = "serde", serde(rename = "type"))]
    pub kind: ChordTypeId,
    /// The bass after `/`, if any.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub bass: Option<PitchClass>,
}

impl Chord {
    /// A chord without a bass.
    pub const fn new(root: PitchClass, kind: ChordTypeId) -> Chord {
        Chord {
            root,
            kind,
            bass: None,
        }
    }
}

/// Spelled chord tones from the root up, bass excluded: `C#m7` → `C♯ E G♯ B`.
///
/// Total on spellable chords ([`is_spellable`]); `parse_chord` and `chord_from_id` never return any
/// other.
pub fn chord_tones(chord: &Chord) -> Result<Vec<PitchClass>, TransposeError> {
    chord_intervals(chord.kind)
        .into_iter()
        .map(|iv| transpose_pitch_class(chord.root, iv))
        .collect()
}

/// Whether every tone fits the model's accidentals (|alter| ≤ 2). `C♭dim7` does not: its seventh is
/// B♭♭♭. Such a chord has a symbol but no notes, so the core refuses it at its doors.
pub fn is_spellable(chord: &Chord) -> bool {
    chord_tones(chord).is_ok()
}

/// The intervals of a type from the root up.
pub fn chord_intervals(kind: ChordTypeId) -> Vec<Interval> {
    // The table's names are well formed (tested), so nothing is dropped.
    kind.row()
        .intervals
        .split(' ')
        .filter_map(|name| interval(name).ok())
        .collect()
}

/// Transposes root and bass by a spelled interval: `C#m7/G# + m2 = Dm7/A`.
///
/// Fails when the result is not spellable (`Cdim7 − A1` would be `C♭dim7`): pick another interval
/// or `respell`.
pub fn transpose_chord(chord: &Chord, iv: &Interval) -> Result<Chord, TransposeError> {
    let root = transpose_pitch_class(chord.root, *iv)?;
    let bass = match chord.bass {
        Some(bass) => Some(transpose_pitch_class(bass, *iv)?),
        None => None,
    };
    let result = Chord {
        root,
        kind: chord.kind,
        bass,
    };
    chord_tones(&result)?;
    Ok(result)
}

/// Written equality of chords: `C#` and `Db` differ.
pub fn same_chord(a: &Chord, b: &Chord) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::super::chord_types::CHORD_TYPES;
    use super::*;

    #[test]
    fn every_table_interval_reads() {
        for row in &CHORD_TYPES {
            for name in row.intervals.split(' ') {
                assert!(interval(name).is_ok(), "{}: {name}", row.id);
            }
            assert_eq!(
                chord_intervals(row.id).len(),
                row.intervals.split(' ').count()
            );
        }
    }
}
