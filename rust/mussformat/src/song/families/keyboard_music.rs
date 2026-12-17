//! A `keyboard` song as `Music`: played bars, hands as voices, the notes with their sounding pitch
//! ([`key_pitch_of`]) and techniques. The synth voice that plays them is a seam: a player with keys
//! realizes this tree with its own voice.

use alloc::string::String;
use alloc::vec::Vec;

use super::keyboard::key_pitch_of;
use crate::music::music::Music;
use crate::song::form_music::{form_music, voice_of};
use crate::song::timeline::SongTimeline;
use crate::song::to_music::NoteRef;
use crate::song::types::{KeyNote, SongDoc, WorkNote};

#[cfg(feature = "serde")]
fn is_false(b: &bool) -> bool {
    !*b
}

/// A key struck: its pitch (MIDI and as written), its hand and where it is written.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KeyMusicNote {
    /// The sounding pitch.
    pub midi: i64,
    /// The note as written.
    pub note: KeyNote,
    /// The voice: the hand's place in the track's `voices:` (`rh lh` — `lh` is 1 in every bar).
    pub voice: usize,
    /// The hand (`rh`, `lh2`), when the track declares hands.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hand: Option<String>,
    /// The beat is rolled (arpeggiated, low to high).
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub roll: bool,
    /// Where it is written.
    pub at: NoteRef,
}

/// The notes of a keyboard song; notes of another family (not in a valid keyboard song) are left
/// out, a bar without voices rests.
pub fn keyboard_music(doc: &SongDoc, t: &SongTimeline) -> Music<KeyMusicNote> {
    form_music(t, |b, _| {
        let Some(bar) = doc.sections.get(b.section).and_then(|s| s.bars.get(b.bar)) else {
            return Music::Rest { dur: b.dur };
        };
        if bar.voices.is_empty() {
            return Music::Rest { dur: b.dur };
        }
        Music::Par {
            parts: bar
                .voices
                .iter()
                .enumerate()
                .map(|(vi, voice)| Music::Seq {
                    parts: voice
                        .iter()
                        .enumerate()
                        .map(|(ki, beat)| {
                            let hand = bar.labels.get(vi);
                            let roll = beat.effects.iter().any(|e| e == "roll");
                            let mut notes: Vec<Music<KeyMusicNote>> = beat
                                .notes
                                .iter()
                                .enumerate()
                                .filter_map(|(ni, n)| match n {
                                    WorkNote::Key(n) => Some(Music::Note {
                                        dur: beat.dur,
                                        value: KeyMusicNote {
                                            midi: key_pitch_of(n),
                                            note: n.clone(),
                                            voice: voice_of(&doc.track, bar, vi),
                                            hand: hand.cloned(),
                                            roll,
                                            at: NoteRef {
                                                section: b.section,
                                                bar: b.bar,
                                                voice: vi,
                                                beat: ki,
                                                note: ni,
                                            },
                                        },
                                    }),
                                    _ => None,
                                })
                                .collect();
                            match notes.len() {
                                0 => Music::Rest { dur: beat.dur },
                                1 => notes.remove(0),
                                _ => Music::Par { parts: notes },
                            }
                        })
                        .collect(),
                })
                .collect(),
        }
    })
}
