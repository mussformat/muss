//! ASCII ids of chords for ids and URLs.
//!
//! ```text
//! id    := root ( '-' typeId )? ( '_' root )?
//! root  := [A-G] ( 'sharp' | 'sharpsharp' | 'b' | 'bb' )?
//! ```
//!
//! `C#m7/G#` → `Csharp-m7_Gsharp`, `Bb7` → `Bb-7`, `C` → `C`. Reversible through the model, not
//! character by character: the type is a table key, so `sus` never turns into `#u#`. Roots are always
//! international letters (never `H`); a sharp is `sharp`, not `s`, because `As`/`Es` read as A♭/E♭ to
//! German and Russian classical readers.
//!
//! Canonical ids stay unique after lowercasing (files on macOS and Windows). The decoder is strict:
//! anything that is not exactly a canonical id gives `None` — no guessing; so does an unspellable
//! chord (`Cb-dim7`).

use alloc::string::String;

use super::chord::{Chord, is_spellable};
use super::chord_types::ChordTypeId;
use super::pitch::{Alter, PitchClass, Step};

/// The id of a chord: `Csharp-m7_Gsharp`.
pub fn chord_to_id(chord: &Chord) -> String {
    let mut out = root_to_id(chord.root);
    if chord.kind != ChordTypeId::Maj {
        out.push('-');
        out.push_str(chord.kind.as_str());
    }
    if let Some(bass) = chord.bass {
        out.push('_');
        out.push_str(&root_to_id(bass));
    }
    out
}

/// The chord of a canonical id, or `None` for anything else (or an unspellable chord).
pub fn chord_from_id(id: &str) -> Option<Chord> {
    let (root, rest) = read_root(id)?;
    let (kind, rest) = match rest.strip_prefix('-') {
        Some(after) => {
            let len = after
                .bytes()
                .take_while(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                .count();
            if len == 0 {
                return None;
            }
            let (kind, rest) = after.split_at(len);
            // `maj` is written by leaving the type out.
            if kind == "maj" {
                return None;
            }
            (ChordTypeId::from_id(kind)?, rest)
        }
        None => (ChordTypeId::Maj, rest),
    };
    let bass = match rest.strip_prefix('_') {
        Some(after) => {
            let (bass, rest) = read_root(after)?;
            if !rest.is_empty() {
                return None;
            }
            Some(bass)
        }
        None if rest.is_empty() => None,
        None => return None,
    };
    let chord = Chord { root, kind, bass };
    is_spellable(&chord).then_some(chord)
}

/// `[A-G]` and an accidental word; what follows must be `-`, `_` or the end, so the longest
/// accidental is the only one that can match.
fn read_root(text: &str) -> Option<(PitchClass, &str)> {
    let step = Step::from_letter(char::from(*text.as_bytes().first()?))?;
    let rest = &text[1..];
    for (word, alter) in [
        ("sharpsharp", Alter::DoubleSharp),
        ("sharp", Alter::Sharp),
        ("bb", Alter::DoubleFlat),
        ("b", Alter::Flat),
    ] {
        if let Some(after) = rest.strip_prefix(word) {
            return Some((PitchClass::new(step, alter), after));
        }
    }
    Some((PitchClass::new(step, Alter::Natural), rest))
}

/// The id of a root: `C`, `Csharp`, `Ebb`.
pub fn root_to_id(pc: PitchClass) -> String {
    let alter = pc.alter.value();
    let sign = if alter > 0 { "sharp" } else { "b" };
    let mut out = String::from(pc.step.as_str());
    for _ in 0..alter.unsigned_abs() {
        out.push_str(sign);
    }
    out
}
