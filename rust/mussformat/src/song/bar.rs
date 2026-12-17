//! One bar line: read and print. A bar is self-contained — durations do not carry over from the
//! previous bar and ties are written with the fret (`5.3{t}`) — so every bar reads alone and an error
//! stops only its own line.
//!
//! ```text
//! bar-line = ( "|:" | "|" ) { attr } [ voice { "&" voice } | slot { slot } ] [ ":|" [ "x" int ] ]
//!            [ " #" comment ]
//! ```

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};
use super::durations::{DurationSpelling, print_duration, spelling_ticks, tuplet_time};
use super::family::{AtomScan, FamilyIssues, NoteRead, RawEffect, SongFamily, atom_end};
use super::read_lines::is_blank;
use super::source::{LineFail, SourceSpan, issue_at, span_of};
use super::types::{
    ChordMark, Dynamic, Hairpin, KeyChange, SONG_LIMITS, SongBar, SongBeat, SongTrack, WorkNote,
};
use super::values::{parse_decimal, parse_key, parse_meter, parse_whole, print_key, print_meter};
use crate::js;
use crate::theory::chord::Chord;
use crate::theory::dialects::INTL;
use crate::theory::symbol::{PrintOptions, Typography, parse_chord_exact, print_chord};
use crate::time::meter::{Meter, bar_ticks};
use crate::time::ticks::Ticks;

/// What reading a bar needs.
#[derive(Clone, Copy)]
pub struct BarReadContext<'a> {
    /// The line, from 1.
    pub line: usize,
    /// The meter in effect before this bar (positional rule).
    pub meter: Meter,
    /// The family of the track.
    pub family: &'a dyn SongFamily,
    /// The track.
    pub track: &'a SongTrack,
    /// The voice labels the track declares (`voices: rh lh`); `None` — voices are not labelled.
    pub voices: Option<&'a [String]>,
}

/// Where the parts of a bar are, for the semantic diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BarSource {
    /// The `|` (or `|:`).
    pub start: SourceSpan,
    /// The attributes, by name.
    pub attrs: BTreeMap<String, SourceSpan>,
    /// Per voice, per beat.
    pub beats: Vec<Vec<SourceSpan>>,
    /// The `&` before voice `v` is `voice_marks[v - 1]`.
    pub voice_marks: Vec<SourceSpan>,
}

/// A bar read from its line, and where its parts are.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedBar {
    /// The bar.
    pub bar: SongBar,
    /// Where its parts are.
    pub source: BarSource,
}

/// Attributes that belong to the section line, not to a bar.
const SECTION_ONLY: [&str; 3] = ["role", "ring", "origin"];

fn is_digit(c: Option<&u8>) -> bool {
    c.is_some_and(u8::is_ascii_digit)
}

fn is_lower(c: Option<&u8>) -> bool {
    c.is_some_and(u8::is_ascii_lowercase)
}

fn is_letter(c: Option<&u8>) -> bool {
    c.is_some_and(u8::is_ascii_alphabetic)
}

/// The value of a run of digits as `Number` reads it, when it is small enough to matter (more
/// than 18 significant digits: `None`, never a value of the format).
/// A duration or a tuplet number as the grammar spells it: no leading zero (`:08` is not `:8`).
fn spelled_value(digits: &str) -> Option<u64> {
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    whole_value(digits)
}

fn whole_value(digits: &str) -> Option<u64> {
    let significant = digits.trim_start_matches('0');
    if significant.len() > 18 {
        return None;
    }
    if significant.is_empty() {
        return Some(0);
    }
    significant.parse().ok()
}

/// Reads one bar line; on an error pushes it to `issues` and returns `None`.
pub fn parse_bar(
    text: &str,
    ctx: &BarReadContext<'_>,
    issues: &mut Vec<SongIssue>,
) -> Option<ParsedBar> {
    let mut reader = BarReader {
        i: 0,
        t: text,
        ctx,
        issues,
    };
    match reader.bar() {
        Ok(bar) => Some(bar),
        Err(fail) => {
            reader.issues.push(fail.issue);
            None
        }
    }
}

#[derive(Clone, Copy)]
struct PendingMark {
    chord: Option<Chord>,
    at: usize,
}

struct Slot {
    mark: Option<PendingMark>,
    at: usize,
}

struct Mark {
    voice: usize,
    beat: usize,
    chord: Option<Chord>,
    at: usize,
}

struct BarReader<'a, 'c> {
    i: usize,
    t: &'a str,
    ctx: &'c BarReadContext<'c>,
    issues: &'a mut Vec<SongIssue>,
}

type Read<T> = Result<T, LineFail>;

impl BarReader<'_, '_> {
    fn span(&self, start: usize, end: usize) -> SourceSpan {
        span_of(self.ctx.line, self.t, start, end)
    }

    fn fail(
        &self,
        code: SongIssueCode,
        start: usize,
        end: usize,
        args: SongIssueArgs,
        hint: Option<&str>,
    ) -> LineFail {
        LineFail {
            issue: issue_at(code, self.span(start, end), args, hint.map(String::from)),
        }
    }

    fn fail_at(&self, code: SongIssueCode, start: usize) -> LineFail {
        self.fail(code, start, start + 1, SongIssueArgs::new(), None)
    }

    fn warn(&mut self, code: SongIssueCode, start: usize, end: usize, args: SongIssueArgs) {
        let issue = issue_at(code, self.span(start, end), args, None);
        self.issues.push(issue);
    }

    fn at(&self, k: usize) -> Option<&u8> {
        self.t.as_bytes().get(k)
    }

    fn c(&self) -> Option<&u8> {
        self.at(self.i)
    }

    fn blanks(&mut self) {
        while is_blank(self.c()) {
            self.i += 1;
        }
    }

    fn digits(&mut self) -> &str {
        let s = self.i;
        while is_digit(self.c()) {
            self.i += 1;
        }
        &self.t[s..self.i]
    }

    fn delimited(&self) -> bool {
        self.is_delimited_at(self.i)
    }

    fn is_delimited_at(&self, k: usize) -> bool {
        let c = self.at(k);
        c.is_none() || is_blank(c)
    }

    fn key_args(key: &str) -> SongIssueArgs {
        SongIssueArgs::new().with("key", key)
    }

    fn bar(&mut self) -> Read<ParsedBar> {
        self.blanks();
        let bar_at = self.i;
        self.i += 1; // '|' — the reader only hands over lines that start with it
        let mut repeat_start = false;
        if self.c() == Some(&b':') {
            repeat_start = true;
            self.i += 1;
        }
        let start = self.span(bar_at, self.i);
        let mut bar = SongBar {
            repeat_start,
            ..SongBar::default()
        };
        let mut attrs: BTreeMap<String, SourceSpan> = BTreeMap::new();
        let mut voices: Vec<Vec<SongBeat>> = alloc::vec![Vec::new()];
        let mut beats: Vec<Vec<SourceSpan>> = alloc::vec![Vec::new()];
        let mut voice_marks: Vec<SourceSpan> = Vec::new();
        let mut labels: Vec<Option<String>> = alloc::vec![None];
        // Something but a label is written in the current voice.
        let mut voice_begun = false;
        let mut marks: Vec<Mark> = Vec::new();
        let mut slots: Vec<Slot> = Vec::new();
        let mut dur: Option<Ticks> = None;
        let mut duration_at: Option<usize> = None;
        let mut content = false;
        let mut pending: Option<PendingMark> = None;

        loop {
            self.blanks();
            let Some(&c) = self.c() else { break };
            let at = self.i;
            if c == b'#' {
                if !is_blank(at.checked_sub(1).and_then(|k| self.at(k))) {
                    return Err(self.fail_at(SongIssueCode::UnexpectedChar, at));
                }
                break;
            }
            if c == b':' && self.at(at + 1) == Some(&b'|') {
                self.i += 2;
                bar.repeat_end = Some(2);
                if self.c() == Some(&b'x') {
                    self.i += 1;
                    let n = parse_whole(self.digits(), 3);
                    match n {
                        Some(n) if (2..=SONG_LIMITS.repeat_passes).contains(&n) => {
                            bar.repeat_end = Some(n);
                        }
                        _ => {
                            return Err(self.fail(
                                SongIssueCode::BadRepeatCount,
                                at,
                                self.i,
                                SongIssueArgs::new().with("limit", SONG_LIMITS.repeat_passes),
                                None,
                            ));
                        }
                    }
                }
                let end = self.i;
                self.blanks();
                if self.i < self.t.len() && (self.c() != Some(&b'#') || self.i == end) {
                    return Err(self.fail_at(SongIssueCode::AfterRepeatEnd, self.i));
                }
                break;
            }
            if c == b'|' {
                return Err(self.fail_at(SongIssueCode::BarSeparatorInLine, at));
            }
            if c == b':' {
                dur = Some(self.duration()?);
                duration_at.get_or_insert(at);
                content = true;
                voice_begun = true;
                continue;
            }
            if c == b'[' {
                let mark = self.chord_mark()?;
                voice_begun = true;
                // Two marks in a row: the first one is a chart slot (or an error once beats show up).
                if let Some(p) = pending {
                    slots.push(Slot {
                        mark: Some(p),
                        at: p.at,
                    });
                }
                pending = Some(mark);
                content = true;
                continue;
            }
            if c == b'-' && self.is_delimited_at(at + 1) {
                self.i += 1;
                if let Some(p) = pending.take() {
                    slots.push(Slot {
                        mark: Some(p),
                        at: p.at,
                    });
                }
                slots.push(Slot { mark: None, at });
                content = true;
                continue;
            }
            if c == b'&' {
                self.i += 1;
                if let Some(p) = pending {
                    return Err(self.fail_at(SongIssueCode::ChordWithoutBeat, p.at));
                }
                if voices.len() >= SONG_LIMITS.voices {
                    return Err(self.fail(
                        SongIssueCode::TooManyVoices,
                        at,
                        at + 1,
                        SongIssueArgs::new().with("limit", SONG_LIMITS.voices),
                        None,
                    ));
                }
                voices.push(Vec::new());
                labels.push(None);
                voice_begun = false;
                beats.push(Vec::new());
                voice_marks.push(self.span(at, at + 1));
                dur = None;
                content = true;
                continue;
            }
            if c == b'('
                || (c == b'r' && self.is_delimited_at(at + 1))
                || self.ctx.family.starts_note(self.t, at)
            {
                let Some(d) = dur else {
                    return Err(self.fail(
                        SongIssueCode::MissingDuration,
                        at,
                        at + 1,
                        SongIssueArgs::new(),
                        Some(":8"),
                    ));
                };
                if let Some(first) = slots.first() {
                    return Err(self.fail_at(SongIssueCode::MixedBar, first.at));
                }
                let beat = self.beat(d)?;
                let v = voices.len() - 1;
                if let Some(p) = pending.take() {
                    marks.push(Mark {
                        voice: v,
                        beat: voices[v].len(),
                        chord: p.chord,
                        at: p.at,
                    });
                }
                voices[v].push(beat);
                voice_begun = true;
                let span = self.span(at, self.i);
                beats[v].push(span);
                content = true;
                continue;
            }
            if is_lower(Some(&c)) {
                let s = self.i;
                while is_lower(self.c()) || is_digit(self.c()) || self.c() == Some(&b'-') {
                    self.i += 1;
                }
                let key = String::from(&self.t[s..self.i]);
                if self.c() == Some(&b':') && self.is_delimited_at(self.i + 1) {
                    self.i += 1;
                    self.label(&key, s, &mut labels, voice_begun)?;
                    content = true;
                    continue;
                }
                if SECTION_ONLY.contains(&key.as_str())
                    && (self.c() == Some(&b'=') || self.delimited())
                {
                    return Err(self.fail(
                        SongIssueCode::MisplacedAttribute,
                        s,
                        self.i,
                        Self::key_args(&key),
                        None,
                    ));
                }
                if self.c() != Some(&b'=') {
                    return Err(self.fail_at(SongIssueCode::UnexpectedChar, s));
                }
                if content {
                    return Err(self.fail(
                        SongIssueCode::AttributeAfterContent,
                        s,
                        self.i,
                        Self::key_args(&key),
                        None,
                    ));
                }
                if attrs.contains_key(&key) {
                    return Err(self.fail(
                        SongIssueCode::DuplicateAttribute,
                        s,
                        self.i,
                        Self::key_args(&key),
                        None,
                    ));
                }
                self.i += 1;
                let vs = self.i;
                while self.i < self.t.len() && !is_blank(self.c()) {
                    self.i += 1;
                }
                let value = &self.t[vs..self.i];
                attrs.insert(key.clone(), self.span(s, self.i));
                if value.is_empty() {
                    return Err(self.fail(
                        SongIssueCode::EmptyValue,
                        s,
                        self.i,
                        Self::key_args(&key),
                        None,
                    ));
                }
                let bad =
                    |me: &Self, code: SongIssueCode, args: SongIssueArgs, hint: Option<&str>| {
                        Err(me.fail(code, vs, me.i, args, hint))
                    };
                match key.as_str() {
                    "meter" => {
                        bar.meter = parse_meter(value);
                        if bar.meter.is_none() {
                            return bad(
                                self,
                                SongIssueCode::BadMeter,
                                SongIssueArgs::new(),
                                Some("3/4"),
                            );
                        }
                    }
                    "tempo" => {
                        bar.tempo = parse_whole(value, 3);
                        if !bar.tempo.is_some_and(|t| (20..=400).contains(&t)) {
                            return bad(self, SongIssueCode::BadTempo, SongIssueArgs::new(), None);
                        }
                    }
                    "ending" => {
                        let passes = ending_passes(value);
                        if passes.is_empty()
                            || passes
                                .iter()
                                .enumerate()
                                .any(|(k, &p)| p < 1 || (k > 0 && p <= passes[k - 1]))
                        {
                            return bad(
                                self,
                                SongIssueCode::BadEnding,
                                SongIssueArgs::new(),
                                Some("1,2"),
                            );
                        }
                        bar.ending = passes;
                    }
                    "strum" => bar.strum = Some(value.into()),
                    "swing" => {
                        bar.swing = parse_decimal(value);
                        if !bar.swing.is_some_and(|x| (0.5..=0.75).contains(&x)) {
                            return bad(
                                self,
                                SongIssueCode::BadSwing,
                                SongIssueArgs::new(),
                                Some("0.67"),
                            );
                        }
                    }
                    // A change of key, the dynamic and a hairpin, by the positional rule.
                    "key" => {
                        bar.key = if value == "none" {
                            Some(KeyChange::None)
                        } else {
                            key_value(value).map(KeyChange::Key)
                        };
                        if bar.key.is_none() {
                            return bad(
                                self,
                                SongIssueCode::BadKey,
                                SongIssueArgs::new(),
                                Some("A-minor"),
                            );
                        }
                    }
                    "dyn" => match dynamic_of(value) {
                        Some(d) => bar.dynamic = Some(d),
                        None => {
                            let args = Self::key_args(&key).with("value", value);
                            return bad(self, SongIssueCode::BadListValue, args, Some("mf"));
                        }
                    },
                    "hairpin" => match hairpin_of(value) {
                        Some(h) => bar.hairpin = Some(h),
                        None => {
                            let args = Self::key_args(&key).with("value", value);
                            return bad(self, SongIssueCode::BadListValue, args, Some("cresc"));
                        }
                    },
                    _ => {
                        bar.extra.insert(key.clone(), value.into());
                        // An extension is kept silently.
                        if !key.starts_with("x-") {
                            self.warn(
                                SongIssueCode::UnknownAttribute,
                                s,
                                vs - 1,
                                Self::key_args(&key),
                            );
                        }
                    }
                }
                continue;
            }
            let hint = match c {
                b'X' => Some("x"),
                b'R' => Some("r"),
                _ => None,
            };
            return Err(self.fail(
                SongIssueCode::UnexpectedChar,
                at,
                at + 1,
                SongIssueArgs::new(),
                hint,
            ));
        }

        if let Some(p) = pending {
            slots.push(Slot {
                mark: Some(p),
                at: p.at,
            });
        }
        let has_beats = voices.iter().any(|v| !v.is_empty());
        let mut chords: Vec<ChordMark> = Vec::new();
        if has_beats {
            if let Some(stray) = slots.first() {
                let code = if stray.mark.is_some() {
                    SongIssueCode::ChordWithoutBeat
                } else {
                    SongIssueCode::HoldInTabBar
                };
                return Err(self.fail_at(code, stray.at));
            }
            if let Some(empty) = voices.iter().position(Vec::is_empty) {
                let mark = voice_marks
                    .get(empty.saturating_sub(1))
                    .copied()
                    .unwrap_or(start);
                return Err(LineFail {
                    issue: issue_at(SongIssueCode::EmptyVoice, mark, SongIssueArgs::new(), None),
                });
            }
            if let Some(declared) = self.ctx.voices {
                if let Some(unlabelled) = labels.iter().position(Option::is_none) {
                    let at = if unlabelled == 0 {
                        start
                    } else {
                        voice_marks.get(unlabelled - 1).copied().unwrap_or(start)
                    };
                    let hint = format!("{}:", declared.first().map_or("", String::as_str));
                    return Err(LineFail {
                        issue: issue_at(
                            SongIssueCode::MissingVoiceLabel,
                            at,
                            SongIssueArgs::new(),
                            Some(hint),
                        ),
                    });
                }
            }
            for mk in &marks {
                let onset: Ticks = voices[mk.voice][..mk.beat].iter().map(|b| b.dur).sum();
                if chords.iter().any(|ch| ch.at == onset) {
                    return Err(self.fail_at(SongIssueCode::DuplicateChord, mk.at));
                }
                chords.push(ChordMark {
                    at: onset,
                    chord: mk.chord,
                });
            }
            chords.sort_by_key(|c| c.at);
        } else {
            if let Some(first) = voice_marks.first() {
                return Err(LineFail {
                    issue: issue_at(
                        SongIssueCode::EmptyVoice,
                        *first,
                        SongIssueArgs::new(),
                        None,
                    ),
                });
            }
            if let Some(at) = duration_at {
                return Err(self.fail_at(SongIssueCode::MixedBar, at));
            }
            if slots.is_empty() {
                return Err(LineFail {
                    issue: issue_at(SongIssueCode::EmptyBar, start, SongIssueArgs::new(), None),
                });
            }
            let total = bar_ticks(bar.meter.unwrap_or(self.ctx.meter)).unwrap_or(0);
            let n = Ticks::try_from(slots.len()).unwrap_or(Ticks::MAX);
            if total % n != 0 {
                return Err(self.fail(
                    SongIssueCode::UnevenSlots,
                    slots[0].at,
                    slots[0].at + 1,
                    SongIssueArgs::new()
                        .with("slots", slots.len())
                        .with("ticks", total),
                    None,
                ));
            }
            let unit = total / n;
            for (k, s) in (0..).zip(&slots) {
                if let Some(m) = s.mark {
                    chords.push(ChordMark {
                        at: k * unit,
                        chord: m.chord,
                    });
                }
            }
        }

        bar.chords = chords;
        if has_beats && self.ctx.voices.is_some() {
            bar.labels = labels.into_iter().map(Option::unwrap_or_default).collect();
        }
        bar.voices = if has_beats { voices } else { Vec::new() };
        Ok(ParsedBar {
            bar,
            source: BarSource {
                start,
                attrs,
                beats: if has_beats { beats } else { Vec::new() },
                voice_marks,
            },
        })
    }

    /// `rh:` — first in its voice, declared by the track, once per bar.
    fn label(&self, key: &str, s: usize, labels: &mut [Option<String>], begun: bool) -> Read<()> {
        let args = || SongIssueArgs::new().with("label", key);
        let Some(declared) = self.ctx.voices else {
            return Err(self.fail(SongIssueCode::UnexpectedVoiceLabel, s, self.i, args(), None));
        };
        if begun || labels.last().is_some_and(Option::is_some) {
            return Err(self.fail(SongIssueCode::MisplacedVoiceLabel, s, self.i, args(), None));
        }
        if !declared.iter().any(|d| d == key) {
            let hint = declared.join(" ");
            return Err(self.fail(SongIssueCode::UnknownVoice, s, self.i, args(), Some(&hint)));
        }
        if labels.iter().any(|l| l.as_deref() == Some(key)) {
            return Err(self.fail(SongIssueCode::DuplicateVoiceLabel, s, self.i, args(), None));
        }
        if let Some(last) = labels.last_mut() {
            *last = Some(key.into());
        }
        Ok(())
    }

    /// The byte offset `chars` code points after byte `from` (the end of the line at most).
    fn advance(&self, from: usize, chars: usize) -> usize {
        match self.t.get(from..) {
            Some(rest) => from + rest.chars().take(chars).map(char::len_utf8).sum::<usize>(),
            None => from,
        }
    }

    /// `[Am]`, `[N.C.]`: the text up to `]` (no blanks), read in INTL as the symbol exactly
    /// (untrimmed: other whitespace inside the brackets is a `bad-chord`).
    fn chord_mark(&mut self) -> Read<PendingMark> {
        let at = self.i;
        let mut k = at + 1;
        while k < self.t.len() && self.at(k) != Some(&b']') && !is_blank(self.at(k)) {
            k += 1;
        }
        if self.at(k) != Some(&b']') {
            return Err(self.fail_at(SongIssueCode::UnclosedChord, at));
        }
        let symbol = &self.t[at + 1..k];
        self.i = k + 1;
        if !self.delimited() {
            return Err(self.fail_at(SongIssueCode::UnexpectedChar, self.i));
        }
        if symbol == "N.C." {
            return Ok(PendingMark { chord: None, at });
        }
        match parse_chord_exact(symbol, &INTL) {
            Ok(chord) => Ok(PendingMark {
                chord: Some(chord),
                at,
            }),
            Err(e) => {
                let from = self.advance(at + 1, e.offset);
                let end = self.advance(from, e.length.max(1));
                Err(self.fail(
                    SongIssueCode::BadChord,
                    from,
                    end.max(from + 1),
                    SongIssueArgs::new().with("reason", e.code.as_str()),
                    None,
                ))
            }
        }
    }

    fn duration(&mut self) -> Read<Ticks> {
        let at = self.i;
        self.i += 1; // ':'
        let value = spelled_value(self.digits());
        let value = match value {
            Some(v @ (1 | 2 | 4 | 8 | 16 | 32 | 64)) => v as u32,
            _ => {
                return Err(self.fail(
                    SongIssueCode::BadDuration,
                    at,
                    self.i.max(at + 1),
                    SongIssueArgs::new(),
                    Some(":8"),
                ));
            }
        };
        let mut dots = 0;
        while self.c() == Some(&b'.') {
            dots += 1;
            self.i += 1;
        }
        if dots > 2 {
            return Err(self.fail(
                SongIssueCode::BadDuration,
                at,
                self.i,
                SongIssueArgs::new(),
                None,
            ));
        }
        let mut tuplet = None;
        if self.c() == Some(&b'/') {
            self.i += 1;
            let n = spelled_value(self.digits())
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| tuplet_time(*n).is_some());
            match n {
                Some(n) => tuplet = Some(n),
                None => {
                    return Err(self.fail(
                        SongIssueCode::BadTuplet,
                        at,
                        self.i,
                        SongIssueArgs::new(),
                        Some(":8/3"),
                    ));
                }
            }
        }
        if !self.delimited() {
            return Err(self.fail(
                SongIssueCode::BadDuration,
                at,
                self.i + 1,
                SongIssueArgs::new(),
                None,
            ));
        }
        spelling_ticks(DurationSpelling {
            value,
            dots,
            tuplet,
        })
        .ok_or_else(|| {
            self.fail(
                SongIssueCode::UnevenTuplet,
                at,
                self.i,
                SongIssueArgs::new(),
                None,
            )
        })
    }

    fn io_fail(&self, code: SongIssueCode, f: &RawEffect, hint: Option<&str>) -> LineFail {
        self.fail(
            code,
            f.at,
            f.end,
            SongIssueArgs::new().with("effect", f.key.as_str()),
            hint,
        )
    }

    fn beat(&mut self, dur: Ticks) -> Read<SongBeat> {
        let at = self.i;
        // `r` alone is a rest; `ride`, `rh…` are atoms of a family.
        if self.c() == Some(&b'r') && self.is_delimited_at(at + 1) {
            self.i += 1;
            return Ok(SongBeat::new(dur, Vec::new()));
        }
        let family = self.ctx.family;
        let mut notes: Vec<WorkNote>;
        let mut beat_fx: Vec<RawEffect> = Vec::new();
        if self.c() == Some(&b'(') {
            self.i += 1;
            notes = Vec::new();
            loop {
                self.blanks();
                let Some(&c) = self.c() else {
                    return Err(self.fail_at(SongIssueCode::UnclosedParen, at));
                };
                if c == b')' {
                    self.i += 1;
                    break;
                }
                let read = self.note()?;
                if let Some(inner) = read.beat_effects.first() {
                    return Err(self.io_fail(
                        SongIssueCode::BeatEffectInChordNote,
                        inner,
                        Some(")"),
                    ));
                }
                notes.push(read.note);
                if !self.delimited() && self.c() != Some(&b')') {
                    return Err(self.fail_at(SongIssueCode::UnexpectedChar, self.i));
                }
            }
            if notes.is_empty() {
                return Err(self.fail(
                    SongIssueCode::EmptyParen,
                    at,
                    self.i,
                    SongIssueArgs::new(),
                    Some("r"),
                ));
            }
            if self.c() == Some(&b'{') {
                let fx = self.effects()?;
                let mut seen: Vec<&str> = Vec::new();
                for f in &fx {
                    if !family.is_beat_effect(&f.key) {
                        return Err(self.io_fail(SongIssueCode::NoteEffectOnBeat, f, None));
                    }
                    if seen.contains(&f.key.as_str()) {
                        return Err(self.io_fail(SongIssueCode::DuplicateEffect, f, None));
                    }
                    seen.push(&f.key);
                }
                beat_fx = fx;
            }
        } else {
            let read = self.note()?;
            notes = alloc::vec![read.note];
            beat_fx = read.beat_effects;
        }
        if !self.delimited() {
            return Err(self.fail_at(SongIssueCode::UnexpectedChar, self.i));
        }
        let span = (at, self.i);
        let mut io = FamilyIssues::new(self.ctx.line, self.t, self.issues);
        let body = family.beat(notes, &beat_fx, span, self.ctx.track, &mut io)?;
        Ok(SongBeat {
            dur,
            notes: body.notes,
            brush: body.brush,
            pick: body.pick,
            effects: body.effects,
        })
    }

    /// One atom and its `{…}`: where it ends is common, what it means is the family's.
    fn note(&mut self) -> Read<NoteRead> {
        let at = self.i;
        let end = atom_end(self.t, at);
        self.i = end;
        let effects = if self.at(end) == Some(&b'{') {
            self.effects()?
        } else {
            Vec::new()
        };
        let scan = AtomScan {
            text: self.t,
            at,
            end,
            effects,
            after: self.i,
        };
        let mut io = FamilyIssues::new(self.ctx.line, self.t, self.issues);
        self.ctx.family.note(&scan, self.ctx.track, &mut io)
    }

    /// `{ key [number…] key … }`
    fn effects(&mut self) -> Read<Vec<RawEffect>> {
        let open = self.i;
        self.i += 1;
        let mut out: Vec<RawEffect> = Vec::new();
        loop {
            self.blanks();
            let c = self.c().copied();
            let Some(c) = c else {
                return Err(self.fail(
                    SongIssueCode::UnclosedEffects,
                    open,
                    open + 1,
                    SongIssueArgs::new(),
                    Some("}"),
                ));
            };
            if c == b'}' {
                self.i += 1;
                if out.is_empty() {
                    return Err(self.fail(
                        SongIssueCode::EmptyEffects,
                        open,
                        self.i,
                        SongIssueArgs::new(),
                        None,
                    ));
                }
                return Ok(out);
            }
            if !c.is_ascii_alphabetic() {
                if !out.is_empty() && !c.is_ascii_digit() {
                    return Err(self.fail(
                        SongIssueCode::UnclosedEffects,
                        open,
                        open + 1,
                        SongIssueArgs::new(),
                        Some("}"),
                    ));
                }
                return Err(self.fail_at(SongIssueCode::BadEffect, self.i));
            }
            let s = self.i;
            while is_letter(self.c()) {
                self.i += 1;
            }
            if &self.t[s..self.i] == "x" && self.c() == Some(&b'-') {
                while is_lower(self.c()) || is_digit(self.c()) || self.c() == Some(&b'-') {
                    self.i += 1;
                }
            }
            let key = String::from(&self.t[s..self.i]);
            let mut args: Vec<f64> = Vec::new();
            loop {
                let back = self.i;
                self.blanks();
                if !is_digit(self.c()) || back == self.i {
                    self.i = back;
                    break;
                }
                let ns = self.i;
                let whole = self.digits().len();
                let mut fraction = 0;
                if self.c() == Some(&b'.') {
                    self.i += 1;
                    fraction = self.digits().len();
                    if fraction == 0 {
                        return Err(self.fail(
                            SongIssueCode::BadEffect,
                            ns,
                            self.i,
                            SongIssueArgs::new(),
                            None,
                        ));
                    }
                }
                // Up to 3 + 3 digits: the same number in every reader, printed without an exponent.
                if whole > 3 || fraction > 3 {
                    return Err(self.fail(
                        SongIssueCode::BadEffect,
                        ns,
                        self.i,
                        SongIssueArgs::new(),
                        None,
                    ));
                }
                args.push(self.t[ns..self.i].parse().unwrap_or(0.0));
            }
            if self.c().is_some() && !is_blank(self.c()) && self.c() != Some(&b'}') {
                return Err(self.fail_at(SongIssueCode::BadEffect, self.i));
            }
            out.push(RawEffect {
                key,
                args,
                at: s,
                end: self.i,
            });
        }
    }
}

/// `^\d{1,2}(,\d{1,2})*$` → the passes; empty when it is not that.
fn ending_passes(value: &str) -> Vec<u32> {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.iter().all(|p| super::values::digits(p, 2)) {
        parts.iter().filter_map(|p| p.parse().ok()).collect()
    } else {
        Vec::new()
    }
}

/// `A-minor`: one `-` between two parts without blanks or hyphens.
fn key_value(value: &str) -> Option<crate::theory::key::Key> {
    let (tonic, mode) = value.split_once('-')?;
    let ok = |s: &str| !s.is_empty() && !s.contains(['-', ' ']);
    if !ok(tonic) || !ok(mode) {
        return None;
    }
    parse_key(&format!("{tonic} {mode}"))
}

fn dynamic_of(value: &str) -> Option<Dynamic> {
    super::types::DYNAMICS
        .iter()
        .copied()
        .find(|d| d.as_str() == value)
}

fn hairpin_of(value: &str) -> Option<Hairpin> {
    super::types::HAIRPINS
        .iter()
        .copied()
        .find(|h| h.as_str() == value)
}

// ---------- printer ----------

fn gcd(mut a: Ticks, mut b: Ticks) -> Ticks {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `[Am]` in INTL ASCII, or `[N.C.]`.
pub fn print_chord_mark(chord: Option<&Chord>) -> String {
    match chord {
        None => String::from("[N.C.]"),
        Some(c) => format!(
            "[{}]",
            print_chord(
                c,
                &INTL,
                PrintOptions {
                    typography: Typography::Ascii
                }
            )
        ),
    }
}

/// What printing a bar needs: the family and the track of its atoms.
#[derive(Clone, Copy)]
pub struct BarPrintContext<'a> {
    /// The family.
    pub family: &'a dyn SongFamily,
    /// The track.
    pub track: &'a SongTrack,
}

/// The canonical bar line. `meter_before` — the meter in effect before the bar (chart slots).
pub fn print_bar(bar: &SongBar, ctx: &BarPrintContext<'_>, meter_before: Meter) -> String {
    let mut parts: Vec<String> =
        alloc::vec![String::from(if bar.repeat_start { "|:" } else { "|" })];
    if !bar.ending.is_empty() {
        let e: Vec<String> = bar.ending.iter().map(|p| format!("{p}")).collect();
        parts.push(format!("ending={}", e.join(",")));
    }
    if let Some(m) = bar.meter {
        parts.push(format!("meter={}", print_meter(m)));
    }
    if let Some(t) = bar.tempo {
        parts.push(format!("tempo={t}"));
    }
    if let Some(s) = &bar.strum {
        parts.push(format!("strum={s}"));
    }
    if let Some(s) = bar.swing {
        parts.push(format!("swing={}", js::number(s)));
    }
    match bar.key {
        Some(KeyChange::None) => parts.push(String::from("key=none")),
        Some(KeyChange::Key(k)) => {
            parts.push(format!("key={}", print_key(k).replacen(' ', "-", 1)))
        }
        None => {}
    }
    if let Some(d) = bar.dynamic {
        parts.push(format!("dyn={}", d.as_str()));
    }
    if let Some(h) = bar.hairpin {
        parts.push(format!("hairpin={}", h.as_str()));
    }
    for (k, v) in &bar.extra {
        parts.push(format!("{k}={v}"));
    }
    let chords = &bar.chords;
    if bar.voices.is_empty() {
        let total = bar_ticks(bar.meter.unwrap_or(meter_before)).unwrap_or(0);
        let mut unit = total;
        for c in chords {
            unit = gcd(unit, c.at);
        }
        let mut at: Ticks = 0;
        // A unit that is not positive is outside the model's invariants: no slots.
        while unit > 0 && at < total {
            match chords.iter().find(|ch| ch.at == at) {
                Some(c) => parts.push(print_chord_mark(c.chord.as_ref())),
                None => parts.push(String::from("-")),
            }
            at += unit;
        }
    } else {
        let mut placed: Vec<Ticks> = Vec::new();
        let mut voice_texts: Vec<String> = Vec::new();
        for (v, voice) in bar.voices.iter().enumerate() {
            let mut items: Vec<String> = Vec::new();
            if let Some(label) = bar.labels.get(v) {
                items.push(format!("{label}:"));
            }
            let mut dur: Option<Ticks> = None;
            let mut onset: Ticks = 0;
            for beat in voice {
                if let Some(c) = chords.iter().find(|ch| ch.at == onset) {
                    if !placed.contains(&onset) {
                        items.push(print_chord_mark(c.chord.as_ref()));
                        placed.push(onset);
                    }
                }
                if Some(beat.dur) != dur {
                    // A duration without a spelling is outside the model's invariants.
                    items.push(
                        print_duration(beat.dur).unwrap_or_else(|| format!(":?{}", beat.dur)),
                    );
                    dur = Some(beat.dur);
                }
                items.push(print_beat(beat, ctx));
                onset = onset.saturating_add(beat.dur);
            }
            voice_texts.push(items.join(" "));
        }
        parts.push(voice_texts.join(" & "));
    }
    match bar.repeat_end {
        Some(2) => parts.push(String::from(":|")),
        Some(n) => parts.push(format!(":|x{n}")),
        None => {}
    }
    parts.join(" ")
}

/// A beat: `r`, an atom, or a group `( … )` with the beat techniques after it.
pub fn print_beat(beat: &SongBeat, ctx: &BarPrintContext<'_>) -> String {
    if beat.notes.is_empty() {
        return String::from("r");
    }
    let bfx = ctx.family.print_beat_effects(beat);
    if let [note] = beat.notes.as_slice() {
        return ctx.family.print_note(note, ctx.track, &bfx);
    }
    let inner: Vec<String> = beat
        .notes
        .iter()
        .map(|n| ctx.family.print_note(n, ctx.track, &[]))
        .collect();
    if bfx.is_empty() {
        format!("({})", inner.join(" "))
    } else {
        format!("({}){{{}}}", inner.join(" "), bfx.join(" "))
    }
}
