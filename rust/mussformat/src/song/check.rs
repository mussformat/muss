//! The musical rules of a song — on the MODEL, so they hold for any [`SongDoc`], a parsed text or a
//! fragment built by the song algebra. A problem points at a model path; `parse_work` turns the path
//! into a line and a column (`locate`).

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::codes::{SongIssueArgs, SongIssueCode, SongSeverity};
use super::durations::{DurationSpelling, duration_spelling, spelling_ticks, tuplet_time};
use super::families::fretted::FRETTED;
use super::family::SongFamily;
use super::timeline::{PlayStep, unroll};
use super::types::{
    SONG_LIMITS, SongBar, SongBeat, SongDoc, SongNotation, SongSection, TabEffect, WorkNote,
};
use crate::patterns::notation::parse_pattern;
use crate::time::meter::{Meter, bar_ticks, same_meter};
use crate::time::ticks::Ticks;

/// An entry of `form`, or the form line itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormPlace {
    /// The entry at this index.
    Entry(usize),
    /// The line.
    Line,
}

/// A place in the model. `attr` names an attribute of the section or bar line, or a track key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct SongPath {
    /// The section index.
    pub section: Option<usize>,
    /// The bar index.
    pub bar: Option<usize>,
    /// The voice index.
    pub voice: Option<usize>,
    /// The beat index.
    pub beat: Option<usize>,
    /// An attribute.
    pub attr: Option<String>,
    /// A track key.
    pub track: Option<String>,
    /// An entry of `form`, or the form line.
    pub form: Option<FormPlace>,
}

impl SongPath {
    fn section(si: usize) -> SongPath {
        SongPath {
            section: Some(si),
            ..SongPath::default()
        }
    }

    fn bar(si: usize, bi: usize) -> SongPath {
        SongPath {
            section: Some(si),
            bar: Some(bi),
            ..SongPath::default()
        }
    }

    fn beat(si: usize, bi: usize, voice: usize, beat: usize) -> SongPath {
        SongPath {
            section: Some(si),
            bar: Some(bi),
            voice: Some(voice),
            beat: Some(beat),
            ..SongPath::default()
        }
    }

    fn with_attr(mut self, attr: &str) -> SongPath {
        self.attr = Some(attr.into());
        self
    }
}

/// A problem of a song, at a model path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongProblem {
    /// The code's severity.
    pub severity: SongSeverity,
    /// The code.
    pub code: SongIssueCode,
    /// Where.
    pub at: SongPath,
    /// The arguments.
    pub args: SongIssueArgs,
}

/// Frets a natural harmonic sounds on.
const HARMONIC_NODES: [u32; 9] = [3, 4, 5, 7, 9, 12, 16, 19, 24];

struct Out(Vec<SongProblem>);

impl Out {
    fn add(&mut self, code: SongIssueCode, at: SongPath, args: SongIssueArgs) {
        self.0.push(SongProblem {
            severity: code.severity(),
            code,
            at,
            args,
        });
    }
}

/// The musical rules of `doc`. `family`: the module of the track's family, for the rules on its notes
/// (ties); `None` — [`FRETTED`] for a `fretted` track, no tie rules otherwise.
pub fn check_song(doc: &SongDoc, family: Option<&dyn SongFamily>) -> Vec<SongProblem> {
    let family: Option<&dyn SongFamily> = match family {
        Some(f) => Some(f),
        None if doc.track.family == "fretted" => Some(&FRETTED),
        None => None,
    };
    let mut out = Out(Vec::new());
    let (capo, frets) = (doc.track.capo, doc.track.frets);
    if capo > frets {
        out.add(
            SongIssueCode::CapoOutOfRange,
            SongPath {
                track: Some("capo".into()),
                ..SongPath::default()
            },
            SongIssueArgs::new().with("capo", capo).with("frets", frets),
        );
    }

    // Ids in the order they first appear, with their first section.
    let mut ids: Vec<(&str, usize)> = Vec::new();
    for (si, s) in doc.sections.iter().enumerate() {
        if ids.iter().any(|(id, _)| *id == s.id) {
            out.add(
                SongIssueCode::DuplicateSection,
                SongPath::section(si),
                SongIssueArgs::new().with("section", s.id.as_str()),
            );
        } else {
            ids.push((&s.id, si));
        }
    }
    for (fi, id) in doc.form.iter().enumerate() {
        if !ids.iter().any(|(x, _)| x == id) {
            out.add(
                SongIssueCode::UnknownSection,
                SongPath {
                    form: Some(FormPlace::Entry(fi)),
                    ..SongPath::default()
                },
                SongIssueArgs::new().with("section", id.as_str()),
            );
        }
    }
    for (id, si) in &ids {
        if !doc.form.iter().any(|f| f == id) {
            out.add(
                SongIssueCode::UnusedSection,
                SongPath::section(*si),
                SongIssueArgs::new().with("section", *id),
            );
        }
    }

    let mut played: BTreeMap<&str, usize> = BTreeMap::new();
    for (si, section) in doc.sections.iter().enumerate() {
        check_section(doc, section, si, &mut out);
        let order = check_repeats(&section.bars, si, &mut out);
        // A tie continues a note of the family's: same position, same pitch.
        if let (Some(order), Some(family)) = (&order, family) {
            if family.checks_ties() {
                check_ties(doc, family, section, si, order, &mut out);
            }
        }
        played
            .entry(&section.id)
            .or_insert(order.as_ref().map_or(section.bars.len(), Vec::len));
    }
    let bars: usize = doc
        .form
        .iter()
        .map(|id| played.get(id.as_str()).copied().unwrap_or(0))
        .sum();
    if bars > SONG_LIMITS.played_bars {
        out.add(
            SongIssueCode::SongTooLong,
            SongPath {
                form: Some(FormPlace::Line),
                ..SongPath::default()
            },
            SongIssueArgs::new()
                .with("bars", bars)
                .with("limit", SONG_LIMITS.played_bars),
        );
    }
    out.0
}

fn check_section(doc: &SongDoc, section: &SongSection, si: usize, out: &mut Out) {
    let (capo, frets) = (doc.track.capo, doc.track.frets);
    let fretted = doc.track.family == "fretted";
    let chart = doc.notation == SongNotation::Chart;
    if !chart && section.strum.is_some() {
        out.add(
            SongIssueCode::StrumInTab,
            SongPath::section(si).with_attr("strum"),
            SongIssueArgs::new(),
        );
    }
    let mut meter: Meter = doc.meter;
    let mut strum: Option<&String> = section.strum.as_ref();
    let mut missing_strum = false;
    for (bi, bar) in section.bars.iter().enumerate() {
        let where_ = SongPath::bar(si, bi);
        let meter_changed = bar.meter.is_some_and(|m| !same_meter(m, meter));
        meter = bar.meter.unwrap_or(meter);
        let total = bar_ticks(meter).unwrap_or(0);
        if chart {
            if !bar.voices.is_empty() {
                out.add(
                    SongIssueCode::BeatsInChart,
                    where_.clone(),
                    SongIssueArgs::new(),
                );
            }
            if bi == 0 && bar.chords.first().map(|c| c.at) != Some(0) {
                out.add(
                    SongIssueCode::ChartSectionWithoutChord,
                    where_.clone(),
                    SongIssueArgs::new(),
                );
            }
            let strum_changed = bar.strum.is_some() && bar.strum.as_ref() != strum;
            if bar.strum.is_some() {
                strum = bar.strum.as_ref();
            }
            match strum {
                None => {
                    if !missing_strum {
                        out.add(
                            SongIssueCode::MissingStrum,
                            where_.clone(),
                            SongIssueArgs::new(),
                        );
                    }
                    missing_strum = true;
                }
                Some(pattern) if bi == 0 || strum_changed || meter_changed => {
                    let at = if bar.strum.is_some() {
                        where_.clone().with_attr("strum")
                    } else if bar.meter.is_some() {
                        where_.clone().with_attr("meter")
                    } else {
                        SongPath::section(si).with_attr("strum")
                    };
                    match parse_pattern(pattern, meter) {
                        Err(e) => out.add(
                            SongIssueCode::BadStrum,
                            at,
                            SongIssueArgs::new()
                                .with("reason", e.code.as_str())
                                .with("offset", e.offset),
                        ),
                        Ok(p) => {
                            for issue in &p.issues {
                                out.add(
                                    SongIssueCode::AgainstPendulum,
                                    at.clone(),
                                    SongIssueArgs::new()
                                        .with("offset", issue.offset)
                                        .with("expected", issue.expected.as_str()),
                                );
                            }
                        }
                    }
                }
                Some(_) => {}
            }
        } else {
            if bar.voices.is_empty() {
                out.add(
                    SongIssueCode::MissingBeats,
                    where_.clone(),
                    SongIssueArgs::new(),
                );
            }
            if bar.strum.is_some() {
                out.add(
                    SongIssueCode::StrumInTab,
                    where_.clone().with_attr("strum"),
                    SongIssueArgs::new(),
                );
            }
        }
        for (vi, voice) in bar.voices.iter().enumerate() {
            let mut sum: Ticks = 0;
            for (ki, beat) in voice.iter().enumerate() {
                let at = SongPath::beat(si, bi, vi, ki);
                sum = sum.saturating_add(beat.dur);
                if beat.brush.is_some() && beat.notes.len() < 2 {
                    out.add(
                        SongIssueCode::BrushOnSingleNote,
                        at.clone(),
                        SongIssueArgs::new(),
                    );
                }
                if fretted {
                    for n in &beat.notes {
                        let WorkNote::Tab(n) = n else { continue };
                        if capo <= frets && u64::from(n.fret) + u64::from(capo) > u64::from(frets) {
                            out.add(
                                SongIssueCode::FretOutOfRange,
                                at.clone(),
                                SongIssueArgs::new()
                                    .with("fret", n.fret)
                                    .with("capo", capo)
                                    .with("frets", frets),
                            );
                        }
                        if n.effects.iter().any(|e| matches!(e, TabEffect::Harmonic))
                            && !HARMONIC_NODES.contains(&n.fret)
                        {
                            out.add(
                                SongIssueCode::HarmonicOffNode,
                                at.clone(),
                                SongIssueArgs::new().with("fret", n.fret),
                            );
                        }
                    }
                }
            }
            if sum != total {
                out.add(
                    SongIssueCode::BadBarLength,
                    SongPath::beat(si, bi, vi, 0),
                    SongIssueArgs::new()
                        .with("actual", sum)
                        .with("expected", total),
                );
            }
            let durs: Vec<Ticks> = voice.iter().map(|b| b.dur).collect();
            if let Some((ki, tuplet)) = check_tuplets(&durs) {
                out.add(
                    SongIssueCode::IncompleteTuplet,
                    SongPath::beat(si, bi, vi, ki),
                    SongIssueArgs::new().with("tuplet", tuplet),
                );
            }
        }
    }
}

/// Tuplets come in whole groups: a run of beats with the same tuplet must fill a whole number of
/// `m` plain values of its shortest note (three triplet eighths = one quarter). The first incomplete
/// run of a voice: its first beat and its tuplet.
fn check_tuplets(durs: &[Ticks]) -> Option<(usize, u32)> {
    let mut k = 0;
    while k < durs.len() {
        let Some(tuplet) = duration_spelling(durs[k]).and_then(|s| s.tuplet) else {
            k += 1;
            continue;
        };
        let first = k;
        let mut total: Ticks = 0;
        let mut base: Option<Ticks> = None;
        while k < durs.len() {
            let Some(sk) = duration_spelling(durs[k]).filter(|s| s.tuplet == Some(tuplet)) else {
                break;
            };
            total += durs[k];
            let plain = spelling_ticks(DurationSpelling {
                value: sk.value,
                dots: sk.dots,
                tuplet: None,
            });
            base = match (base, plain) {
                (Some(b), Some(p)) => Some(b.min(p)),
                (b, p) => b.or(p),
            };
            k += 1;
        }
        let m = Ticks::from(tuplet_time(tuplet).unwrap_or(1));
        let group = m * base.unwrap_or(1);
        if group == 0 || total % group != 0 {
            return Some((first, tuplet));
        }
    }
    None
}

/// Repeats and voltas: repeats are flat; inside a repeat, ONE group of endings with the same passes
/// runs up to `:|`; the last ending follows `:|` and includes the last pass; together they cover
/// passes 1…n once each. One problem per repeat group. Returns the play order when the layout is
/// valid.
fn check_repeats(bars: &[SongBar], si: usize, out: &mut Out) -> Option<Vec<PlayStep>> {
    let mut consumed: Vec<bool> = alloc::vec![false; bars.len()];
    let mut ok = true;
    let mut open: Option<usize> = None;
    let mut start = 0;
    let mut i = 0;
    let mut fail = |out: &mut Out, code: SongIssueCode, bar: usize, args: SongIssueArgs| {
        out.add(code, SongPath::bar(si, bar), args);
        ok = false;
    };
    while i < bars.len() {
        let b = &bars[i];
        if b.repeat_start {
            if open.is_some() {
                fail(out, SongIssueCode::NestedRepeat, i, SongIssueArgs::new());
                return None;
            }
            open = Some(i);
            start = i;
        }
        let Some(times) = b.repeat_end else {
            i += 1;
            continue;
        };
        let (error, after) = group(bars, start, i, times, &mut consumed);
        if let Some((code, bar, args)) = error {
            fail(out, code, bar, args);
            for c in consumed.iter_mut().take(after).skip(start) {
                *c = true;
            }
        }
        open = None;
        start = after;
        i = after;
    }
    if let Some(open) = open {
        fail(
            out,
            SongIssueCode::UnclosedRepeat,
            open,
            SongIssueArgs::new(),
        );
        for c in consumed.iter_mut().skip(open) {
            *c = true;
        }
    }
    for k in 0..bars.len() {
        if !bars[k].ending.is_empty()
            && !consumed[k]
            && !(k > 0 && !bars[k - 1].ending.is_empty() && !consumed[k - 1])
        {
            fail(
                out,
                SongIssueCode::EndingOutsideRepeat,
                k,
                SongIssueArgs::new(),
            );
        }
    }
    ok.then(|| unroll(bars))
}

type GroupError = (SongIssueCode, usize, SongIssueArgs);

/// The layout of the repeat `start…end` of `times` passes and its last ending: the error, and the
/// bar after the last ending.
fn group(
    bars: &[SongBar],
    start: usize,
    end: usize,
    times: u32,
    consumed: &mut [bool],
) -> (Option<GroupError>, usize) {
    let mut after = end + 1;
    while after < bars.len() && !bars[after].ending.is_empty() {
        consumed[after] = true;
        after += 1;
    }
    let error = group_error(bars, start, end, times, after, consumed);
    (error, after)
}

fn group_error(
    bars: &[SongBar],
    start: usize,
    end: usize,
    times: u32,
    after: usize,
    consumed: &mut [bool],
) -> Option<GroupError> {
    let none = SongIssueArgs::new;
    let mut first: Option<usize> = None;
    let mut k = end;
    while k >= start && !bars[k].ending.is_empty() {
        first = Some(k);
        if k == 0 {
            break;
        }
        k -= 1;
    }
    let mut k = start;
    while k < first.unwrap_or(end + 1) {
        if !bars[k].ending.is_empty() {
            while k < bars.len() && !bars[k].ending.is_empty() {
                k += 1;
            }
            return Some((SongIssueCode::BarBetweenEndings, k, none()));
        }
        k += 1;
    }
    let Some(first) = first else {
        return (after > end + 1).then(|| (SongIssueCode::EndingOutsideRepeat, end + 1, none()));
    };
    for c in consumed.iter_mut().take(end + 1).skip(first) {
        *c = true;
    }
    let inside = &bars[first].ending;
    for (k, b) in bars.iter().enumerate().take(end + 1).skip(first + 1) {
        if b.ending != *inside {
            return Some((SongIssueCode::EndingLayout, k, none()));
        }
    }
    if after == end + 1 {
        return Some((
            SongIssueCode::LastEndingPass,
            end,
            SongIssueArgs::new().with("pass", times),
        ));
    }
    let last = &bars[end + 1].ending;
    for (k, b) in bars.iter().enumerate().take(after).skip(end + 1) {
        if b.ending != *last || b.repeat_start || b.repeat_end.is_some() {
            return Some((SongIssueCode::EndingLayout, k, none()));
        }
    }
    if !last.contains(&times) {
        return Some((
            SongIssueCode::LastEndingPass,
            end + 1,
            SongIssueArgs::new().with("pass", times),
        ));
    }
    let mut passes: Vec<u32> = inside.iter().chain(last.iter()).copied().collect();
    passes.sort_unstable();
    let times_len = usize::try_from(times).unwrap_or(usize::MAX);
    if passes.len() != times_len
        || passes
            .iter()
            .enumerate()
            .any(|(k, &p)| u64::from(p) != k as u64 + 1)
    {
        return Some((
            SongIssueCode::BadEndings,
            first,
            SongIssueArgs::new().with("times", times),
        ));
    }
    None
}

/// A tie continues a note of the previous beat of its voice — the same one by the family's
/// `continues` — in PLAY order (through a repeat, from every bar that can precede it); never across
/// a section boundary. A labelled voice is its label, not its place in the bar.
fn check_ties(
    doc: &SongDoc,
    family: &dyn SongFamily,
    section: &SongSection,
    si: usize,
    order: &[PlayStep],
    out: &mut Out,
) {
    let mut reported: Vec<(usize, usize, usize, usize)> = Vec::new();
    // Voice (its label, else its index) → its last beat; a voice the bar does not play is dropped.
    let mut last: Vec<(String, &SongBeat)> = Vec::new();
    for step in order {
        let Some(bar) = section.bars.get(step.bar) else {
            continue;
        };
        let mut next: Vec<(String, &SongBeat)> = Vec::new();
        for (v, voice) in bar.voices.iter().enumerate() {
            let slot = bar
                .labels
                .get(v)
                .cloned()
                .unwrap_or_else(|| alloc::format!("{v}"));
            let mut prev: Option<&SongBeat> =
                last.iter().find(|(s, _)| *s == slot).map(|(_, b)| *b);
            for (k, beat) in voice.iter().enumerate() {
                for (ni, n) in beat.notes.iter().enumerate() {
                    if !n.tie() {
                        continue;
                    }
                    if prev.is_some_and(|p| p.notes.iter().any(|p| family.continues(n, p))) {
                        continue;
                    }
                    let key = (step.bar, v, k, ni);
                    if reported.contains(&key) {
                        continue;
                    }
                    reported.push(key);
                    out.add(
                        SongIssueCode::TieWithoutOrigin,
                        SongPath::beat(si, step.bar, v, k),
                        family.note_args(n, &doc.track),
                    );
                }
                prev = Some(beat);
            }
            if let Some(p) = prev {
                match next.iter_mut().find(|(s, _)| *s == slot) {
                    Some(entry) => entry.1 = p,
                    None => next.push((slot, p)),
                }
            }
        }
        last = next;
    }
}
