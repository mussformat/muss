//! The seam of instrument families. The bar is common to every family — frame, durations, tuplets,
//! rests, chords, voices and their labels, `( )` groups, `{ }` effects — and only the ATOM (how one
//! note is written) and its techniques belong to the family: `2.1` on a neck, `F#4` on keys, `sn` in
//! a kit. A family module reads and prints its atoms; the common reader finds where an atom starts
//! and ends.
//!
//! A family the reader has no module for is OPAQUE ([`OpaqueFamily`]): its atoms and techniques are
//! kept as text, the bar lengths, repeats and the skeleton are still checked, print is the identity.
//!
//! Positions handed to a family are byte offsets into the bar line; issues count code points.

use alloc::string::String;
use alloc::vec::Vec;

use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};
use super::source::{LineFail, issue_at, span_of};
use super::types::{OpaqueNote, SongBeat, SongTrack, WorkNote};
use crate::fretted::stroke::Direction;
use crate::js;

/// `{ key n … }` as lexed by the common reader: a name (`b`, `x-acme-glide`) and its numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct RawEffect {
    /// The name.
    pub key: String,
    /// Its numbers (up to 3 + 3 digits each).
    pub args: Vec<f64>,
    /// Byte offset of the name in the bar line.
    pub at: usize,
    /// Byte offset after the effect.
    pub end: usize,
}

impl RawEffect {
    /// The effect as written: `b 1.5`.
    pub fn text(&self) -> String {
        let mut out = self.key.clone();
        for a in &self.args {
            out.push(' ');
            out.push_str(&js::number(*a));
        }
        out
    }
}

/// One atom as found by the common reader: `text[at..end]`, then its `{…}` effects.
#[derive(Debug, Clone, PartialEq)]
pub struct AtomScan<'a> {
    /// The whole bar line.
    pub text: &'a str,
    /// Byte offset of the atom.
    pub at: usize,
    /// Byte offset after the atom.
    pub end: usize,
    /// Its effects.
    pub effects: Vec<RawEffect>,
    /// Byte offset after the atom and its `{…}`.
    pub after: usize,
}

/// Issues a family reports: [`fail`](FamilyIssues::fail) stops the line (an error, returned as
/// `Err`), [`warn`](FamilyIssues::warn) goes on.
#[derive(Debug)]
pub struct FamilyIssues<'a> {
    line: usize,
    text: &'a str,
    issues: &'a mut Vec<SongIssue>,
}

impl<'a> FamilyIssues<'a> {
    /// Issues of the bar line `text` on line `line`, warnings pushed to `issues`.
    pub fn new(line: usize, text: &'a str, issues: &'a mut Vec<SongIssue>) -> FamilyIssues<'a> {
        FamilyIssues { line, text, issues }
    }

    /// The failure of the line at bytes `start..end`.
    pub fn fail(
        &self,
        code: SongIssueCode,
        start: usize,
        end: usize,
        args: SongIssueArgs,
        hint: Option<String>,
    ) -> LineFail {
        LineFail {
            issue: issue_at(code, span_of(self.line, self.text, start, end), args, hint),
        }
    }

    /// A warning at bytes `start..end`; the line reads on.
    pub fn warn(
        &mut self,
        code: SongIssueCode,
        start: usize,
        end: usize,
        args: SongIssueArgs,
        hint: Option<String>,
    ) {
        let issue = issue_at(code, span_of(self.line, self.text, start, end), args, hint);
        self.issues.push(issue);
    }
}

/// The strength of a note, for every family: `acc` — an accent; `vel N` — the exact strength,
/// 1–127 as MIDI velocity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NoteStrength {
    /// `acc`.
    pub accent: bool,
    /// `vel N`.
    pub velocity: Option<u32>,
}

/// The names of the strength techniques.
pub const STRENGTH_KEYS: [&str; 2] = ["acc", "vel"];

/// Reads `acc` or `vel N`.
pub fn read_strength(f: &RawEffect, io: &FamilyIssues<'_>) -> Result<NoteStrength, LineFail> {
    let bad = |hint: Option<&str>| {
        io.fail(
            SongIssueCode::BadEffect,
            f.at,
            f.end,
            SongIssueArgs::new().with("effect", f.key.as_str()),
            hint.map(String::from),
        )
    };
    if f.key == "acc" {
        if !f.args.is_empty() {
            return Err(bad(None));
        }
        return Ok(NoteStrength {
            accent: true,
            velocity: None,
        });
    }
    match f.args.as_slice() {
        [n] if js::floor(*n) == *n && (1.0..=127.0).contains(n) => Ok(NoteStrength {
            accent: false,
            velocity: Some(*n as u32),
        }),
        _ => Err(bad(Some("vel 96"))),
    }
}

/// `acc`, `vel N`.
pub fn print_strength(accent: bool, velocity: Option<u32>) -> Vec<String> {
    let mut out = Vec::new();
    if accent {
        out.push(String::from("acc"));
    }
    if let Some(v) = velocity {
        out.push(alloc::format!("vel {v}"));
    }
    out
}

/// What a family reads from an atom: the note and the beat techniques written on it.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteRead {
    /// The note.
    pub note: WorkNote,
    /// Techniques of the beat written on the note (`bd`).
    pub beat_effects: Vec<RawEffect>,
}

/// The beat without its duration: what a family builds from notes and beat techniques.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BeatBody {
    /// The notes, in the family's order.
    pub notes: Vec<WorkNote>,
    /// `bd`/`bu`.
    pub brush: Option<Direction>,
    /// `sd`/`su`.
    pub pick: Option<Direction>,
    /// Beat techniques of other families, as written.
    pub effects: Vec<String>,
}

/// An instrument family's module: how its atoms read and print.
pub trait SongFamily: Sync {
    /// The `family:` name of the track.
    fn id(&self) -> &str;
    /// Track keys of the family besides `family`, `instrument`, `voices`; others are warned.
    fn track_keys(&self) -> &[&str] {
        &[]
    }
    /// Track keys the family cannot do without (`keyboard`: `voices`).
    fn required_track_keys(&self) -> &[&str] {
        &[]
    }
    /// The voice labels `voices:` may use (`keyboard`: the hands); `None` — any slug.
    fn voice_labels(&self) -> Option<&[&str]> {
        None
    }
    /// May a note (not `(` and not the rest `r`) start at byte `at` of `text`?
    fn starts_note(&self, text: &str, at: usize) -> bool;
    /// Reads one atom with its effects.
    fn note(
        &self,
        scan: &AtomScan<'_>,
        track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<NoteRead, LineFail>;
    /// Is `key` a technique of the beat (goes after `)` of a group)?
    fn is_beat_effect(&self, key: &str) -> bool;
    /// Builds the beat: orders and checks its notes, reads the beat techniques. `span`: the bytes of
    /// the beat.
    fn beat(
        &self,
        notes: Vec<WorkNote>,
        effects: &[RawEffect],
        span: (usize, usize),
        track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<BeatBody, LineFail>;
    /// Puts the notes of one beat in the family's canonical order: the order [`beat`](Self::beat)
    /// gives the model and the printer writes. A stable sort; the default (an opaque family) keeps
    /// the notes as written. [`sort_beat_notes`] finds the module by its family name.
    fn order_notes(&self, _notes: &mut [WorkNote]) {}
    /// The atom of `note` and its techniques, then `beat_effects`, in canonical order.
    fn print_note(&self, note: &WorkNote, track: &SongTrack, beat_effects: &[String]) -> String;
    /// Whether ties are checked ([`continues`](SongFamily::continues) is meaningful).
    fn checks_ties(&self) -> bool {
        false
    }
    /// A tie continues `prev` — a note of the previous beat of its voice — when it is the same key,
    /// string and fret, pitch…
    fn continues(&self, _note: &WorkNote, _prev: &WorkNote) -> bool {
        false
    }
    /// How a note is named in an issue (`fretted`: `string`, `fret`; `keyboard`: `pitch`).
    fn note_args(&self, _note: &WorkNote, _track: &SongTrack) -> SongIssueArgs {
        SongIssueArgs::new()
    }
    /// Beat techniques in canonical order, as written in `{ }`.
    fn print_beat_effects(&self, beat: &SongBeat) -> Vec<String>;
}

/// Bytes that never belong to an atom (`muss.ebnf`, atom-char; `=`).
fn not_atom(c: u8) -> bool {
    matches!(
        c,
        b' ' | b'\t' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'|' | b'&' | b':' | b'='
    )
}

/// End of the atom that starts at `at` (exclusive): the first byte that cannot be in an atom.
pub fn atom_end(text: &str, at: usize) -> usize {
    let b = text.as_bytes();
    let mut k = at;
    while k < b.len() && !not_atom(b[k]) {
        k += 1;
    }
    k
}

/// The reader of a family without a module: everything is kept as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueFamily {
    /// The family name.
    pub id: String,
}

impl OpaqueFamily {
    /// The opaque reader of family `id`.
    pub fn new(id: &str) -> OpaqueFamily {
        OpaqueFamily { id: id.into() }
    }
}

impl SongFamily for OpaqueFamily {
    fn id(&self) -> &str {
        &self.id
    }

    fn starts_note(&self, text: &str, at: usize) -> bool {
        let b = text.as_bytes();
        let end = atom_end(text, at);
        end > at && b.get(end) != Some(&b'=') && b.get(end) != Some(&b':') && b[at] != b'#'
    }

    fn note(
        &self,
        scan: &AtomScan<'_>,
        _track: &SongTrack,
        _io: &mut FamilyIssues<'_>,
    ) -> Result<NoteRead, LineFail> {
        Ok(NoteRead {
            note: WorkNote::Opaque(OpaqueNote {
                atom: scan.text.get(scan.at..scan.end).unwrap_or_default().into(),
                effects: scan.effects.iter().map(RawEffect::text).collect(),
            }),
            beat_effects: Vec::new(),
        })
    }

    fn is_beat_effect(&self, _key: &str) -> bool {
        true
    }

    fn beat(
        &self,
        notes: Vec<WorkNote>,
        effects: &[RawEffect],
        _span: (usize, usize),
        _track: &SongTrack,
        _io: &mut FamilyIssues<'_>,
    ) -> Result<BeatBody, LineFail> {
        Ok(BeatBody {
            notes,
            effects: effects.iter().map(RawEffect::text).collect(),
            ..BeatBody::default()
        })
    }

    /// The atom and its techniques. An opaque reader cannot tell a note's techniques from the
    /// beat's, so a single note with beat techniques prints as a group of one, `(sn){roll}`: in the
    /// note's braces they would read back as the note's.
    fn print_note(&self, note: &WorkNote, track: &SongTrack, beat_effects: &[String]) -> String {
        match note {
            WorkNote::Opaque(n) => {
                let atom = if n.effects.is_empty() {
                    n.atom.clone()
                } else {
                    alloc::format!("{}{{{}}}", n.atom, n.effects.join(" "))
                };
                if beat_effects.is_empty() {
                    atom
                } else {
                    alloc::format!("({atom}){{{}}}", beat_effects.join(" "))
                }
            }
            other => print_foreign(other, track, beat_effects),
        }
    }

    fn print_beat_effects(&self, beat: &SongBeat) -> Vec<String> {
        beat.effects.clone()
    }
}

/// Puts the notes of one beat of a `family` track in the canonical order of the family's module in
/// `families` ([`SongFamily::order_notes`]): `fretted` by string, from the bass (`string` 0) up;
/// `keyboard` by sounding pitch, low to high. A family without a module keeps the order as written.
/// A tool that builds a beat (from MIDI, say) orders its notes so, and the reader takes them as they
/// are.
pub fn sort_beat_notes(families: &[&dyn SongFamily], family: &str, notes: &mut [WorkNote]) {
    if let Some(module) = families.iter().find(|f| f.id() == family) {
        module.order_notes(notes);
    }
}

/// A note of another family than the printer's (outside the model's invariants: a work printed with
/// fewer family modules than it was read with): printed by the module of its kind.
pub(crate) fn print_foreign(note: &WorkNote, track: &SongTrack, beat_effects: &[String]) -> String {
    match note {
        WorkNote::Tab(_) => super::families::fretted::FRETTED.print_note(note, track, beat_effects),
        WorkNote::Key(_) => {
            super::families::keyboard::KEYBOARD.print_note(note, track, beat_effects)
        }
        WorkNote::Opaque(_) => OpaqueFamily::new("").print_note(note, track, beat_effects),
    }
}
