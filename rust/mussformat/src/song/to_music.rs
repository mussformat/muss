//! A song as `Music` — the notes in ticks: form → `mark(sectionId)` → played bars (repeats unrolled
//! by the timeline: voltas have no `Music` node, and a page draws the [`SongDoc`], not the tree) →
//! voices → beats. Pure; the doc passes [`check_song`](crate::check_song).
//!
//! Part of the reader, not of the `algebra` feature: players and converters need the notes in ticks
//! of a song they read.

use alloc::vec::Vec;

use super::families::fretted_music::{ChartMusic, chart_music, tab_music};
use super::timeline::{SongTimeline, TimelineError, song_timeline};
use super::types::{SongDoc, SongNotation, TabEffect};
use crate::fretted::stroke::Direction;
use crate::music::music::Music;
use crate::theory::chord::Chord;

#[cfg(feature = "serde")]
fn is_false(b: &bool) -> bool {
    !*b
}

/// Where a note is written: section index, written bar, voice, beat, note of the beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NoteRef {
    /// Index in `doc.sections`.
    pub section: usize,
    /// The written bar.
    pub bar: usize,
    /// The written voice.
    pub voice: usize,
    /// The beat of the voice.
    pub beat: usize,
    /// The note of the beat.
    pub note: usize,
}

/// A tab note as music content: the written note, its beat's brush and where it is written.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongNote {
    /// The string, 0 = bass.
    pub string: u32,
    /// The fret.
    pub fret: u32,
    /// The voice: its label's place in the track's `voices:`, else its place in the bar.
    pub voice: usize,
    /// Tied to the previous note.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub tie: bool,
    /// A dead note.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub dead: bool,
    /// A ghost note.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub ghost: bool,
    /// Accented.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub accent: bool,
    /// `vel N`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub velocity: Option<u32>,
    /// Techniques in canonical order.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<TabEffect>,
    /// The brush of its beat.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub brush: Option<Direction>,
    /// Where it is written.
    pub at: NoteRef,
}

/// Where a chord symbol is written: section index, written bar, index in the bar's `chords`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChordRef {
    /// Index in `doc.sections`.
    pub section: usize,
    /// The written bar.
    pub bar: usize,
    /// The index in the bar's `chords`.
    pub mark: usize,
}

/// A chord sounding over a stretch of a bar: the written chord (`None` — N.C.) and the mark it comes
/// from (a chord holds to the next mark, across bar lines; absent only before any mark).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongChord {
    /// The chord; `None` — N.C.
    pub chord: Option<Chord>,
    /// The mark it comes from.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub at: Option<ChordRef>,
}

/// The music of a song: tab notes, or a chart's chords and strokes.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum SongMusic {
    /// `notes`: the notes of a `fretted` song.
    Tab {
        /// The notes.
        notes: Music<SongNote>,
    },
    /// `chart`: chords and right-hand strokes.
    Chart(ChartMusic),
}

/// The music of `doc` (`timeline`: its timeline, when the caller has it). A song of notes is read
/// as tab: notes of another family are left out (the reference has their music in their family
/// module: [`keyboard_music`](crate::keyboard_music)). Fails only when `doc` has no timeline.
pub fn to_music(
    doc: &SongDoc,
    timeline: Option<&SongTimeline>,
) -> Result<SongMusic, TimelineError> {
    let own;
    let t = match timeline {
        Some(t) => t,
        None => {
            own = song_timeline(doc)?;
            &own
        }
    };
    Ok(match doc.notation {
        SongNotation::Notes => SongMusic::Tab {
            notes: tab_music(doc, t),
        },
        SongNotation::Chart => SongMusic::Chart(chart_music(doc, t)),
    })
}
