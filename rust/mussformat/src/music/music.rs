//! Music as an algebra: Euterpea by Pareto, polymorphic in the note content — `Music<Pitch>` for
//! melody, `Music<Chord>` for a progression, `Music<Stroke>` for a strumming pattern.
//! Interpretations are separate pure functions (`perform`, `duration`, `map_music`).
//!
//! `repeat` and `mark` are nodes, not copies: a song shows its verse once.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::theory::interval::Interval;
use crate::time::ticks::Ticks;

/// A tree of music over note contents `T`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum Music<T> {
    /// A note of `dur` ticks.
    Note {
        /// Its length.
        dur: Ticks,
        /// What sounds.
        value: T,
    },
    /// Silence of `dur` ticks.
    Rest {
        /// Its length.
        dur: Ticks,
    },
    /// Parts one after another.
    Seq {
        /// The parts.
        parts: Vec<Music<T>>,
    },
    /// Parts together.
    Par {
        /// The parts.
        parts: Vec<Music<T>>,
    },
    /// The body `times` times.
    Repeat {
        /// How many times (0 is silence of no length).
        times: u32,
        /// What repeats.
        body: Box<Music<T>>,
    },
    /// The body under a control.
    Modify {
        /// The control.
        control: Control,
        /// What it applies to.
        body: Box<Music<T>>,
    },
}

/// What a `Modify` node does to its body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum Control {
    /// Transposition, applied when performed.
    Transpose {
        /// By how much.
        interval: Interval,
    },
    /// A named section (verse, chorus).
    Mark {
        /// The name.
        #[cfg_attr(feature = "serde", serde(rename = "sectionId"))]
        section_id: String,
    },
}

/// A bad argument of a constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MusicError {
    /// A negative duration.
    BadDuration(Ticks),
}

impl fmt::Display for MusicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MusicError::BadDuration(dur) => write!(f, "bad duration: {dur} ticks"),
        }
    }
}

/// A note; fails on a negative duration.
pub fn note<T>(dur: Ticks, value: T) -> Result<Music<T>, MusicError> {
    check_duration(dur)?;
    Ok(Music::Note { dur, value })
}

/// A rest; fails on a negative duration.
pub fn rest<T>(dur: Ticks) -> Result<Music<T>, MusicError> {
    check_duration(dur)?;
    Ok(Music::Rest { dur })
}

/// Parts one after another.
pub fn seq<T>(parts: Vec<Music<T>>) -> Music<T> {
    Music::Seq { parts }
}

/// Parts together.
pub fn par<T>(parts: Vec<Music<T>>) -> Music<T> {
    Music::Par { parts }
}

/// The body `times` times, as a node.
pub fn repeat<T>(times: u32, body: Music<T>) -> Music<T> {
    Music::Repeat {
        times,
        body: Box::new(body),
    }
}

/// Transposition as a node: applied when performed, so the written tree stays as written.
pub fn transpose<T>(interval: Interval, body: Music<T>) -> Music<T> {
    Music::Modify {
        control: Control::Transpose { interval },
        body: Box::new(body),
    }
}

/// A named section (verse, chorus): loop regions take their bounds from marks.
pub fn mark<T>(section_id: impl Into<String>, body: Music<T>) -> Music<T> {
    Music::Modify {
        control: Control::Mark {
            section_id: section_id.into(),
        },
        body: Box::new(body),
    }
}

fn check_duration(dur: Ticks) -> Result<(), MusicError> {
    if dur < 0 {
        Err(MusicError::BadDuration(dur))
    } else {
        Ok(())
    }
}

/// Total length: `seq` sums, `par` takes the longest, `repeat` multiplies (saturating).
pub fn duration<T>(music: &Music<T>) -> Ticks {
    match music {
        Music::Note { dur, .. } | Music::Rest { dur } => *dur,
        Music::Seq { parts } => parts
            .iter()
            .fold(0, |sum: Ticks, part| sum.saturating_add(duration(part))),
        Music::Par { parts } => parts
            .iter()
            .fold(0, |longest, part| longest.max(duration(part))),
        Music::Repeat { times, body } => Ticks::from(*times).saturating_mul(duration(body)),
        Music::Modify { body, .. } => duration(body),
    }
}

/// Maps note contents; structure, durations and controls stay.
pub fn map_music<A, B>(music: &Music<A>, f: &mut impl FnMut(&A) -> B) -> Music<B> {
    match music {
        Music::Note { dur, value } => Music::Note {
            dur: *dur,
            value: f(value),
        },
        Music::Rest { dur } => Music::Rest { dur: *dur },
        Music::Seq { parts } => Music::Seq {
            parts: parts.iter().map(|part| map_music(part, f)).collect(),
        },
        Music::Par { parts } => Music::Par {
            parts: parts.iter().map(|part| map_music(part, f)).collect(),
        },
        Music::Repeat { times, body } => Music::Repeat {
            times: *times,
            body: Box::new(map_music(body, f)),
        },
        Music::Modify { control, body } => Music::Modify {
            control: control.clone(),
            body: Box::new(map_music(body, f)),
        },
    }
}
