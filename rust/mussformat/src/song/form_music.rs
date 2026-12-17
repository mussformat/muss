//! The skeleton every family's music shares: the form as `Music` — every entry a `mark`ed `seq` of its
//! played bars.

use alloc::vec::Vec;

use super::timeline::entry_after;
use super::timeline::{PlayedBar, SongTimeline};
use super::types::{SongBar, SongTrack};
use crate::music::music::{Music, mark, seq};

/// The voice a written voice of `bar` is: its label's place in the track's `voices:` (a hand is the
/// same voice in every bar, whatever its place there), else its place in the bar.
pub fn voice_of(track: &SongTrack, bar: &SongBar, written: usize) -> usize {
    bar.labels
        .get(written)
        .and_then(|label| track.voices.iter().position(|v| v == label))
        .unwrap_or(written)
}

/// The form as `Music`: every entry a `mark`ed `seq` of its played bars (`bar(played, index)`).
pub fn form_music<T>(
    t: &SongTimeline,
    mut bar: impl FnMut(&PlayedBar, usize) -> Music<T>,
) -> Music<T> {
    seq(t
        .sections
        .iter()
        .map(|s| {
            let end = entry_after(s.last).min(t.bars.len());
            let bars: Vec<Music<T>> = (s.first..end).map(|i| bar(&t.bars[i], i)).collect();
            mark(s.section_id.clone(), seq(bars))
        })
        .collect())
}
