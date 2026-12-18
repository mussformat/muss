//! The instrument registry (non-normative): instrument ids for the track key `instrument:` and their
//! facts — the strings, frets and named tunings of fretted instruments, the range of keyboards. The
//! data is `spec/instruments.json` (its shape: `spec/instruments.schema.json`), built into the crate.
//!
//! Readers do not use it: they do not resolve instrument ids, except the range of `piano-88`
//! (specification §6.2, [`keyboard_range`](crate::keyboard_range)). Tools use it to pick, describe
//! and set up an instrument (a converter's bass, an editor's tuning menu).

use crate::theory::pitch::{Alter, Pitch, Step, midi};

/// A named tuning of a fretted instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tuning {
    /// The tuning's id within its instrument: `standard`, `drop-d`, `dadgad`.
    pub id: &'static str,
    /// Its name in English.
    pub name: &'static str,
    /// The open strings from the bass string up: the value of the track key `tuning:`.
    pub pitches: &'static [Pitch],
}

/// An instrument of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Instrument {
    /// The id the track key `instrument:` writes: `guitar-6-std`, `piano-88`.
    pub id: &'static str,
    /// The family of its tracks: `fretted`, `keyboard`.
    pub family: &'static str,
    /// Its name in English.
    pub name: &'static str,
    /// Fretted: the number of strings.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub strings: Option<u32>,
    /// Fretted: the number of frets.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub frets: Option<u32>,
    /// Fretted: the named tunings, the default first; empty for other families.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "<[Tuning]>::is_empty"))]
    pub tunings: &'static [Tuning],
    /// Keyboard: the lowest and the highest key.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub range: Option<[Pitch; 2]>,
}

impl Instrument {
    /// The default tuning: the first one (fretted instruments).
    pub fn default_tuning(&self) -> Option<&'static Tuning> {
        self.tunings.first()
    }

    /// The tuning `id` of the instrument.
    pub fn tuning(&self, id: &str) -> Option<&'static Tuning> {
        self.tunings.iter().find(|t| t.id == id)
    }

    /// The range as MIDI numbers, lowest and highest (keyboards): `piano-88` is 21…108.
    pub fn midi_range(&self) -> Option<(i64, i64)> {
        self.range.map(|[low, high]| (midi(low), midi(high)))
    }
}

include!("instruments_table.rs");

/// Every instrument of the registry, in the order of `spec/instruments.json`.
pub fn instruments() -> &'static [Instrument] {
    INSTRUMENTS
}

/// The instrument `id` of the registry: `instrument("bass-4-std")`.
pub fn instrument(id: &str) -> Option<&'static Instrument> {
    INSTRUMENTS.iter().find(|i| i.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::families::keyboard::keyboard_range;

    #[test]
    fn finds_instruments_and_tunings() {
        let bass = instrument("bass-4-std").unwrap();
        assert_eq!(bass.family, "fretted");
        assert_eq!(bass.strings, Some(4));
        let open: alloc::vec::Vec<i64> = bass
            .default_tuning()
            .unwrap()
            .pitches
            .iter()
            .map(|p| midi(*p))
            .collect();
        assert_eq!(open, [28, 33, 38, 43]);
        assert!(bass.midi_range().is_none());
        let guitar = instrument("guitar-6-std").unwrap();
        assert_eq!(guitar.tuning("drop-d").unwrap().pitches[0].step, Step::D);
        assert!(guitar.tuning("nope").is_none());
        assert!(instrument("kazoo").is_none());
        let piano = instrument("piano-88").unwrap();
        assert!(piano.default_tuning().is_none());
        assert_eq!(piano.midi_range(), keyboard_range("piano-88"));
        assert_eq!(instrument("piano-61").unwrap().midi_range(), Some((36, 96)));
        assert_eq!(Alter::Natural, piano.range.unwrap()[0].alter);
    }

    #[test]
    fn every_fretted_instrument_has_its_strings_in_every_tuning() {
        for i in instruments() {
            match i.family {
                "fretted" => {
                    assert!(i.range.is_none() && !i.tunings.is_empty() && i.frets.is_some());
                    for t in i.tunings {
                        assert_eq!(Some(t.pitches.len() as u32), i.strings, "{} {}", i.id, t.id);
                    }
                }
                _ => assert!(i.range.is_some() && i.tunings.is_empty() && i.strings.is_none()),
            }
        }
    }
}
