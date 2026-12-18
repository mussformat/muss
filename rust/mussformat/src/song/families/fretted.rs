//! The `fretted` family: the atom is a POSITION — `fret.string` or `x.string` (a dead note), the tab
//! label 1 is the highest string; the pitch follows from the tuning and the capo. Note techniques
//! `h sl b br v nh pm lr t x g acc vel`; beat techniques `bd bu sd su` (brush and pick strokes).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::fretted::stroke::Direction;
use crate::js;
use crate::song::codes::{SongIssueArgs, SongIssueCode};
use crate::song::family::{
    AtomScan, BeatBody, FamilyIssues, NoteRead, RawEffect, STRENGTH_KEYS, SongFamily,
    print_foreign, print_strength, read_strength,
};
use crate::song::source::LineFail;
use crate::song::types::{SongBeat, SongTrack, TabEffect, TabNote, WorkNote};

/// Tab label (1 = highest string) → physical index (0 = bass); `None` outside the neck.
pub fn string_index(label: u32, strings: u32) -> Option<u32> {
    strings.checked_sub(label)
}

/// Physical index (0 = bass) → tab label (1 = highest string).
pub fn string_label_of(index: u32, strings: u32) -> i64 {
    i64::from(strings) - i64::from(index)
}

/// The number of strings the atoms of `track` address: its tuning's, 6 without one.
pub fn strings_of(track: &SongTrack) -> u32 {
    if track.tuning.is_empty() {
        6
    } else {
        u32::try_from(track.tuning.len()).unwrap_or(u32::MAX)
    }
}

/// Frequent slips → what was probably meant.
fn effect_hint(key: &str) -> Option<&'static str> {
    Some(match key {
        "p" | "ho" | "po" => "h",
        "s" => "sl",
        "bend" => "b",
        "vib" => "v",
        "PM" => "pm",
        "harm" => "nh",
        "let" => "lr",
        _ => return None,
    })
}

fn note_kind(key: &str) -> Option<TabEffect> {
    Some(match key {
        "h" => TabEffect::Legato,
        "sl" => TabEffect::Slide,
        "v" => TabEffect::Vibrato,
        "nh" => TabEffect::Harmonic,
        "pm" => TabEffect::PalmMute,
        "lr" => TabEffect::LetRing,
        _ => return None,
    })
}

const BEAT_KEYS: [&str; 4] = ["bd", "bu", "sd", "su"];

const ALL_KEYS: [&str; 17] = [
    "h", "sl", "b", "br", "v", "pm", "lr", "nh", "t", "x", "g", "acc", "vel", "bd", "bu", "sd",
    "su",
];

/// A known key one edit away (`pmm` → `pm`), on UTF-16 units as the reference compares.
fn near_key(key: &str) -> Option<&'static str> {
    let near = |a: &[u16], b: &[u16]| {
        if a.len().abs_diff(b.len()) > 1 {
            return false;
        }
        let mut i = 0;
        while i < a.len() && i < b.len() && a[i] == b[i] {
            i += 1;
        }
        let from = |s: &[u16], k: usize| -> Vec<u16> { s.get(k..).unwrap_or_default().to_vec() };
        from(a, i + 1) == from(b, i + 1)
            || from(a, i + 1) == from(b, i)
            || from(a, i) == from(b, i + 1)
    };
    let key: Vec<u16> = key.encode_utf16().collect();
    ALL_KEYS.iter().copied().find(|k| {
        let k16: Vec<u16> = k.encode_utf16().collect();
        k.len() > 1 && near(&key, &k16)
    })
}

/// Canonical rank of an effect: the modelled order, unknown ones last.
pub fn effect_rank(e: &TabEffect) -> usize {
    match e {
        TabEffect::Legato => 0,
        TabEffect::Slide => 1,
        TabEffect::Bend { .. } => 2,
        TabEffect::Vibrato => 3,
        TabEffect::Harmonic => 4,
        TabEffect::PalmMute => 5,
        TabEffect::LetRing => 6,
        TabEffect::Unknown { .. } => 7,
    }
}

/// The canonical order of effects; unknown ones by text, in code-point order.
pub fn compare_effects(a: &TabEffect, b: &TabEffect) -> Ordering {
    match (a, b) {
        (TabEffect::Unknown { text: x }, TabEffect::Unknown { text: y }) => x.cmp(y),
        _ => effect_rank(a).cmp(&effect_rank(b)),
    }
}

fn digit_at(b: &[u8], i: usize) -> bool {
    b.get(i).is_some_and(u8::is_ascii_digit)
}

fn effect_args(f: &RawEffect) -> SongIssueArgs {
    SongIssueArgs::new().with("effect", f.key.as_str())
}

fn read_note(
    scan: &AtomScan<'_>,
    strings: u32,
    io: &mut FamilyIssues<'_>,
) -> Result<NoteRead, LineFail> {
    let t = scan.text;
    let b = t.as_bytes();
    let at = scan.at;
    let mut i = at;
    let fret: u32;
    let mut dead = false;
    if b.get(i) == Some(&b'x') {
        dead = true;
        fret = 0;
        i += 1;
    } else {
        if !digit_at(b, i) {
            return Err(io.fail(
                SongIssueCode::BadNote,
                at,
                at + 1,
                SongIssueArgs::new(),
                None,
            ));
        }
        let s = i;
        while digit_at(b, i) {
            i += 1;
        }
        let digits = &t[s..i];
        if digits.len() > 2 {
            return Err(io.fail(
                SongIssueCode::BadFret,
                at,
                i,
                SongIssueArgs::new().with("limit", 99i64),
                None,
            ));
        }
        fret = digits.parse().unwrap_or(0);
    }
    if b.get(i) != Some(&b'.') {
        return Err(io.fail(
            SongIssueCode::BadNote,
            at,
            i + 1,
            SongIssueArgs::new(),
            Some(format!("{fret}.1")),
        ));
    }
    i += 1;
    let ls = i;
    while digit_at(b, i) {
        i += 1;
    }
    if i == ls {
        return Err(io.fail(
            SongIssueCode::BadNote,
            at,
            i + 1,
            SongIssueArgs::new(),
            None,
        ));
    }
    // At most two digits: every number of the format fits any reader's integers.
    if i - ls > 2 {
        return Err(io.fail(SongIssueCode::BadNote, at, i, SongIssueArgs::new(), None));
    }
    let label: u32 = t[ls..i].parse().unwrap_or(0);
    if label < 1 || label > strings {
        return Err(io.fail(
            SongIssueCode::NoSuchString,
            ls,
            i,
            SongIssueArgs::new()
                .with("string", label)
                .with("strings", strings),
            None,
        ));
    }
    if i < scan.end {
        return Err(io.fail(
            SongIssueCode::UnexpectedChar,
            i,
            i + 1,
            SongIssueArgs::new(),
            None,
        ));
    }
    let mut tie = false;
    let mut ghost = false;
    let mut accent = false;
    let mut velocity = None;
    let mut effects: Vec<TabEffect> = Vec::new();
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
        if BEAT_KEYS.contains(&f.key.as_str()) {
            beat_effects.push(f.clone());
            continue;
        }
        if STRENGTH_KEYS.contains(&f.key.as_str()) {
            let s = read_strength(f, io)?;
            accent |= s.accent;
            if s.velocity.is_some() {
                velocity = s.velocity;
            }
            continue;
        }
        let kind = note_kind(&f.key);
        let known = kind.is_some() || ["t", "x", "g", "b", "br"].contains(&f.key.as_str());
        if known && f.key != "b" && f.key != "br" && !f.args.is_empty() {
            return Err(io.fail(SongIssueCode::BadEffect, f.at, f.end, effect_args(f), None));
        }
        match f.key.as_str() {
            "t" => {
                tie = true;
                continue;
            }
            "x" => {
                if dead {
                    return Err(io.fail(
                        SongIssueCode::DuplicateEffect,
                        f.at,
                        f.end,
                        SongIssueArgs::new().with("effect", "x"),
                        None,
                    ));
                }
                dead = true;
                continue;
            }
            "g" => {
                ghost = true;
                continue;
            }
            "b" | "br" => {
                let n = match f.args.as_slice() {
                    [n] if *n > 0.0 && *n <= 4.0 && (n * 2.0) % 1.0 == 0.0 => *n,
                    _ => {
                        return Err(io.fail(
                            SongIssueCode::BadBend,
                            f.at,
                            f.end,
                            SongIssueArgs::new(),
                            Some(format!("{} 1", f.key)),
                        ));
                    }
                };
                effects.push(TabEffect::Bend {
                    semitones: n,
                    release: f.key == "br",
                });
                continue;
            }
            _ => {}
        }
        if let Some(kind) = kind {
            effects.push(kind);
            continue;
        }
        // `x-…` is an extension: kept silently; anything else unknown is warned.
        if !f.key.starts_with("x-") {
            let hint = effect_hint(&f.key).or_else(|| near_key(&f.key));
            io.warn(
                SongIssueCode::UnknownEffect,
                f.at,
                f.end,
                effect_args(f),
                hint.map(String::from),
            );
        }
        effects.push(TabEffect::Unknown { text: f.text() });
    }
    if effects
        .iter()
        .filter(|e| matches!(e, TabEffect::Bend { .. }))
        .count()
        > 1
    {
        return Err(io.fail(
            SongIssueCode::DuplicateEffect,
            at,
            scan.after,
            SongIssueArgs::new().with("effect", "b"),
            None,
        ));
    }
    effects.sort_by(compare_effects);
    let note = TabNote {
        string: string_index(label, strings).unwrap_or(0),
        fret,
        tie,
        dead,
        ghost,
        accent,
        velocity,
        effects,
    };
    Ok(NoteRead {
        note: WorkNote::Tab(note),
        beat_effects,
    })
}

fn note_effects(n: &TabNote) -> Vec<String> {
    let mut fx: Vec<String> = Vec::new();
    if n.tie {
        fx.push("t".into());
    }
    if n.dead && n.fret != 0 {
        fx.push("x".into());
    }
    if n.ghost {
        fx.push("g".into());
    }
    fx.extend(print_strength(n.accent, n.velocity));
    for e in &n.effects {
        fx.push(match e {
            TabEffect::Bend { semitones, release } => {
                format!(
                    "{} {}",
                    if *release { "br" } else { "b" },
                    js::number(*semitones)
                )
            }
            TabEffect::Unknown { text } => text.clone(),
            TabEffect::Legato => "h".into(),
            TabEffect::Slide => "sl".into(),
            TabEffect::Vibrato => "v".into(),
            TabEffect::Harmonic => "nh".into(),
            TabEffect::PalmMute => "pm".into(),
            TabEffect::LetRing => "lr".into(),
        });
    }
    fx
}

/// The `fretted` family module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fretted;

/// The `fretted` family module.
pub static FRETTED: Fretted = Fretted;

impl SongFamily for Fretted {
    fn id(&self) -> &str {
        "fretted"
    }

    fn track_keys(&self) -> &[&str] {
        &["tuning", "capo", "frets"]
    }

    fn starts_note(&self, text: &str, at: usize) -> bool {
        let b = text.as_bytes();
        digit_at(b, at) || (b.get(at) == Some(&b'x') && b.get(at + 1) == Some(&b'.'))
    }

    fn note(
        &self,
        scan: &AtomScan<'_>,
        track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<NoteRead, LineFail> {
        read_note(scan, strings_of(track), io)
    }

    fn is_beat_effect(&self, key: &str) -> bool {
        BEAT_KEYS.contains(&key)
    }

    /// By string, from the bass (`string` 0) up.
    fn order_notes(&self, notes: &mut [WorkNote]) {
        notes.sort_by_key(|n| match n {
            WorkNote::Tab(t) => t.string,
            _ => 0,
        });
    }

    fn beat(
        &self,
        mut notes: Vec<WorkNote>,
        effects: &[RawEffect],
        span: (usize, usize),
        track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<BeatBody, LineFail> {
        let string = |n: &WorkNote| match n {
            WorkNote::Tab(t) => t.string,
            _ => 0,
        };
        self.order_notes(&mut notes);
        for k in 1..notes.len() {
            if string(&notes[k]) == string(&notes[k - 1]) {
                return Err(io.fail(
                    SongIssueCode::StringTwice,
                    span.0,
                    span.1,
                    SongIssueArgs::new().with(
                        "string",
                        string_label_of(string(&notes[k]), strings_of(track)),
                    ),
                    None,
                ));
            }
        }
        let mut brush = None;
        let mut pick = None;
        for f in effects {
            if !f.args.is_empty() {
                return Err(io.fail(SongIssueCode::BadEffect, f.at, f.end, effect_args(f), None));
            }
            let dir = if f.key == "bd" || f.key == "sd" {
                Direction::Down
            } else {
                Direction::Up
            };
            let slot = if f.key == "bd" || f.key == "bu" {
                &mut brush
            } else {
                &mut pick
            };
            if slot.is_some() {
                return Err(io.fail(
                    SongIssueCode::DuplicateEffect,
                    f.at,
                    f.end,
                    effect_args(f),
                    None,
                ));
            }
            *slot = Some(dir);
        }
        Ok(BeatBody {
            notes,
            brush,
            pick,
            effects: Vec::new(),
        })
    }

    fn print_note(&self, note: &WorkNote, track: &SongTrack, beat_effects: &[String]) -> String {
        let WorkNote::Tab(n) = note else {
            return print_foreign(note, track, beat_effects);
        };
        let mut fx = note_effects(n);
        fx.extend(beat_effects.iter().cloned());
        let fret = if n.dead && n.fret == 0 {
            String::from("x")
        } else {
            format!("{}", n.fret)
        };
        let label = string_label_of(n.string, strings_of(track));
        if fx.is_empty() {
            format!("{fret}.{label}")
        } else {
            format!("{fret}.{label}{{{}}}", fx.join(" "))
        }
    }

    fn checks_ties(&self) -> bool {
        true
    }

    fn continues(&self, note: &WorkNote, prev: &WorkNote) -> bool {
        match (note, prev) {
            (WorkNote::Tab(n), WorkNote::Tab(p)) => p.string == n.string && p.fret == n.fret,
            _ => false,
        }
    }

    fn note_args(&self, note: &WorkNote, track: &SongTrack) -> SongIssueArgs {
        match note {
            WorkNote::Tab(n) => {
                let strings = u32::try_from(track.tuning.len()).unwrap_or(u32::MAX);
                SongIssueArgs::new()
                    .with("string", string_label_of(n.string, strings))
                    .with("fret", n.fret)
            }
            _ => SongIssueArgs::new(),
        }
    }

    fn print_beat_effects(&self, beat: &SongBeat) -> Vec<String> {
        let mut fx = Vec::new();
        if let Some(d) = beat.brush {
            fx.push(String::from(if d == Direction::Down { "bd" } else { "bu" }));
        }
        if let Some(d) = beat.pick {
            fx.push(String::from(if d == Direction::Down { "sd" } else { "su" }));
        }
        fx
    }
}
