//! The notes in ticks of a song of ANY family, opaque ones (drums, winds) included: every atom
//! struck, flat, with its onset and duration in performance ticks, its voice, its techniques as
//! written, and its sounding pitch where the family gives one.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::families::fretted::FRETTED;
use super::families::fretted_pitch::pitch_of;
use super::families::keyboard::{KEYBOARD, key_pitch_of};
use super::family::{OpaqueFamily, SongFamily};
use super::form_music::voice_of;
use super::timeline::{SongTimeline, TimelineError, song_timeline};
use super::to_music::NoteRef;
use super::types::{SongDoc, WorkNote};
use crate::time::ticks::Ticks;

#[cfg(feature = "serde")]
fn is_false(b: &bool) -> bool {
    !*b
}

/// One atom struck: what [`atom_music`] gives.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct AtomNote {
    /// The onset in performance ticks (from the first entry of the form).
    pub onset: Ticks,
    /// The duration of its beat.
    pub dur: Ticks,
    /// The voice: its label's place in the track's `voices:`, else its place in the bar.
    pub voice: usize,
    /// The atom as the family prints it, without techniques: `5.3`, `F#4`, `sn`.
    pub atom: String,
    /// The note's techniques as written, each a name and its numbers (`b 1`, `pm`, `t`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<String>,
    /// The techniques of its beat as written (`bd`, `roll`; an opaque family's beat techniques).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub beat_effects: Vec<String>,
    /// The sounding pitch (MIDI; a bend included) where the family gives one: `fretted` and
    /// `keyboard`; `None` for an opaque family.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pitch: Option<f64>,
    /// Tied to the previous note of its voice (no new onset; families with a module only).
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub tie: bool,
    /// Where it is written.
    pub at: NoteRef,
}

/// `5.3{b 1 pm}` → `5.3` and `b 1`, `pm`: a technique is a name and the numbers after it.
fn split_print(text: &str) -> (String, Vec<String>) {
    let Some((atom, rest)) = text.split_once('{') else {
        return (text.into(), Vec::new());
    };
    let mut effects: Vec<String> = Vec::new();
    for word in rest.trim_end_matches('}').split(' ') {
        match effects.last_mut() {
            Some(last) if word.starts_with(|c: char| c.is_ascii_digit()) => {
                last.push(' ');
                last.push_str(word);
            }
            _ => effects.push(word.to_string()),
        }
    }
    (atom.into(), effects)
}

/// Every atom of `doc` in ticks (`timeline`: its timeline, when the caller has it), for any family:
/// the played bars in play order (repeats and voltas unrolled), in each the voices as written, their
/// beats, the notes of each beat. Rests are left out; a tied note is kept with `tie`. A chart has
/// no atoms. Fails only when `doc` has no timeline; a played bar of `timeline` that `doc` does not
/// have (a timeline of another song) is left out. `to_music` and `keyboard_music` stay the music
/// of their families; this is the common view.
pub fn atom_music(
    doc: &SongDoc,
    timeline: Option<&SongTimeline>,
) -> Result<Vec<AtomNote>, TimelineError> {
    let own;
    let t = match timeline {
        Some(t) => t,
        None => {
            own = song_timeline(doc)?;
            &own
        }
    };
    let opaque = OpaqueFamily::new(&doc.track.family);
    let family: &dyn SongFamily = match doc.track.family.as_str() {
        "fretted" => &FRETTED,
        "keyboard" => &KEYBOARD,
        _ => &opaque,
    };
    let mut out = Vec::new();
    for b in &t.bars {
        let Some(bar) = doc.sections.get(b.section).and_then(|s| s.bars.get(b.bar)) else {
            continue;
        };
        for (vi, voice) in bar.voices.iter().enumerate() {
            let mut onset = b.start;
            for (ki, beat) in voice.iter().enumerate() {
                let beat_effects = family.print_beat_effects(beat);
                for (ni, n) in beat.notes.iter().enumerate() {
                    let (atom, effects) = split_print(&family.print_note(n, &doc.track, &[]));
                    let pitch = match n {
                        WorkNote::Tab(n) => pitch_of(n, &doc.track),
                        WorkNote::Key(n) => Some(key_pitch_of(n) as f64),
                        WorkNote::Opaque(_) => None,
                    };
                    out.push(AtomNote {
                        onset,
                        dur: beat.dur,
                        voice: voice_of(&doc.track, bar, vi),
                        atom,
                        effects,
                        beat_effects: beat_effects.clone(),
                        pitch,
                        tie: n.tie(),
                        at: NoteRef {
                            section: b.section,
                            bar: b.bar,
                            voice: vi,
                            beat: ki,
                            note: ni,
                        },
                    });
                }
                onset += beat.dur;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_printed_atom_into_the_atom_and_its_techniques() {
        assert_eq!(split_print("sn"), ("sn".into(), Vec::<String>::new()));
        assert_eq!(
            split_print("5.3{b 1.5 pm t}"),
            (
                "5.3".into(),
                alloc::vec!["b 1.5".into(), "pm".into(), "t".into()]
            )
        );
    }
}
