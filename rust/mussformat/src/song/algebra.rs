//! The algebra of songs: a piece of a song is a [`SongDoc`], and so is a concatenation — printed,
//! parsed, checked, unrolled, played and drawn by the same functions as a whole song. Pure
//! functions; errors are data. The laws (spec §12.4): `slice(d, whole(d)) ≡ d`; `concat` is
//! associative with `empty` as identity; a cut at any `y` in `[x, z)` gives `slice(d, [x, z))` back;
//! durations add up; a slice prints as a valid text; `to_music(slice(d, s))` is `d`'s music in `s`
//! shifted to 0. `≡` — the same timeline and the same notes; the one difference a cut makes: a tie
//! whose origin is cut off is struck.
//!
//! The reference exports [`empty`] and [`repeat`] as `emptySong` and `repeatSong`; so does the crate
//! root ([`empty_song`](crate::empty_song), [`repeat_song`](crate::repeat_song)).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::span::{Span, SpanError, spot_index};
use super::timeline::{
    BarContext, PlayStep, TimelineError, bar_contexts, repeat_groups, song_timeline, unroll,
};
use super::types::{
    Dynamic, Hairpin, KeyChange, SectionOrigin, SongBar, SongDoc, SongRef, SongSection, SongTrack,
    WorkNote,
};
use super::values::print_song_ref;
use crate::theory::chord::Chord;
use crate::theory::key::{Key, same_key};
use crate::time::meter::same_meter;

/// Why a song cannot be sliced: it has no timeline, or the span is not played.
#[derive(Debug, Clone, PartialEq)]
pub enum SliceError {
    /// The song does not pass [`check_song`](crate::check_song): it has no timeline.
    Timeline(TimelineError),
    /// A spot of the span is not played, or the span runs backwards.
    Span(SpanError),
}

impl fmt::Display for SliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SliceError::Timeline(e) => write!(f, "{e}"),
            SliceError::Span(e) => write!(f, "{e}"),
        }
    }
}

impl From<SpanError> for SliceError {
    fn from(e: SpanError) -> Self {
        SliceError::Span(e)
    }
}

impl From<TimelineError> for SliceError {
    fn from(e: TimelineError) -> Self {
        SliceError::Timeline(e)
    }
}

/// Why two songs do not concatenate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum ConcatError {
    /// Another family, instrument, capo, tuning or voices.
    IncompatibleTrack,
    /// A chart and notes.
    IncompatibleNotation,
}

impl ConcatError {
    /// The code, as the reference names it (`incompatible-track`).
    pub const fn as_str(self) -> &'static str {
        match self {
            ConcatError::IncompatibleTrack => "incompatible-track",
            ConcatError::IncompatibleNotation => "incompatible-notation",
        }
    }
}

impl fmt::Display for ConcatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The result of [`concat()`]: the song, or why not.
pub type ConcatResult = Result<SongDoc, ConcatError>;

/// A song with no sections: the identity of [`concat()`] (its track and notation still count).
pub fn empty(like: &SongDoc) -> SongDoc {
    SongDoc {
        sections: Vec::new(),
        form: Vec::new(),
        ..like.clone()
    }
}

/// The played bars `span` of `doc` as a song. Every form entry the span touches becomes a section of
/// its own (a repeated occurrence is renamed `verse-2`, … — ids stay unique), whole when the entry is
/// whole, else cut by played bars: a repeat group wholly inside the cut keeps its notation, a cut one
/// is unrolled into exactly the bars that sound. The meaning is kept: the meter, tempo, strum,
/// swing, key, dynamic and hairpin in effect are stamped where the new place would change them (the
/// first bar of a cut section, the return of an unrolled repeat); a chart strum keeps its bar of the
/// pattern (rotated by the cut); a chart section starts with the chord sounding there; a tie whose
/// origin is cut off is struck.
///
/// With `song_ref` (the song revision `doc` is — the caller knows its `rev`), every section records
/// its `origin` and `meta.origin` is `[song_ref]`; without it, only whole entries keep the origin
/// they had.
pub fn slice(doc: &SongDoc, span: Span, song_ref: Option<&SongRef>) -> Result<SongDoc, SliceError> {
    let t = song_timeline(doc)?;
    let from = spot_index(&t, span.from)?;
    let to = spot_index(&t, span.to)?;
    if from > to {
        return Err(SliceError::Span(SpanError::Backwards));
    }
    let mut used: Vec<String> = Vec::new();
    let mut sections: Vec<SongSection> = Vec::new();
    for entry in &t.sections {
        let after = super::timeline::entry_after(entry.last);
        let a = from.max(entry.first) - entry.first;
        let b = to.min(after).saturating_sub(entry.first);
        if a >= b {
            continue;
        }
        let Some(source) = doc.sections.get(entry.section) else {
            continue;
        };
        let steps = unroll(&source.bars);
        let Some(first) = steps.get(a).copied() else {
            continue;
        };
        let whole_entry = a == 0 && b == steps.len();
        let mut section = if whole_entry {
            source.clone()
        } else {
            cut(doc, source, &steps, a, b.min(steps.len()))
        };
        let kept = section.origin.take();
        section.id = free_id(&source.id, &mut used);
        section.origin = match song_ref {
            Some(r) => Some(SectionOrigin {
                song: r.song.clone(),
                arrangement: r.arrangement.clone(),
                rev: r.rev.clone(),
                section: source.id.clone(),
                occurrence: entry.occurrence,
                bar: u32::try_from(first.bar).unwrap_or(u32::MAX),
                pass: (first.pass > 1).then_some(first.pass),
                tick: None,
            }),
            None if whole_entry => kept,
            None => None,
        };
        sections.push(section);
    }
    let mut meta = doc.meta.clone();
    if let Some(r) = song_ref {
        meta.origin = Some(alloc::vec![r.clone()]);
    }
    let form = sections.iter().map(|s| s.id.clone()).collect();
    Ok(SongDoc {
        meta,
        sections,
        form,
        ..doc.clone()
    })
}

/// The first of `id`, `id-2`, `id-3`, … not in `used`; marks it used.
fn free_id(id: &str, used: &mut Vec<String>) -> String {
    let mut out = String::from(id);
    let mut n = 2u64;
    while used.contains(&out) {
        out = format!("{id}-{n}");
        n += 1;
    }
    used.push(out.clone());
    out
}

/// The note struck: its tie's origin is cut off.
fn un_tie(note: &WorkNote) -> WorkNote {
    let mut out = note.clone();
    match &mut out {
        WorkNote::Tab(n) => n.tie = false,
        WorkNote::Key(n) => n.tie = false,
        WorkNote::Opaque(_) => {}
    }
    out
}

/// A bar outside any repeat.
fn plain(bar: &SongBar) -> SongBar {
    SongBar {
        repeat_start: false,
        repeat_end: None,
        ending: Vec::new(),
        ..bar.clone()
    }
}

/// Whether the first chord mark of a bar is at its start.
fn chord_at_start(bar: &SongBar) -> bool {
    bar.chords.first().map(|c| c.at) == Some(0)
}

/// Play steps `[a, b)` of a section (not all of them) as a section of their own.
fn cut(
    doc: &SongDoc,
    section: &SongSection,
    steps: &[PlayStep],
    a: usize,
    b: usize,
) -> SongSection {
    let bars = &section.bars;
    let chart = doc.notation == super::types::SongNotation::Chart;
    let groups = repeat_groups(bars);
    let group_of: Vec<Option<usize>> = (0..bars.len())
        .map(|k| groups.iter().position(|g| k >= g.start && k < g.after))
        .collect();
    let group_at = |x: usize| {
        steps
            .get(x)
            .and_then(|s| group_of.get(s.bar).copied().flatten())
    };
    // The played steps of each group: `first` (none for a group that never plays) and `after`.
    let range: Vec<(Option<usize>, usize)> = (0..groups.len())
        .map(|gi| {
            let first = (0..steps.len()).find(|&x| group_at(x) == Some(gi));
            let after = match first {
                Some(f) => {
                    let mut last = f;
                    while last + 1 < steps.len() && group_at(last + 1) == Some(gi) {
                        last += 1;
                    }
                    last + 1
                }
                None => 0,
            };
            (first, after)
        })
        .collect();
    // The first bar leans on the bar before it (a tie, a chart chord held over the bar line): a group
    // it starts is unrolled, so that the struck tie or the stamped chord does not reach later passes.
    let head = steps.get(a).and_then(|s| bars.get(s.bar));
    let leans = a > 0
        && head.is_some_and(|head| {
            if chart {
                !chord_at_start(head)
            } else {
                head.voices.iter().any(|v| {
                    v.first()
                        .is_some_and(|beat| beat.notes.iter().any(WorkNote::tie))
                })
            }
        });

    let mut out: Vec<(SongBar, usize)> = Vec::new();
    let mut x = a;
    while x < b {
        let k = steps[x].bar;
        let kept = group_of
            .get(k)
            .copied()
            .flatten()
            .and_then(|gi| Some((gi, range.get(gi)?)));
        if let Some((gi, &(Some(first), after))) = kept {
            if first == x && after <= b && !(leans && x == a) {
                let g = groups[gi];
                // `|:` is written: an implied start (after the previous group) may not survive the
                // cut.
                out.push((
                    SongBar {
                        repeat_start: true,
                        ..bars[g.start].clone()
                    },
                    g.start,
                ));
                for (q, bar) in bars.iter().enumerate().take(g.after).skip(g.start + 1) {
                    out.push((bar.clone(), q));
                }
                x = after;
                continue;
            }
        }
        if let Some(bar) = bars.get(k) {
            out.push((plain(bar), k));
        }
        x += 1;
    }

    if a > 0 {
        if let Some((first, _)) = out.first_mut() {
            if chart && !chord_at_start(first) {
                let chord = held_chord(bars, steps, a);
                first
                    .chords
                    .insert(0, super::types::ChordMark { at: 0, chord });
            }
            if !chart {
                for voice in &mut first.voices {
                    if let Some(beat) = voice.first_mut() {
                        if beat.notes.iter().any(WorkNote::tie) {
                            beat.notes = beat.notes.iter().map(un_tie).collect();
                        }
                    }
                }
            }
        }
    }

    let contexts = bar_contexts(doc, section);
    let stamped = stamp(doc, section, out, &contexts);
    let rotate = |strum: &str| rotate_strum(strum, a);
    SongSection {
        strum: section.strum.as_deref().map(rotate),
        bars: stamped
            .into_iter()
            .map(|mut bar| {
                if let Some(s) = &bar.strum {
                    bar.strum = Some(rotate(s));
                }
                bar
            })
            .collect(),
        ..section.clone()
    }
}

/// The chord sounding at the end of play step `a − 1` of a chart section. A valid chart has a mark
/// at the start of its section; without one (a model the reader refuses) it is `N.C.` — what the
/// music of the chart holds there; the reference fails.
fn held_chord(bars: &[SongBar], steps: &[PlayStep], a: usize) -> Option<Chord> {
    steps[..a]
        .iter()
        .rev()
        .find_map(|s| bars.get(s.bar).and_then(|b| b.chords.last()))
        .and_then(|m| m.chord)
}

/// Attributes where the new place would change them: the context each bar has at its own place in
/// the source (the positional rule) against the one it would get in the new section.
fn stamp(
    doc: &SongDoc,
    section: &SongSection,
    out: Vec<(SongBar, usize)>,
    contexts: &[BarContext],
) -> Vec<SongBar> {
    let mut meter = doc.meter;
    let mut tempo = doc.tempo;
    let mut strum = section.strum.clone();
    let mut swing = section.swing.unwrap_or(0.5);
    let mut key: Option<Key> = doc.key;
    let mut dynamic = Dynamic::Mf;
    let mut hairpin = Hairpin::None;
    out.into_iter()
        .map(|(mut bar, source)| {
            let Some(want) = contexts.get(source) else {
                return bar;
            };
            let want_swing = want.swing.unwrap_or(0.5);
            let mut stamps_meter = None;
            let mut stamps_tempo = None;
            let mut stamps_strum = None;
            let mut stamps_swing = None;
            let mut stamps_key = None;
            let mut stamps_dyn = None;
            let mut stamps_hairpin = None;
            if !same_meter(bar.meter.unwrap_or(meter), want.meter) {
                stamps_meter = Some(want.meter);
            }
            if bar.tempo.unwrap_or(tempo) != want.tempo {
                stamps_tempo = Some(want.tempo);
            }
            if want.strum.is_some() && bar.strum.as_ref().or(strum.as_ref()) != want.strum.as_ref()
            {
                stamps_strum.clone_from(&want.strum);
            }
            if bar.swing.unwrap_or(swing) != want_swing {
                stamps_swing = Some(want_swing);
            }
            // The key, the dynamic and a hairpin in effect travel the same way.
            let k = match bar.key {
                Some(KeyChange::None) => None,
                Some(KeyChange::Key(k)) => Some(k),
                None => key,
            };
            match (want.key, k) {
                (Some(w), k) if !k.is_some_and(|k| same_key(k, w)) => {
                    stamps_key = Some(KeyChange::Key(w));
                }
                // Where the source had no key and the new place has one, the cut says so:
                // `key=none`.
                (None, Some(_)) => stamps_key = Some(KeyChange::None),
                _ => {}
            }
            if bar.dynamic.unwrap_or(dynamic) != want.dynamic {
                stamps_dyn = Some(want.dynamic);
            }
            let h = bar
                .hairpin
                .unwrap_or(if bar.dynamic.is_some() || stamps_dyn.is_some() {
                    Hairpin::None
                } else {
                    hairpin
                });
            if h != want.hairpin {
                stamps_hairpin = Some(want.hairpin);
            }
            meter = want.meter;
            tempo = want.tempo;
            strum.clone_from(&want.strum);
            swing = want_swing;
            key = want.key;
            dynamic = want.dynamic;
            hairpin = want.hairpin;
            if stamps_meter.is_some() {
                bar.meter = stamps_meter;
            }
            if stamps_tempo.is_some() {
                bar.tempo = stamps_tempo;
            }
            if stamps_strum.is_some() {
                bar.strum = stamps_strum;
            }
            if stamps_swing.is_some() {
                bar.swing = stamps_swing;
            }
            if stamps_key.is_some() {
                bar.key = stamps_key;
            }
            if stamps_dyn.is_some() {
                bar.dynamic = stamps_dyn;
            }
            if stamps_hairpin.is_some() {
                bar.hairpin = stamps_hairpin;
            }
            bar
        })
        .collect()
}

/// A strum whose bar `k` sounds at played bar `k` of the section, after a cut of `a` played bars:
/// the pattern's bars (`|`) rotated by `a mod n`.
fn rotate_strum(strum: &str, a: usize) -> String {
    let bars: Vec<&str> = strum.split('|').collect();
    let r = a % bars.len().max(1);
    if r == 0 {
        return String::from(strum);
    }
    let mut out: Vec<&str> = bars[r..].to_vec();
    out.extend_from_slice(&bars[..r]);
    out.join("|")
}

/// One instrument: the same family, voices, instrument, capo and tuning (frets may differ: a cut
/// needs fewer).
pub fn same_track(a: &SongTrack, b: &SongTrack) -> bool {
    a.family == b.family
        && a.voices.join(" ") == b.voices.join(" ")
        && a.instrument == b.instrument
        && a.capo == b.capo
        && a.tuning.len() == b.tuning.len()
        && a.tuning
            .iter()
            .zip(&b.tuning)
            .all(|(p, q)| p.step == q.step && p.alter == q.alter && p.octave == q.octave)
}

/// `b` after `a`: the form `a.form ++ b.form`; the sections of `b` whose ids `a` has are renamed
/// (`verse-2`, …); `meta` of `a` with the origins of both. The track (instrument, tuning, capo) and
/// the notation must match. `b`'s sections keep their meaning: where `b`'s song meter, tempo or key
/// differs from `a`'s, it is stamped on their first bar.
pub fn concat(a: &SongDoc, b: &SongDoc) -> ConcatResult {
    if a.notation != b.notation {
        return Err(ConcatError::IncompatibleNotation);
    }
    if !same_track(&a.track, &b.track) {
        return Err(ConcatError::IncompatibleTrack);
    }
    if b.form.is_empty() {
        return Ok(a.clone());
    }
    if a.form.is_empty() {
        return Ok(b.clone());
    }
    let mut used: Vec<String> = a.sections.iter().map(|s| s.id.clone()).collect();
    // A later section of a duplicate id wins, as the timeline takes the last one.
    let mut ids: Vec<(String, String)> = Vec::new();
    let added: Vec<SongSection> = b
        .sections
        .iter()
        .map(|s| {
            let id = free_id(&s.id, &mut used);
            ids.push((s.id.clone(), id.clone()));
            let mut out = SongSection { id, ..s.clone() };
            // A section without bars (a model the reader refuses) has nowhere to stamp; the
            // reference fails.
            if let Some(first) = out.bars.first_mut() {
                if first.meter.is_none() && !same_meter(a.meter, b.meter) {
                    first.meter = Some(b.meter);
                }
                if first.tempo.is_none() && a.tempo != b.tempo {
                    first.tempo = Some(b.tempo);
                }
                // A key is spelling only: `b`'s own is stamped where it differs; without one, `none`
                // over `a`'s.
                if first.key.is_none() {
                    match (a.key, b.key) {
                        (ak, Some(bk)) if !ak.is_some_and(|ak| same_key(ak, bk)) => {
                            first.key = Some(KeyChange::Key(bk));
                        }
                        (Some(_), None) => first.key = Some(KeyChange::None),
                        _ => {}
                    }
                }
            }
            out
        })
        .collect();
    let mut lyrics: Vec<super::types::LyricsLayer> = Vec::new();
    for l in a.lyrics.iter().chain(&b.lyrics) {
        if !lyrics.iter().any(|x| x.id == l.id) {
            lyrics.push(l.clone());
        }
    }
    let mut origins: Vec<SongRef> = Vec::new();
    for r in a
        .meta
        .origin
        .iter()
        .flatten()
        .chain(b.meta.origin.iter().flatten())
    {
        let printed = print_song_ref(r);
        if !origins.iter().any(|q| print_song_ref(q) == printed) {
            origins.push(r.clone());
        }
    }
    let mut meta = a.meta.clone();
    if !origins.is_empty() {
        meta.origin = Some(origins);
    }
    let mut track = a.track.clone();
    track.frets = a.track.frets.max(b.track.frets);
    let mut sections = a.sections.clone();
    sections.extend(added);
    let mut form = a.form.clone();
    form.extend(b.form.iter().map(|id| {
        ids.iter()
            .rev()
            .find(|(from, _)| from == id)
            .map_or_else(|| id.clone(), |(_, to)| to.clone())
    }));
    Ok(SongDoc {
        meta,
        // The layers of words of both, `a`'s first.
        lyrics,
        track,
        sections,
        form,
        ..a.clone()
    })
}

/// `first` and then `rest`, one after another (`concat` from the left, stopping at the first error).
pub fn concat_all(first: &SongDoc, rest: &[SongDoc]) -> ConcatResult {
    let mut out = first.clone();
    for doc in rest {
        out = concat(&out, doc)?;
    }
    Ok(out)
}

/// `doc` `times` times over: the form repeated (the sections and their origins stay); 0 times is
/// [`empty`]. The count is a `u32`: the reference's `RangeError` on a negative or fractional count
/// cannot happen.
pub fn repeat(doc: &SongDoc, times: u32) -> SongDoc {
    if times == 0 {
        return empty(doc);
    }
    let mut form = Vec::new();
    for _ in 0..times {
        form.extend(doc.form.iter().cloned());
    }
    SongDoc {
        form,
        ..doc.clone()
    }
}
