//! The `keyboard` family: the atom is the SOUNDING pitch, spelled (`F#4`, `Bb2`, `C-1`: the spelling
//! is kept, `F#4` is not `Gb4`). The voices are the hands — `rh lh` and, for a second voice in a
//! hand, `rh2 lh2`; `voices:` is required. Note techniques: `t` (tie), `f N` (finger 1–5), `st`
//! (staccato), `g` (ghost), `acc`, `vel N`; beat technique `roll`. Anything else — the pedal too — is
//! an ignorable addition: kept as written, warned.
//!
//! [`DEFAULT_FAMILIES`](crate::DEFAULT_FAMILIES) does not register it;
//! [`CORE_FAMILIES`](crate::CORE_FAMILIES) does.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::js;
use crate::song::codes::{SongIssueArgs, SongIssueCode};
use crate::song::family::{
    AtomScan, BeatBody, FamilyIssues, NoteRead, RawEffect, STRENGTH_KEYS, SongFamily,
    print_foreign, print_strength, read_strength,
};
use crate::song::source::LineFail;
use crate::song::types::{KeyNote, SongBeat, SongTrack, WorkNote};
use crate::song::values::{parse_pitch, print_pitch};
use crate::theory::pitch::midi;

/// The range (MIDI) of an instrument of the content registry, when known: `piano-88` is A0…C8.
pub fn keyboard_range(instrument: &str) -> Option<(i64, i64)> {
    match instrument {
        "piano-88" => Some((21, 108)),
        _ => None,
    }
}

const HANDS: [&str; 4] = ["rh", "lh", "rh2", "lh2"];
const NOTE_KEYS: [&str; 4] = ["t", "f", "st", "g"];

/// MIDI number → a spelling for messages (sharps).
fn name_of(n: i64) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[usize::try_from(n.rem_euclid(12)).unwrap_or(0)];
    format!("{name}{}", n.div_euclid(12) - 1)
}

/// The sounding pitch (MIDI): the spelling apart, `B#3` sounds as `C4`.
pub fn key_pitch_of(n: &KeyNote) -> i64 {
    midi(n.pitch)
}

fn effect_args(f: &RawEffect) -> SongIssueArgs {
    SongIssueArgs::new().with("effect", f.key.as_str())
}

fn read_note(
    scan: &AtomScan<'_>,
    track: &SongTrack,
    io: &mut FamilyIssues<'_>,
) -> Result<NoteRead, LineFail> {
    let (at, end) = (scan.at, scan.end);
    let Some(pitch) = scan.text.get(at..end).and_then(parse_pitch) else {
        return Err(io.fail(
            SongIssueCode::BadNote,
            at,
            end,
            SongIssueArgs::new(),
            Some("C4".into()),
        ));
    };
    let m = midi(pitch);
    if let Some((low, high)) = keyboard_range(&track.instrument) {
        if m < low || m > high {
            return Err(io.fail(
                SongIssueCode::PitchOutOfRange,
                at,
                end,
                SongIssueArgs::new()
                    .with("pitch", print_pitch(pitch))
                    .with("low", name_of(low))
                    .with("high", name_of(high)),
                None,
            ));
        }
    }
    let mut note = KeyNote {
        pitch,
        tie: false,
        finger: None,
        staccato: false,
        ghost: false,
        accent: false,
        velocity: None,
        effects: Vec::new(),
    };
    let mut beat_effects: Vec<RawEffect> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for f in &scan.effects {
        if seen.contains(&f.key.as_str()) {
            return Err(io.fail(
                SongIssueCode::DuplicateEffect,
                f.at,
                f.end,
                effect_args(f),
                None,
            ));
        }
        seen.push(&f.key);
        if f.key == "roll" {
            beat_effects.push(f.clone());
            continue;
        }
        if STRENGTH_KEYS.contains(&f.key.as_str()) {
            let s = read_strength(f, io)?;
            note.accent |= s.accent;
            if s.velocity.is_some() {
                note.velocity = s.velocity;
            }
            continue;
        }
        if !NOTE_KEYS.contains(&f.key.as_str()) {
            // `x-…` is an extension: kept silently.
            if !f.key.starts_with("x-") {
                io.warn(
                    SongIssueCode::UnknownEffect,
                    f.at,
                    f.end,
                    effect_args(f),
                    None,
                );
            }
            note.effects.push(f.text());
            continue;
        }
        if f.key == "f" {
            match f.args.as_slice() {
                [n] if crate::js::floor(*n) == *n && (1.0..=5.0).contains(n) => {
                    note.finger = Some(*n as u32)
                }
                _ => {
                    let finger: Vec<String> = f.args.iter().map(|a| js::number(*a)).collect();
                    return Err(io.fail(
                        SongIssueCode::BadFinger,
                        f.at,
                        f.end,
                        SongIssueArgs::new().with("finger", finger.join(" ")),
                        Some("f 1".into()),
                    ));
                }
            }
            continue;
        }
        if !f.args.is_empty() {
            return Err(io.fail(SongIssueCode::BadEffect, f.at, f.end, effect_args(f), None));
        }
        match f.key.as_str() {
            "t" => note.tie = true,
            "st" => note.staccato = true,
            _ => note.ghost = true,
        }
    }
    Ok(NoteRead {
        note: WorkNote::Key(note),
        beat_effects,
    })
}

fn note_effects(n: &KeyNote) -> Vec<String> {
    let mut fx: Vec<String> = Vec::new();
    if n.tie {
        fx.push("t".into());
    }
    if let Some(f) = n.finger {
        fx.push(format!("f {f}"));
    }
    if n.staccato {
        fx.push("st".into());
    }
    if n.ghost {
        fx.push("g".into());
    }
    fx.extend(print_strength(n.accent, n.velocity));
    fx.extend(n.effects.iter().cloned());
    fx
}

/// The `keyboard` family module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keyboard;

/// The `keyboard` family module.
pub static KEYBOARD: Keyboard = Keyboard;

fn pitch_of(n: &WorkNote) -> i64 {
    match n {
        WorkNote::Key(k) => midi(k.pitch),
        _ => 0,
    }
}

impl SongFamily for Keyboard {
    fn id(&self) -> &str {
        "keyboard"
    }

    fn required_track_keys(&self) -> &[&str] {
        &["voices"]
    }

    fn voice_labels(&self) -> Option<&[&str]> {
        Some(&HANDS)
    }

    /// A capital starts a pitch: `H4` is read and named (`bad-note`), not an unexpected character.
    fn starts_note(&self, text: &str, at: usize) -> bool {
        text.as_bytes().get(at).is_some_and(u8::is_ascii_uppercase)
    }

    fn note(
        &self,
        scan: &AtomScan<'_>,
        track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<NoteRead, LineFail> {
        read_note(scan, track, io)
    }

    fn is_beat_effect(&self, key: &str) -> bool {
        key == "roll"
    }

    /// By sounding pitch, low to high (`B#3` and `C4` sound alike and keep their written order).
    fn order_notes(&self, notes: &mut [WorkNote]) {
        notes.sort_by_key(pitch_of);
    }

    fn beat(
        &self,
        mut notes: Vec<WorkNote>,
        effects: &[RawEffect],
        span: (usize, usize),
        _track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<BeatBody, LineFail> {
        // A pitch sounding twice is one key struck twice.
        self.order_notes(&mut notes);
        for k in 1..notes.len() {
            if pitch_of(&notes[k]) == pitch_of(&notes[k - 1]) {
                let pitch = match &notes[k] {
                    WorkNote::Key(n) => print_pitch(n.pitch),
                    _ => String::new(),
                };
                return Err(io.fail(
                    SongIssueCode::PitchTwice,
                    span.0,
                    span.1,
                    SongIssueArgs::new().with("pitch", pitch),
                    None,
                ));
            }
        }
        // `roll` is the only beat technique, and the common reader refuses it twice.
        for f in effects {
            if !f.args.is_empty() {
                return Err(io.fail(SongIssueCode::BadEffect, f.at, f.end, effect_args(f), None));
            }
        }
        Ok(BeatBody {
            notes,
            effects: if effects.is_empty() {
                Vec::new()
            } else {
                alloc::vec![String::from("roll")]
            },
            ..BeatBody::default()
        })
    }

    fn print_note(&self, note: &WorkNote, track: &SongTrack, beat_effects: &[String]) -> String {
        let WorkNote::Key(n) = note else {
            return print_foreign(note, track, beat_effects);
        };
        let mut fx = note_effects(n);
        fx.extend(beat_effects.iter().cloned());
        if fx.is_empty() {
            print_pitch(n.pitch)
        } else {
            format!("{}{{{}}}", print_pitch(n.pitch), fx.join(" "))
        }
    }

    fn checks_ties(&self) -> bool {
        true
    }

    fn continues(&self, note: &WorkNote, prev: &WorkNote) -> bool {
        match (note, prev) {
            (WorkNote::Key(n), WorkNote::Key(p)) => midi(p.pitch) == midi(n.pitch),
            _ => false,
        }
    }

    fn note_args(&self, note: &WorkNote, _track: &SongTrack) -> SongIssueArgs {
        match note {
            WorkNote::Key(n) => SongIssueArgs::new().with("pitch", print_pitch(n.pitch)),
            _ => SongIssueArgs::new(),
        }
    }

    fn print_beat_effects(&self, beat: &SongBeat) -> Vec<String> {
        beat.effects.clone()
    }
}
