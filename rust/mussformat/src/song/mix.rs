//! A song of a work with some sections taken from other arrangements:
//! `mix(work, "melody", &[("chorus", "full")])` plays the form of `melody`, its choruses from `full`.
//!
//! Law W4 is the definition: the form of `base` cut into runs of entries that come from one
//! arrangement, each run [`slice()`]d from that arrangement's projection, the pieces
//! [`concat()`](super::algebra::concat)enated. So sections keep where they came from in `origin`, and
//! the arrangements must be aligned (equal skeleton `rev`, otherwise `unaligned`), of one instrument
//! and notation (`incompatible-*`, as `concat`). An error names the section or arrangement in `at`.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::algebra::{ConcatError, concat_all, same_track, slice};
use super::project::{arrangement, skeleton_rev};
use super::span::{Span, Spot};
use super::types::{SongDoc, SongRef, WorkDoc};

/// Why a work does not mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum MixErrorCode {
    /// Another family, instrument, capo, tuning or voices.
    IncompatibleTrack,
    /// A chart and notes.
    IncompatibleNotation,
    /// A different skeleton `rev`.
    Unaligned,
    /// No such arrangement in the work.
    UnknownArrangement,
    /// Not a section of the base.
    UnknownSection,
    /// An arrangement that is not a valid song (it has no timeline): a model the reader refuses. The
    /// reference throws there; not in the reference's list of codes.
    InvalidSong,
}

impl MixErrorCode {
    /// The code, as the reference names it (`unknown-section`).
    pub const fn as_str(self) -> &'static str {
        match self {
            MixErrorCode::IncompatibleTrack => "incompatible-track",
            MixErrorCode::IncompatibleNotation => "incompatible-notation",
            MixErrorCode::Unaligned => "unaligned",
            MixErrorCode::UnknownArrangement => "unknown-arrangement",
            MixErrorCode::UnknownSection => "unknown-section",
            MixErrorCode::InvalidSong => "invalid-song",
        }
    }
}

impl From<ConcatError> for MixErrorCode {
    fn from(e: ConcatError) -> Self {
        match e {
            ConcatError::IncompatibleTrack => MixErrorCode::IncompatibleTrack,
            ConcatError::IncompatibleNotation => MixErrorCode::IncompatibleNotation,
        }
    }
}

/// Why a work does not mix, and what: the section or arrangement (`at`); a concatenation error
/// names nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MixError {
    /// The code.
    pub code: MixErrorCode,
    /// The section or arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub at: Option<String>,
}

impl fmt::Display for MixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.at {
            Some(at) => write!(f, "{} at {at}", self.code.as_str()),
            None => f.write_str(self.code.as_str()),
        }
    }
}

/// The result of [`mix`].
pub type MixResult = Result<SongDoc, MixError>;

fn fail(code: MixErrorCode, at: &str) -> MixError {
    MixError {
        code,
        at: Some(String::from(at)),
    }
}

/// The form of arrangement `base` of `work`, each section listed in `by_section` (section id,
/// arrangement id) taken from that arrangement. The pairs are checked in their order (the reference
/// takes a record: its own keys in insertion order); a section listed twice takes the last.
pub fn mix(work: &WorkDoc, base: &str, by_section: &[(&str, &str)]) -> MixResult {
    let Some(lead) = arrangement(work, base) else {
        return Err(fail(MixErrorCode::UnknownArrangement, base));
    };
    let rev = skeleton_rev(&lead);
    let mut songs: Vec<(String, SongDoc)> = alloc::vec![(String::from(base), lead.clone())];
    for &(section, id) in by_section {
        if !lead.sections.iter().any(|s| s.id == section) {
            return Err(fail(MixErrorCode::UnknownSection, section));
        }
        if songs.iter().any(|(k, _)| k == id) {
            continue;
        }
        let Some(song) = arrangement(work, id) else {
            return Err(fail(MixErrorCode::UnknownArrangement, id));
        };
        if skeleton_rev(&song) != rev {
            return Err(fail(MixErrorCode::Unaligned, id));
        }
        if song.notation != lead.notation {
            return Err(fail(MixErrorCode::IncompatibleNotation, id));
        }
        if !same_track(&song.track, &lead.track) {
            return Err(fail(MixErrorCode::IncompatibleTrack, id));
        }
        songs.push((String::from(id), song));
    }

    let pick = |at: usize| -> &str {
        let entry = &lead.form[at];
        by_section
            .iter()
            .rev()
            .find(|(s, _)| *s == entry.as_str())
            .map_or(base, |&(_, id)| id)
    };
    let mut pieces: Vec<SongDoc> = Vec::new();
    let mut from = 0;
    while from < lead.form.len() {
        let id = pick(from);
        let mut to = from + 1;
        while to < lead.form.len() && pick(to) == id {
            to += 1;
        }
        let song_ref = SongRef {
            song: work.id.clone(),
            arrangement: Some(String::from(id)),
            rev: rev.clone(),
        };
        let span = Span {
            from: Spot::new(from, 0, 1),
            to: Spot::new(to, 0, 1),
        };
        let Some((_, song)) = songs.iter().find(|(k, _)| k == id) else {
            return Err(fail(MixErrorCode::UnknownArrangement, id));
        };
        let piece =
            slice(song, span, Some(&song_ref)).map_err(|_| fail(MixErrorCode::InvalidSong, id))?;
        pieces.push(piece);
        from = to;
    }
    match pieces.split_first() {
        // Aligned, one instrument and notation: the concatenation holds (its error stays in the
        // type).
        Some((first, rest)) => concat_all(first, rest).map_err(|e| MixError {
            code: e.into(),
            at: None,
        }),
        None => Ok(lead),
    }
}
