//! Where a piece of a song is — data too: serializable, for the journal and the address. Positions
//! are in PLAY order: a written bar inside `|: … :|` is played more than once.
//!
//! A spot that is not played is an error of the caller; the reference throws a `RangeError`, this
//! crate returns a [`SpanError`].

use core::fmt;

use super::timeline::{SongTimeline, entry_after};
use super::types::SongDoc;

/// The start of a played bar: the form entry `at` (from 0), its written `bar` (from 0), the `pass`
/// (from 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Spot {
    /// The form entry, from 0.
    pub at: usize,
    /// The written bar of its section, from 0.
    pub bar: usize,
    /// The pass of its repeat, from 1.
    pub pass: u32,
}

impl Spot {
    /// The spot `{ at, bar, pass }`.
    pub const fn new(at: usize, bar: usize, pass: u32) -> Spot {
        Spot { at, bar, pass }
    }
}

/// Played bars `[from, to)`; the end of the song is `{ at: form.len(), bar: 0, pass: 1 }`.
///
/// With `serde` it reads the corpus `NAME.span.json` (`{ "from", "to", "ref"? }`; `ref` is left to
/// the caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Span {
    /// The first played bar.
    pub from: Spot,
    /// The played bar after the last one.
    pub to: Spot,
}

/// A spot, an index or a selection that the song does not play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "code", rename_all = "kebab-case")
)]
pub enum SpanError {
    /// No played bar starts at this spot.
    NoSpot {
        /// The spot.
        spot: Spot,
    },
    /// No played bar has this index.
    NoIndex {
        /// The index.
        index: usize,
    },
    /// No form entries `first…last`.
    NoEntries {
        /// The first entry.
        first: usize,
        /// The last entry.
        last: usize,
    },
    /// No written bars `from_bar…to_bar` play at form entry `at`.
    NoBars {
        /// The form entry.
        at: usize,
        /// The first written bar.
        #[cfg_attr(feature = "serde", serde(rename = "fromBar"))]
        from_bar: usize,
        /// The last written bar.
        #[cfg_attr(feature = "serde", serde(rename = "toBar"))]
        to_bar: usize,
    },
    /// A span that ends before it starts.
    Backwards,
}

impl fmt::Display for SpanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpanError::NoSpot { spot } => {
                write!(f, "No played bar at {}/{}*{}", spot.at, spot.bar, spot.pass)
            }
            SpanError::NoIndex { index } => write!(f, "No played bar {index}"),
            SpanError::NoEntries { first, last } => write!(f, "No form entries {first}…{last}"),
            SpanError::NoBars {
                at,
                from_bar,
                to_bar,
            } => write!(f, "No bars {from_bar}…{to_bar} at {at}"),
            SpanError::Backwards => f.write_str("A span ends before it starts"),
        }
    }
}

/// The whole song.
pub fn whole(doc: &SongDoc) -> Span {
    Span {
        from: Spot::new(0, 0, 1),
        to: Spot::new(doc.form.len(), 0, 1),
    }
}

/// The index of the played bar a spot starts (`bars.len()` — the end).
pub fn spot_index(t: &SongTimeline, spot: Spot) -> Result<usize, SpanError> {
    if spot.at == t.sections.len() && spot.bar == 0 && spot.pass == 1 {
        return Ok(t.bars.len());
    }
    if let Some(s) = t.sections.get(spot.at) {
        for i in s.first..entry_after(s.last) {
            if let Some(b) = t.bars.get(i) {
                if b.bar == spot.bar && b.pass == spot.pass {
                    return Ok(i);
                }
            }
        }
    }
    Err(SpanError::NoSpot { spot })
}

/// The spot of played bar `index` (`bars.len()` — the end).
pub fn spot_at(t: &SongTimeline, index: usize) -> Result<Spot, SpanError> {
    if let Some(b) = t.bars.get(index) {
        return Ok(Spot::new(b.form, b.bar, b.pass));
    }
    if index == t.bars.len() {
        return Ok(Spot::new(t.sections.len(), 0, 1));
    }
    Err(SpanError::NoIndex { index })
}

/// A run of form entries `[first, last]` (chips «Verse 2 → Outro»): from the start of `first` to the
/// end of `last`, in play order.
pub fn span_of_entries(t: &SongTimeline, first: usize, last: usize) -> Result<Span, SpanError> {
    match (t.sections.get(first), t.sections.get(last)) {
        (Some(a), Some(b)) if first <= last => Ok(Span {
            from: spot_at(t, a.first)?,
            to: spot_at(t, entry_after(b.last))?,
        }),
        _ => Err(SpanError::NoEntries { first, last }),
    }
}

/// Written bars `[from_bar, to_bar]` of form entry `at` (a selection in the tab). What is seen
/// loops: with a repeat end `:|` among the bars, the repeat and its voltas play as written — from the
/// first time `from_bar` plays to the end of the last time `to_bar` plays; without one, each bar
/// plays once, from the first time `from_bar` plays (bars inside a repeat body would otherwise loop
/// the whole repeat).
pub fn span_of_bars(
    doc: &SongDoc,
    t: &SongTimeline,
    at: usize,
    from_bar: usize,
    to_bar: usize,
) -> Result<Span, SpanError> {
    let none = SpanError::NoBars {
        at,
        from_bar,
        to_bar,
    };
    let Some(s) = t.sections.get(at) else {
        return Err(none);
    };
    if from_bar > to_bar {
        return Err(none);
    }
    let end = entry_after(s.last).min(t.bars.len());
    let mut first: Option<usize> = None;
    let mut last: Option<usize> = None;
    for (i, b) in t.bars.iter().enumerate().take(end).skip(s.first) {
        let bar = b.bar;
        if first.is_none() && bar == from_bar {
            first = Some(i);
        }
        if bar == to_bar {
            last = Some(i);
        }
    }
    let (Some(first), Some(mut last)) = (first, last) else {
        return Err(none);
    };
    if last < first {
        return Err(none);
    }
    let written = doc
        .sections
        .get(s.section)
        .and_then(|sec| {
            sec.bars
                .get(from_bar..sec.bars.len().min(to_bar.saturating_add(1)))
        })
        .unwrap_or(&[]);
    if !written.iter().any(|b| b.repeat_end.is_some()) {
        // Without a repeat end the bars play in a row: a jump back, or over volta 1, is always at
        // a `:|`.
        last = first;
        while last + 1 < end
            && t.bars[last + 1].bar == t.bars[last].bar + 1
            && t.bars[last].bar < to_bar
        {
            last += 1;
        }
    }
    Ok(Span {
        from: spot_at(t, first)?,
        to: spot_at(t, last + 1)?,
    })
}
