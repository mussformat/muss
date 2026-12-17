//! Where a fragment came from: every section of a slice records its `origin` — the source song
//! revision, the section, its occurrence in the source form and the bar (and pass) it starts at. A
//! section of a fragment is a run of the source's PLAY order, so its k-th played bar is the source's
//! k-th from that start; a cut repeat is unrolled, so the written bars of the fragment map back only
//! through the source's own repeats — the source is needed, and is asked for by its reference (the
//! page has the song it cut from; a missing or changed song gives `None`).
//!
//! The reserved `+TICK` of an origin is kept by the reader and ignored here: version 1 cuts whole
//! bars.

use alloc::string::String;
use alloc::vec::Vec;

use super::span::{Span, spot_at};
use super::timeline::{SongTimeline, entry_after, played_bar_at, song_timeline};
use super::types::{SongDoc, SongRef};
use crate::time::ticks::Ticks;

/// A played bar of a source song.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongPlace {
    /// The source song.
    pub song: String,
    /// Its arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arrangement: Option<String>,
    /// Its revision.
    pub rev: String,
    /// The section id.
    pub section: String,
    /// Occurrence of the section in the source form, from 1.
    pub occurrence: u32,
    /// The source form entry, from 0 (with `bar` and `pass`: a spot of the source).
    pub at: usize,
    /// The written bar, from 0.
    pub bar: usize,
    /// The pass, from 1.
    pub pass: u32,
}

impl SongPlace {
    /// The song revision of the place.
    pub fn song_ref(&self) -> SongRef {
        SongRef {
            song: self.song.clone(),
            arrangement: self.arrangement.clone(),
            rev: self.rev.clone(),
        }
    }
}

/// One run of a fragment that is one run of a source song's play order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OriginSpan {
    /// The source song.
    #[cfg_attr(feature = "serde", serde(rename = "ref"))]
    pub song_ref: SongRef,
    /// The played bars of the source.
    pub span: Span,
}

struct Mapped {
    place: SongPlace,
    song_ref: SongRef,
    /// The played bar in the source timeline.
    index: usize,
    /// The source timeline, in the cache.
    source: usize,
}

/// Maps the played bars of a fragment to their sources, asking `source` once per song revision.
struct Mapper<'a, F> {
    fragment: &'a SongDoc,
    t: &'a SongTimeline,
    source: F,
    timelines: Vec<(SongRef, Option<SongTimeline>)>,
}

impl<F: FnMut(&SongRef) -> Option<SongDoc>> Mapper<'_, F> {
    fn map(&mut self, i: usize) -> Option<Mapped> {
        let b = self.t.bars.get(i)?;
        let o = self.fragment.sections.get(b.section)?.origin.as_ref()?;
        let key = o.song_ref();
        // One lookup per song revision: a source may build a new `SongDoc` on every call.
        let slot = match self.timelines.iter().position(|(k, _)| *k == key) {
            Some(slot) => slot,
            None => {
                let doc = (self.source)(&key);
                let st = doc.and_then(|d| song_timeline(&d).ok());
                self.timelines.push((key.clone(), st));
                self.timelines.len() - 1
            }
        };
        let st = self.timelines[slot].1.as_ref()?;
        let entry = st
            .sections
            .iter()
            .find(|s| s.section_id == o.section && s.occurrence == o.occurrence)?;
        let end = entry_after(entry.last).min(st.bars.len());
        let pass = o.pass.unwrap_or(1);
        let start = (entry.first..end).find(|&x| {
            let sb = &st.bars[x];
            u32::try_from(sb.bar).ok() == Some(o.bar) && sb.pass == pass
        })?;
        let index = start + (i.checked_sub(self.t.sections.get(b.form)?.first)?);
        if index >= end {
            return None;
        }
        let sb = &st.bars[index];
        Some(Mapped {
            place: SongPlace {
                song: o.song.clone(),
                arrangement: o.arrangement.clone(),
                rev: o.rev.clone(),
                section: o.section.clone(),
                occurrence: o.occurrence,
                at: entry.form,
                bar: sb.bar,
                pass: sb.pass,
            },
            song_ref: key,
            index,
            source: slot,
        })
    }
}

/// The source bar the fragment plays at performance tick `tick` (the fragment's cursor → the
/// song's); `timeline` is the fragment's, when the caller has it. `None` when the fragment has no
/// bars or no timeline, or the bar has no reachable origin.
pub fn origin_of(
    fragment: &SongDoc,
    tick: Ticks,
    source: impl FnMut(&SongRef) -> Option<SongDoc>,
    timeline: Option<&SongTimeline>,
) -> Option<SongPlace> {
    let own;
    let t = match timeline {
        Some(t) => t,
        None => {
            own = song_timeline(fragment).ok()?;
            &own
        }
    };
    if t.bars.is_empty() {
        return None;
    }
    let mut mapper = Mapper {
        fragment,
        t,
        source,
        timelines: Vec::new(),
    };
    mapper.map(played_bar_at(t, tick)).map(|m| m.place)
}

/// The source spans a fragment plays, in its order (the journal's key): a slice gives one, a
/// concatenation one per contiguous piece. `None` when a bar has no reachable origin (or the
/// fragment has no timeline).
pub fn span_of_origin(
    fragment: &SongDoc,
    source: impl FnMut(&SongRef) -> Option<SongDoc>,
) -> Option<Vec<OriginSpan>> {
    let t = song_timeline(fragment).ok()?;
    let mut mapper = Mapper {
        fragment,
        t: &t,
        source,
        timelines: Vec::new(),
    };
    // Runs: the first mapped bar and the index after the last.
    let mut runs: Vec<(Mapped, usize)> = Vec::new();
    for i in 0..t.bars.len() {
        let m = mapper.map(i)?;
        match runs.last_mut() {
            Some((last, end)) if last.song_ref == m.song_ref && *end == m.index => *end += 1,
            _ => {
                let end = m.index + 1;
                runs.push((m, end));
            }
        }
    }
    runs.into_iter()
        .map(|(m, end)| {
            let st = mapper.timelines[m.source].1.as_ref()?;
            Some(OriginSpan {
                song_ref: m.song_ref,
                span: Span {
                    from: spot_at(st, m.index).ok()?,
                    to: spot_at(st, end).ok()?,
                },
            })
        })
        .collect()
}
