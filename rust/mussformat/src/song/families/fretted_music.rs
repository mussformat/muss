//! A `fretted` song as `Music`: a tab is positions on the strings, a chart is chords and right-hand
//! strokes. The sound is not here: a page draws the music without the sound engine.
//!
//! Durations are taken as written: a model the reader never makes (a negative beat) gives a node
//! the reference's constructors would refuse; [`perform`](crate::perform) still walks it.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fretted::stroke::Stroke;
use crate::music::music::Music;
use crate::patterns::notation::{Pattern, parse_pattern};
use crate::song::form_music::{form_music, voice_of};
use crate::song::timeline::{SongTimeline, entry_after};
use crate::song::to_music::{ChordRef, NoteRef, SongChord, SongNote};
use crate::song::types::{SongDoc, WorkNote};
use crate::time::ticks::Ticks;

/// A chart song: chords and right-hand strokes on the same skeleton.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChartMusic {
    /// The chords in effect.
    pub chords: Music<SongChord>,
    /// The strokes of the right hand.
    pub strokes: Music<Stroke>,
}

/// The right hand of one played chart bar: a bar of its strum and the unit swing pairs.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChartBar {
    /// The strokes of the bar.
    pub strokes: Music<Stroke>,
    /// The pendulum (or the cell) of that pattern bar; swing pairs this unit.
    pub unit: Ticks,
}

/// Bar `k mod n` of the bar's strum pattern (`n` bars), where `k` counts the played bars from the
/// start of the form entry: a two-bar pattern alternates through a section, repeats included. A bar
/// without a readable strum (not in a valid chart) rests.
pub fn chart_bars(t: &SongTimeline) -> Vec<ChartBar> {
    let mut patterns: BTreeMap<(String, u32, u32), Option<Pattern>> = BTreeMap::new();
    let mut out: Vec<ChartBar> = Vec::new();
    for s in &t.sections {
        let end = entry_after(s.last).min(t.bars.len());
        for (i, b) in t.bars.iter().enumerate().take(end).skip(s.first) {
            let pattern = b.strum.as_ref().and_then(|strum| {
                patterns
                    .entry((strum.clone(), b.meter.num, b.meter.den))
                    .or_insert_with(|| parse_pattern(strum, b.meter).ok())
                    .as_ref()
            });
            let bar = pattern.and_then(|p| {
                let n = p.bars.len();
                if n == 0 {
                    return None;
                }
                let k = (i - s.first) % n;
                let grid = p.bars[k];
                // One bar is the bar's music; more are a `seq` of bars.
                let strokes = if n == 1 {
                    p.music.clone()
                } else {
                    match &p.music {
                        Music::Seq { parts } => parts.get(k)?.clone(),
                        _ => return None,
                    }
                };
                Some(ChartBar {
                    strokes,
                    unit: grid.pendulum.unwrap_or(grid.cell),
                })
            });
            out.push(bar.unwrap_or(ChartBar {
                strokes: Music::Rest { dur: b.dur },
                unit: b.dur,
            }));
        }
    }
    out
}

/// The chords and strokes of a chart song. A chord holds to the next mark, across bar lines but not
/// across form entries: a section is self-contained.
pub fn chart_music(doc: &SongDoc, t: &SongTimeline) -> ChartMusic {
    let right = chart_bars(t);
    let mut held = SongChord {
        chord: None,
        at: None,
    };
    let mut entry: Option<usize> = None;
    let chords = form_music(t, |b, _| {
        // A section is self-contained: nothing holds over from the previous form entry.
        if entry != Some(b.form) {
            entry = Some(b.form);
            held = SongChord {
                chord: None,
                at: None,
            };
        }
        let marks = doc
            .sections
            .get(b.section)
            .and_then(|s| s.bars.get(b.bar))
            .map(|bar| bar.chords.as_slice())
            .unwrap_or(&[]);
        let mut parts: Vec<Music<SongChord>> = Vec::new();
        let mut at: Ticks = 0;
        for (mi, m) in marks.iter().enumerate() {
            if m.at > at {
                parts.push(Music::Note {
                    dur: m.at - at,
                    value: held,
                });
            }
            held = SongChord {
                chord: m.chord,
                at: Some(ChordRef {
                    section: b.section,
                    bar: b.bar,
                    mark: mi,
                }),
            };
            at = m.at;
        }
        parts.push(Music::Note {
            dur: b.dur - at,
            value: held,
        });
        Music::Seq { parts }
    });
    let strokes = form_music(t, |b, i| {
        right
            .get(i)
            .map_or(Music::Rest { dur: b.dur }, |r| r.strokes.clone())
    });
    ChartMusic { chords, strokes }
}

/// The notes of a tab song: played bars, voices, beats; every note knows where it is written. A bar
/// without voices rests; notes of another family (not in a valid tab) are left out.
pub fn tab_music(doc: &SongDoc, t: &SongTimeline) -> Music<SongNote> {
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
                            let mut notes: Vec<Music<SongNote>> = beat
                                .notes
                                .iter()
                                .enumerate()
                                .filter_map(|(ni, n)| match n {
                                    WorkNote::Tab(n) => Some(Music::Note {
                                        dur: beat.dur,
                                        value: SongNote {
                                            string: n.string,
                                            fret: n.fret,
                                            voice: voice_of(&doc.track, bar, vi),
                                            tie: n.tie,
                                            dead: n.dead,
                                            ghost: n.ghost,
                                            accent: n.accent,
                                            velocity: n.velocity,
                                            effects: n.effects.clone(),
                                            brush: beat.brush,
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
