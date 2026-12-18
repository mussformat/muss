//! The notes of a Standard MIDI File: note-ons paired with their note-offs.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;

use super::smf::{EventKind, Smf};

/// A note of an [`Smf`]: what [`smf_notes`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SmfNote {
    /// The index of its track.
    pub track: usize,
    /// The channel, 0…15.
    pub channel: u8,
    /// The key, 60 is middle C.
    pub key: u8,
    /// The velocity of its note-on, 1…127.
    pub velocity: u8,
    /// The tick of its note-on, from the start of its track.
    pub start: u64,
    /// The tick of the note-off that ends it, or of its track's End of Track; at or after `start`.
    pub end: u64,
}

/// The notes of `smf`, each track on its own:
///
/// - a note starts at a note-on with a velocity above 0, and ends at a note-off of the same channel
///   and key — a note-off event, or a note-on with velocity 0;
/// - first in, first out: a note-off ends the earliest note of its channel and key still sounding
///   (a key struck twice before its note-off sounds twice; the first note-off ends the first note);
/// - a note-off with no note of its channel and key sounding is ignored;
/// - a note still sounding at the end of its track ends at the track's End of Track
///   ([`Track::end`](super::Track::end));
/// - a note-off at the tick of its note-on ends it there: a note of length 0 is kept.
///
/// The notes are ordered by `start`, then by track, then as their note-ons stand in the file.
pub fn smf_notes(smf: &Smf) -> Vec<SmfNote> {
    let mut out: Vec<SmfNote> = Vec::new();
    for (ti, track) in smf.tracks.iter().enumerate() {
        // The notes sounding per channel and key: indices into `out`, earliest first.
        let mut sounding: BTreeMap<(u8, u8), VecDeque<usize>> = BTreeMap::new();
        for e in &track.events {
            match e.kind {
                EventKind::NoteOn {
                    channel,
                    key,
                    velocity,
                } if velocity > 0 => {
                    sounding
                        .entry((channel, key))
                        .or_default()
                        .push_back(out.len());
                    out.push(SmfNote {
                        track: ti,
                        channel,
                        key,
                        velocity,
                        start: e.tick,
                        end: track.end.max(e.tick),
                    });
                }
                EventKind::NoteOn { channel, key, .. }
                | EventKind::NoteOff { channel, key, .. } => {
                    if let Some(i) = sounding
                        .get_mut(&(channel, key))
                        .and_then(VecDeque::pop_front)
                    {
                        out[i].end = e.tick;
                    }
                }
                _ => {}
            }
        }
    }
    out.sort_by_key(|n| (n.start, n.track));
    out
}
