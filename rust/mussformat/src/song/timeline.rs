//! The song timeline: the form and the repeats unrolled into PLAYED bars. Two tick systems live
//! here and nowhere else:
//!
//! - **performance ticks** — from 0 at the first entry of `form`, bars in play order (sound, loops);
//! - **document ticks** — sections laid out in `doc.sections` order, bars as written, a repeat once
//!   (what a tab view draws; its cursor and selection).
//!
//! [`to_doc_tick`] and [`to_perf_ticks`] translate. The context of a bar (meter, tempo, strum, swing)
//! comes from its PLACE in the document (the positional rule). Pure functions over a [`SongDoc`] that
//! passes [`check_song`](crate::check_song).

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::types::{Dynamic, Hairpin, KeyChange, SongBar, SongDoc, SongSection};
use crate::theory::key::Key;
use crate::time::meter::{
    Meter, MeterChange, MeterError, MeterMap, bar_ticks, constant_meter, meter_map,
};
use crate::time::tempo::{TempoMap, TempoPoint};
use crate::time::ticks::Ticks;

/// One played bar of a section: its written index and the pass of its repeat (from 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PlayStep {
    /// The written bar.
    pub bar: usize,
    /// The pass, from 1.
    pub pass: u32,
}

/// A repeat group: bars `start…end` (`|:` … `:|`), `times` passes, last endings `end + 1 … after − 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RepeatGroup {
    /// The first bar.
    pub start: usize,
    /// The bar with `:|`.
    pub end: usize,
    /// The passes.
    pub times: u32,
    /// The bar after the last ending.
    pub after: usize,
}

/// The repeat groups of a section with a valid layout: a group ends at `:|`, starts at its `|:` or —
/// without one — at the section start or right after the previous group; the bars with `ending`
/// that follow `:|` are its last ending.
pub fn repeat_groups(bars: &[SongBar]) -> Vec<RepeatGroup> {
    let mut groups = Vec::new();
    let mut from = 0;
    let mut i = 0;
    while i < bars.len() {
        let Some(times) = bars[i].repeat_end else {
            i += 1;
            continue;
        };
        let mut start = from;
        for (k, b) in bars.iter().enumerate().take(i + 1).skip(from) {
            if b.repeat_start {
                start = k;
            }
        }
        let mut after = i + 1;
        while after < bars.len() && !bars[after].ending.is_empty() {
            after += 1;
        }
        groups.push(RepeatGroup {
            start,
            end: i,
            times,
            after,
        });
        from = after;
        i = after;
    }
    groups
}

/// The play order of a section's bars: repeats and voltas unrolled, with pass numbers.
pub fn unroll(bars: &[SongBar]) -> Vec<PlayStep> {
    let mut steps = Vec::new();
    let mut next = 0;
    for g in repeat_groups(bars) {
        for k in next..g.start {
            steps.push(PlayStep { bar: k, pass: 1 });
        }
        for pass in 1..=g.times {
            for (k, b) in bars.iter().enumerate().take(g.end + 1).skip(g.start) {
                if b.ending.is_empty() || b.ending.contains(&pass) {
                    steps.push(PlayStep { bar: k, pass });
                }
            }
            if pass == g.times {
                for k in g.end + 1..g.after {
                    steps.push(PlayStep { bar: k, pass });
                }
            }
        }
        next = g.after;
    }
    for k in next..bars.len() {
        steps.push(PlayStep { bar: k, pass: 1 });
    }
    steps
}

/// What a written bar means by its place (the positional rule).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct BarContext {
    /// The meter.
    pub meter: Meter,
    /// The tempo.
    pub tempo: u32,
    /// The strum.
    pub strum: Option<String>,
    /// The swing.
    pub swing: Option<f64>,
    /// The key in effect: `doc.key`, changed by `key=`.
    pub key: Option<Key>,
    /// The dynamic in effect: `mf` at a section start, changed by `dyn=`.
    #[cfg_attr(feature = "serde", serde(rename = "dyn"))]
    pub dynamic: Dynamic,
    /// A hairpin in effect: from `hairpin=` to the next `dyn=` (which ends it) or `hairpin=none`.
    pub hairpin: Hairpin,
    /// Document ticks from the section start.
    pub doc_start: Ticks,
}

/// The context of every bar of `section` of `doc`.
pub fn bar_contexts(doc: &SongDoc, section: &SongSection) -> Vec<BarContext> {
    let mut meter = doc.meter;
    let mut tempo = doc.tempo;
    let mut strum = section.strum.clone();
    let mut swing = section.swing;
    let mut key = doc.key;
    let mut dynamic = Dynamic::Mf;
    let mut hairpin = Hairpin::None;
    let mut at: Ticks = 0;
    section
        .bars
        .iter()
        .map(|b| {
            meter = b.meter.unwrap_or(meter);
            tempo = b.tempo.unwrap_or(tempo);
            if b.strum.is_some() {
                strum.clone_from(&b.strum);
            }
            swing = b.swing.or(swing);
            key = match b.key {
                Some(KeyChange::None) => None,
                Some(KeyChange::Key(k)) => Some(k),
                None => key,
            };
            hairpin = match (b.hairpin, b.dynamic) {
                (Some(h), _) => h,
                (None, Some(_)) => Hairpin::None,
                (None, None) => hairpin,
            };
            dynamic = b.dynamic.unwrap_or(dynamic);
            let c = BarContext {
                meter,
                tempo,
                strum: strum.clone(),
                swing,
                key,
                dynamic,
                hairpin,
                doc_start: at,
            };
            at += bar_ticks(meter).unwrap_or(0);
            c
        })
        .collect()
}

/// What is in effect before the first bar of `section` of `doc` (the positional rule, §5.4): the
/// song's meter, tempo and key, the section's strum and swing, `mf` and no hairpin; `doc_start` 0.
/// The context [`bar_attributes`] writes a section's first bar after.
pub fn section_start(doc: &SongDoc, section: &SongSection) -> BarContext {
    BarContext {
        meter: doc.meter,
        tempo: doc.tempo,
        strum: section.strum.clone(),
        swing: section.swing,
        key: doc.key,
        dynamic: Dynamic::Mf,
        hairpin: Hairpin::None,
        doc_start: 0,
    }
}

/// The attributes a bar writes (§5.3): what [`bar_attributes`] gives; each `None` is not written.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct BarAttributes {
    /// `meter=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub meter: Option<Meter>,
    /// `tempo=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tempo: Option<u32>,
    /// `strum=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub strum: Option<String>,
    /// `swing=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub swing: Option<f64>,
    /// `key=`: a key, or `none`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub key: Option<KeyChange>,
    /// `dyn=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, rename = "dyn", skip_serializing_if = "Option::is_none")
    )]
    pub dynamic: Option<Dynamic>,
    /// `hairpin=`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hairpin: Option<Hairpin>,
}

impl BarAttributes {
    /// Writes the attributes on `bar`, which then writes exactly these: the bar's own `meter=`,
    /// `tempo=`, `strum=`, `swing=`, `key=`, `dyn=` and `hairpin=` are replaced, the ones not given
    /// cleared. Its other attributes (`ending=`, repeats, unknown ones) and its content are kept.
    pub fn apply(&self, bar: &mut SongBar) {
        bar.meter = self.meter;
        bar.tempo = self.tempo;
        bar.strum.clone_from(&self.strum);
        bar.swing = self.swing;
        bar.key = self.key;
        bar.dynamic = self.dynamic;
        bar.hairpin = self.hairpin;
    }
}

/// The fewest attributes a bar writes so that, read after `before`, it means `ctx` (the inverse of
/// [`bar_contexts`]; `doc_start` is not an attribute and is not compared).
///
/// `before` is what is in effect before the bar: the context of the bar before it in the section,
/// or for a section's first bar [`section_start`]. `None` — nothing in effect is known — writes
/// every attribute the bar can: `meter=`, `tempo=`, `key=` (a key or `none`), `dyn=`, and `strum=`,
/// `swing=` and `hairpin=` when `ctx` has one; read after any context it means `ctx`, unless the
/// section starts a strum or a swing `ctx` has not.
///
/// One by one: `meter=`, `tempo=`, `strum=`, `swing=` when they differ; `key=` when the key differs
/// (`key=none` when `ctx` has none); `dyn=` when the dynamic differs, with `hairpin=` when `ctx`
/// has one (a `dyn=` ends a hairpin); with the same dynamic, `hairpin=` when it differs. `None` when
/// no bar can follow `before` with `ctx`: a strum or a swing in effect is never unset.
pub fn bar_attributes(before: Option<&BarContext>, ctx: &BarContext) -> Option<BarAttributes> {
    let Some(b) = before else {
        return Some(BarAttributes {
            meter: Some(ctx.meter),
            tempo: Some(ctx.tempo),
            strum: ctx.strum.clone(),
            swing: ctx.swing,
            key: Some(ctx.key.map_or(KeyChange::None, KeyChange::Key)),
            dynamic: Some(ctx.dynamic),
            hairpin: (ctx.hairpin != Hairpin::None).then_some(ctx.hairpin),
        });
    };
    if (ctx.strum.is_none() && b.strum.is_some()) || (ctx.swing.is_none() && b.swing.is_some()) {
        return None;
    }
    let dynamic = (ctx.dynamic != b.dynamic).then_some(ctx.dynamic);
    let hairpin = if dynamic.is_some() {
        (ctx.hairpin != Hairpin::None).then_some(ctx.hairpin)
    } else {
        (ctx.hairpin != b.hairpin).then_some(ctx.hairpin)
    };
    Some(BarAttributes {
        meter: (ctx.meter != b.meter).then_some(ctx.meter),
        tempo: (ctx.tempo != b.tempo).then_some(ctx.tempo),
        strum: ctx.strum.clone().filter(|_| ctx.strum != b.strum),
        swing: ctx.swing.filter(|_| ctx.swing != b.swing),
        key: (ctx.key != b.key).then_some(ctx.key.map_or(KeyChange::None, KeyChange::Key)),
        dynamic,
        hairpin,
    })
}

/// A bar as it is played.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct PlayedBar {
    /// Index in `doc.form`.
    pub form: usize,
    /// Which entry of this section id in `form` it is, from 1.
    pub occurrence: u32,
    /// Index in `doc.sections`.
    pub section: usize,
    /// Written bar of the section, from 0.
    pub bar: usize,
    /// Repeat pass, from 1.
    pub pass: u32,
    /// Performance ticks.
    pub start: Ticks,
    /// Its length.
    pub dur: Ticks,
    /// The meter.
    pub meter: Meter,
    /// The tempo.
    pub tempo: u32,
    /// The strum.
    pub strum: Option<String>,
    /// The swing.
    pub swing: Option<f64>,
    /// The key.
    pub key: Option<Key>,
    /// The dynamic.
    #[cfg_attr(feature = "serde", serde(rename = "dyn"))]
    pub dynamic: Dynamic,
    /// The hairpin.
    pub hairpin: Hairpin,
    /// Document ticks.
    pub doc_start: Ticks,
}

/// One entry of the form in performance ticks; `first…last` — its played bars.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SectionSpan {
    /// The section id.
    pub section_id: String,
    /// Index in `doc.sections`.
    pub section: usize,
    /// From 1.
    pub occurrence: u32,
    /// Index in `doc.form`.
    pub form: usize,
    /// Performance ticks.
    pub start: Ticks,
    /// Performance ticks.
    pub end: Ticks,
    /// The first played bar.
    pub first: usize,
    /// The last played bar (`first − 1` for a section without bars).
    pub last: isize,
}

/// The timeline of a song.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SongTimeline {
    /// The played bars.
    pub bars: Vec<PlayedBar>,
    /// One per entry of `form`.
    pub sections: Vec<SectionSpan>,
    /// By played bar.
    pub meters: MeterMap,
    /// The tempo map.
    pub tempo: TempoMap,
    /// Performance ticks of the whole song.
    pub ticks: Ticks,
    /// Document ticks: every section once, as written.
    pub doc_ticks: Ticks,
}

/// Why a song has no timeline: it does not pass [`check_song`](crate::check_song).
#[derive(Debug, Clone, PartialEq)]
pub enum TimelineError {
    /// The form names a section the song does not have.
    NoSection(String),
    /// A meter the map cannot hold.
    Meter(MeterError),
}

impl fmt::Display for TimelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimelineError::NoSection(id) => write!(f, "No section {id}"),
            TimelineError::Meter(e) => write!(f, "{e}"),
        }
    }
}

/// The timeline of `doc`.
pub fn song_timeline(doc: &SongDoc) -> Result<SongTimeline, TimelineError> {
    let contexts: Vec<Vec<BarContext>> =
        doc.sections.iter().map(|s| bar_contexts(doc, s)).collect();
    let steps: Vec<Vec<PlayStep>> = doc.sections.iter().map(|s| unroll(&s.bars)).collect();
    let mut section_doc_start: Vec<Ticks> = Vec::new();
    let mut doc_ticks: Ticks = 0;
    for c in &contexts {
        section_doc_start.push(doc_ticks);
        for b in c {
            doc_ticks += bar_ticks(b.meter).unwrap_or(0);
        }
    }

    let mut bars: Vec<PlayedBar> = Vec::new();
    let mut sections: Vec<SectionSpan> = Vec::new();
    let mut seen: Vec<(&str, u32)> = Vec::new();
    let mut tick: Ticks = 0;
    for (form, id) in doc.form.iter().enumerate() {
        // The last section of the id, as a map from ids keeps it (`check_song` keeps ids distinct).
        let Some(si) = doc.sections.iter().rposition(|s| s.id == *id) else {
            return Err(TimelineError::NoSection(id.clone()));
        };
        let occurrence = match seen.iter_mut().find(|(k, _)| *k == id.as_str()) {
            Some(slot) => {
                slot.1 += 1;
                slot.1
            }
            None => {
                seen.push((id, 1));
                1
            }
        };
        let first = bars.len();
        let start = tick;
        for step in &steps[si] {
            let Some(c) = contexts[si].get(step.bar) else {
                continue;
            };
            let dur = bar_ticks(c.meter).map_err(TimelineError::Meter)?;
            bars.push(PlayedBar {
                form,
                occurrence,
                section: si,
                bar: step.bar,
                pass: step.pass,
                start: tick,
                dur,
                meter: c.meter,
                tempo: c.tempo,
                strum: c.strum.clone(),
                swing: c.swing,
                key: c.key,
                dynamic: c.dynamic,
                hairpin: c.hairpin,
                doc_start: section_doc_start[si] + c.doc_start,
            });
            tick += dur;
        }
        sections.push(SectionSpan {
            section_id: id.clone(),
            section: si,
            occurrence,
            form,
            start,
            end: tick,
            first,
            last: bars.len() as isize - 1,
        });
    }

    let mut tempo: TempoMap = Vec::new();
    for b in &bars {
        if tempo.last().map(|p| p.bpm) != Some(f64::from(b.tempo)) {
            tempo.push(TempoPoint {
                tick: b.start,
                bpm: f64::from(b.tempo),
            });
        }
    }
    let meters = if bars.is_empty() {
        constant_meter(doc.meter)
    } else {
        let changes: Vec<MeterChange> = bars
            .iter()
            .enumerate()
            .map(|(i, b)| MeterChange {
                bar: u32::try_from(i).unwrap_or(u32::MAX),
                meter: b.meter,
            })
            .collect();
        meter_map(&changes)
    }
    .map_err(TimelineError::Meter)?;
    Ok(SongTimeline {
        bars,
        sections,
        meters,
        tempo: if tempo.is_empty() {
            alloc::vec![TempoPoint {
                tick: 0,
                bpm: f64::from(doc.tempo),
            }]
        } else {
            tempo
        },
        ticks: tick,
        doc_ticks,
    })
}

/// The played bar sounding at performance tick `tick` (the last one at or past the end).
pub fn played_bar_at(t: &SongTimeline, tick: Ticks) -> usize {
    let (mut lo, mut hi) = (0usize, t.bars.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if t.bars[mid].start <= tick {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Performance tick → document tick (unique): what the tab view highlights.
pub fn to_doc_tick(t: &SongTimeline, tick: Ticks) -> Ticks {
    match t.bars.get(played_bar_at(t, tick)) {
        Some(b) => b.doc_start + (tick - b.start),
        None => 0,
    }
}

/// Document tick → every performance tick that plays it (a bar in a repeat plays more than once).
pub fn to_perf_ticks(t: &SongTimeline, doc_tick: Ticks) -> Vec<Ticks> {
    t.bars
        .iter()
        .filter(|b| doc_tick >= b.doc_start && doc_tick < b.doc_start + b.dur)
        .map(|b| b.start + (doc_tick - b.doc_start))
        .collect()
}

/// The index after the last played bar of an entry (`last` is `first − 1` for an entry without
/// bars).
pub(crate) fn entry_after(last: isize) -> usize {
    usize::try_from(last.saturating_add(1)).unwrap_or(0)
}
