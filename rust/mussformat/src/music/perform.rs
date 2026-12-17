//! Performance: a music tree as flat events and marked sections.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::music::{Control, Music};
use crate::theory::interval::{Interval, UNISON, add_intervals};
use crate::time::ticks::Ticks;

/// A flat event: what sound, the loop region and annotation layers work on.
///
/// `id` is stable for the same tree: a path of child indices and repeat passes (`1.0*2.3`), so
/// annotations keyed by id survive a re-perform.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MusicEvent<T> {
    /// The path of the note in the tree.
    pub id: String,
    /// When it starts.
    pub tick: Ticks,
    /// How long it lasts.
    pub dur: Ticks,
    /// What sounds, transposed.
    pub value: T,
}

/// A marked section and the ticks it spans, `[start, end)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Section {
    /// The name of the mark.
    #[cfg_attr(feature = "serde", serde(rename = "sectionId"))]
    pub section_id: String,
    /// Where it starts.
    pub start: Ticks,
    /// Where it ends.
    pub end: Ticks,
}

/// The result of [`perform`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Performance<T> {
    /// Sorted by tick; at the same tick in tree order (voice 2 before voice 10).
    pub events: Vec<MusicEvent<T>>,
    /// Sorted by start; at the same start the enclosing section first.
    pub sections: Vec<Section>,
}

/// How to transpose a note's content; `None` when the content cannot move by the interval.
pub type Transposer<'a, T> = &'a dyn Fn(&T, &Interval) -> Option<T>;

/// Options of [`perform`].
pub struct PerformOptions<'a, T> {
    /// Needed only if the tree has transpose nodes.
    pub transpose: Option<Transposer<'a, T>>,
}

impl<T> Default for PerformOptions<'_, T> {
    fn default() -> Self {
        PerformOptions { transpose: None }
    }
}

impl<T> Clone for PerformOptions<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for PerformOptions<'_, T> {}

impl<T> fmt::Debug for PerformOptions<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PerformOptions")
            .field("transpose", &self.transpose.is_some())
            .finish()
    }
}

/// Why a tree does not perform.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PerformError {
    /// The tree has a transpose node and no transposer was given.
    MissingTransposer,
    /// The transposer refused the note with this id.
    Untransposable(String),
}

impl fmt::Display for PerformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PerformError::MissingTransposer => {
                f.write_str("the music has a transpose node: pass `transpose` to perform")
            }
            PerformError::Untransposable(id) => write!(f, "note {id} cannot be transposed"),
        }
    }
}

/// Flattens a tree into events sorted by tick and its marked sections.
pub fn perform<T: Clone>(
    music: &Music<T>,
    options: PerformOptions<'_, T>,
) -> Result<Performance<T>, PerformError> {
    let mut sink = Sink {
        events: Vec::new(),
        sections: Vec::new(),
        transpose: options.transpose,
    };
    walk(music, 0, UNISON, &mut String::new(), &mut sink)?;
    // Stable sorts: equal ticks keep the depth-first order of the tree, not the text order of ids;
    // at the same start the pre-order keeps the enclosing section first.
    sink.events.sort_by_key(|e| e.tick);
    sink.sections.sort_by_key(|s| s.start);
    Ok(Performance {
        events: sink.events,
        sections: sink.sections,
    })
}

struct Sink<'a, T> {
    events: Vec<MusicEvent<T>>,
    sections: Vec<Section>,
    transpose: Option<Transposer<'a, T>>,
}

/// Returns the end tick of the node. `path` is restored before returning.
fn walk<T: Clone>(
    music: &Music<T>,
    start: Ticks,
    iv: Interval,
    path: &mut String,
    sink: &mut Sink<'_, T>,
) -> Result<Ticks, PerformError> {
    match music {
        Music::Note { dur, value } => {
            let id = if path.is_empty() {
                String::from("0")
            } else {
                path.clone()
            };
            let value = if iv == UNISON {
                value.clone()
            } else {
                let transpose = sink.transpose.ok_or(PerformError::MissingTransposer)?;
                transpose(value, &iv).ok_or_else(|| PerformError::Untransposable(id.clone()))?
            };
            sink.events.push(MusicEvent {
                id,
                tick: start,
                dur: *dur,
                value,
            });
            Ok(start.saturating_add(*dur))
        }
        Music::Rest { dur } => Ok(start.saturating_add(*dur)),
        Music::Seq { parts } => {
            let mut tick = start;
            for (index, part) in parts.iter().enumerate() {
                tick = with_segment(path, Segment::Child(index), |path| {
                    walk(part, tick, iv, path, sink)
                })?;
            }
            Ok(tick)
        }
        Music::Par { parts } => {
            let mut end = start;
            for (index, part) in parts.iter().enumerate() {
                let part_end = with_segment(path, Segment::Child(index), |path| {
                    walk(part, start, iv, path, sink)
                })?;
                end = end.max(part_end);
            }
            Ok(end)
        }
        Music::Repeat { times, body } => {
            let mut tick = start;
            for pass in 0..*times {
                tick = with_segment(path, Segment::Pass(pass), |path| {
                    walk(body, tick, iv, path, sink)
                })?;
            }
            Ok(tick)
        }
        Music::Modify { control, body } => match control {
            Control::Transpose { interval } => {
                walk(body, start, add_intervals(iv, *interval), path, sink)
            }
            Control::Mark { section_id } => {
                // Registered before the body: outer sections precede inner ones (pre-order).
                let index = sink.sections.len();
                sink.sections.push(Section {
                    section_id: section_id.clone(),
                    start,
                    end: start,
                });
                let end = walk(body, start, iv, path, sink)?;
                sink.sections[index].end = end;
                Ok(end)
            }
        },
    }
}

enum Segment {
    /// `.k` (no dot at the root).
    Child(usize),
    /// `*k`.
    Pass(u32),
}

/// Runs `f` with `segment` appended to `path`, then restores it.
fn with_segment<R>(path: &mut String, segment: Segment, f: impl FnOnce(&mut String) -> R) -> R {
    use core::fmt::Write;
    let len = path.len();
    // Writing to a String cannot fail.
    let _ = match segment {
        Segment::Child(index) if len == 0 => write!(path, "{index}"),
        Segment::Child(index) => write!(path, ".{index}"),
        Segment::Pass(pass) => write!(path, "*{pass}"),
    };
    let result = f(path);
    path.truncate(len);
    result
}

#[cfg(test)]
mod tests {
    use super::super::music::*;
    use super::*;
    use crate::theory::chord::{Chord, transpose_chord};
    use crate::theory::chord_types::ChordTypeId;
    use crate::theory::interval::tests::interval_arb;
    use crate::theory::interval::{interval, transpose_pitch};
    use crate::theory::pitch::{Alter, Pitch, PitchClass, Step};
    use crate::time::ticks::{EIGHTH, HALF, QUARTER, WHOLE, tuplet};
    use alloc::vec;
    use alloc::vec::Vec;
    use proptest::prelude::*;

    const C4: Pitch = Pitch::new(Step::C, Alter::Natural, 4);
    const E4: Pitch = Pitch::new(Step::E, Alter::Natural, 4);
    const G4: Pitch = Pitch::new(Step::G, Alter::Natural, 4);

    fn transpose_pitch_value(value: &Pitch, iv: &Interval) -> Option<Pitch> {
        transpose_pitch(*value, *iv).ok()
    }

    fn n(dur: Ticks, value: Pitch) -> Music<Pitch> {
        note(dur, value).unwrap()
    }

    fn r(dur: Ticks) -> Music<Pitch> {
        rest(dur).unwrap()
    }

    fn plain<T: Clone>(music: &Music<T>) -> Vec<MusicEvent<T>> {
        perform(music, PerformOptions::default()).unwrap().events
    }

    #[test]
    fn constructors_reject_bad_durations() {
        assert_eq!(note(-1, C4), Err(MusicError::BadDuration(-1)));
        assert_eq!(rest::<Pitch>(-1), Err(MusicError::BadDuration(-1)));
        assert!(note(0, C4).is_ok());
    }

    #[test]
    fn an_arpeggio_and_a_chord() {
        let music = seq(vec![
            n(QUARTER, C4),
            n(QUARTER, E4),
            n(QUARTER, G4),
            par(vec![n(HALF, C4), n(HALF, E4)]),
        ]);
        let got: Vec<(String, Ticks, Ticks)> = plain(&music)
            .into_iter()
            .map(|e| (e.id, e.tick, e.dur))
            .collect();
        let want: Vec<(String, Ticks, Ticks)> = [
            ("0", 0, 960),
            ("1", 960, 960),
            ("2", 1920, 960),
            ("3.0", 2880, 1920),
            ("3.1", 2880, 1920),
        ]
        .iter()
        .map(|(id, t, d)| (String::from(*id), *t, *d))
        .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn same_tick_keeps_tree_order() {
        let voices: Vec<Music<Pitch>> = (0..12).map(|_| n(QUARTER, C4)).collect();
        let ids: Vec<String> = plain(&par(voices)).into_iter().map(|e| e.id).collect();
        let want: Vec<String> = (0..12).map(|k| alloc::format!("{k}")).collect();
        assert_eq!(ids, want);
    }

    #[test]
    fn repeat_is_unrolled_with_distinct_ids() {
        let music = repeat(2, seq(vec![n(QUARTER, C4), r(QUARTER)]));
        let got: Vec<(String, Ticks)> = plain(&music).into_iter().map(|e| (e.id, e.tick)).collect();
        assert_eq!(
            got,
            vec![(String::from("*0.0"), 0), (String::from("*1.0"), 1920)]
        );
    }

    #[test]
    fn marks_give_sections_and_transposition_applies() {
        let verse = mark("verse", seq(vec![n(QUARTER, C4), n(QUARTER, E4)]));
        let music = seq(vec![
            verse,
            mark("chorus", transpose(interval("2M").unwrap(), n(HALF, C4))),
        ]);
        let p = perform(
            &music,
            PerformOptions {
                transpose: Some(&transpose_pitch_value),
            },
        )
        .unwrap();
        let section = |id: &str, start, end| Section {
            section_id: String::from(id),
            start,
            end,
        };
        assert_eq!(
            p.sections,
            vec![section("verse", 0, 1920), section("chorus", 1920, 3840)]
        );
        assert_eq!(
            p.events.last().map(|e| e.value),
            Some(Pitch::new(Step::D, Alter::Natural, 4))
        );
    }

    #[test]
    fn nested_sections_outer_first() {
        let p = perform(
            &mark("song", mark("verse", n(QUARTER, C4))),
            PerformOptions::default(),
        )
        .unwrap();
        let ids: Vec<&str> = p.sections.iter().map(|s| s.section_id.as_str()).collect();
        assert_eq!(ids, ["song", "verse"]);
    }

    #[test]
    fn a_transpose_node_without_a_transposer_is_an_error() {
        let music = transpose(interval("2M").unwrap(), n(QUARTER, C4));
        assert_eq!(
            perform(&music, PerformOptions::default()),
            Err(PerformError::MissingTransposer)
        );
    }

    #[test]
    fn a_refused_transposition_is_an_error() {
        let music = transpose(
            interval("1A").unwrap(),
            seq(vec![n(QUARTER, Pitch::new(Step::B, Alter::DoubleSharp, 4))]),
        );
        assert_eq!(
            perform(
                &music,
                PerformOptions {
                    transpose: Some(&transpose_pitch_value)
                }
            ),
            Err(PerformError::Untransposable(String::from("0")))
        );
    }

    #[test]
    fn works_for_chords_too() {
        let am = Chord::new(PitchClass::new(Step::A, Alter::Natural), ChordTypeId::Min);
        let progression = transpose(interval("2m").unwrap(), seq(vec![note(WHOLE, am).unwrap()]));
        let by_chord = |c: &Chord, iv: &Interval| transpose_chord(c, iv).ok();
        let p = perform(
            &progression,
            PerformOptions {
                transpose: Some(&by_chord),
            },
        )
        .unwrap();
        assert_eq!(
            p.events[0].value,
            Chord::new(PitchClass::new(Step::B, Alter::Flat), ChordTypeId::Min)
        );
    }

    fn dur_arb() -> impl Strategy<Value = Ticks> {
        proptest::sample::select(vec![
            0,
            EIGHTH,
            QUARTER,
            HALF,
            tuplet(EIGHTH, 3, 2).unwrap(),
        ])
    }

    fn pitch_value_arb() -> impl Strategy<Value = Pitch> {
        proptest::sample::select(vec![C4, E4, G4, Pitch::new(Step::F, Alter::Sharp, 3)])
    }

    /// Random trees of `Music<Pitch>` for the laws.
    fn music_arb() -> impl Strategy<Value = Music<Pitch>> {
        let leaf = prop_oneof![
            (dur_arb(), pitch_value_arb()).prop_map(|(d, v)| n(d, v)),
            dur_arb().prop_map(r),
        ];
        leaf.prop_recursive(4, 32, 3, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..=3).prop_map(seq),
                proptest::collection::vec(inner.clone(), 0..=3).prop_map(par),
                (0u32..=3, inner.clone()).prop_map(|(times, body)| repeat(times, body)),
                (prop_oneof![Just("a"), Just("b")], inner).prop_map(|(id, body)| mark(id, body)),
            ]
        })
    }

    proptest! {
        #[test]
        fn duration_of_seq_and_par(parts in proptest::collection::vec(music_arb(), 0..=4)) {
            let sum: Ticks = parts.iter().map(duration).sum();
            let max: Ticks = parts.iter().map(duration).max().unwrap_or(0);
            prop_assert_eq!(duration(&seq(parts.clone())), sum);
            prop_assert_eq!(duration(&par(parts)), max);
        }

        #[test]
        fn every_event_ends_within_the_whole(music in music_arb()) {
            let total = duration(&music);
            for event in plain(&music) {
                prop_assert!(event.tick + event.dur <= total);
            }
        }

        #[test]
        fn repeat_is_seq_of_copies(body in music_arb(), times in 0u32..=4) {
            let strip = |m: &Music<Pitch>| -> Vec<(Ticks, Ticks, Pitch)> {
                plain(m).into_iter().map(|e| (e.tick, e.dur, e.value)).collect()
            };
            let copies = seq((0..times).map(|_| body.clone()).collect());
            prop_assert_eq!(strip(&repeat(times, body)), strip(&copies));
        }

        #[test]
        fn perform_commutes_with_transpose(music in music_arb(), iv in interval_arb()) {
            let left = perform(&transpose(iv, music.clone()), PerformOptions { transpose: Some(&transpose_pitch_value) })
                .unwrap()
                .events;
            let right: Vec<MusicEvent<Pitch>> = plain(&music)
                .into_iter()
                .map(|e| MusicEvent { value: transpose_pitch(e.value, iv).unwrap(), ..e })
                .collect();
            prop_assert_eq!(left, right);
        }

        #[test]
        fn perform_commutes_with_map(music in music_arb()) {
            let f = |p: &Pitch| p.octave;
            let left = plain(&map_music(&music, &mut { f }));
            let right: Vec<MusicEvent<i32>> = plain(&music)
                .into_iter()
                .map(|e| MusicEvent { id: e.id, tick: e.tick, dur: e.dur, value: f(&e.value) })
                .collect();
            prop_assert_eq!(left, right);
        }
    }
}
