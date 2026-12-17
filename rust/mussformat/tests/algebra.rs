//! The laws of the song algebra (spec §12.4) on random valid songs — tab and chart, seven meters,
//! meter/tempo/strum/swing/key/dynamic/hairpin changes, repeats (whole, in the middle, `:|xN`,
//! implied starts) and voltas, multi-bar strums, ties over bar lines, a form that comes back to a
//! section — and the units of the reference's specs: spans, origins, mix, the notes in ticks.
#![cfg(feature = "algebra")]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mussformat::song::values::{parse_key, parse_pitch};
use mussformat::{
    CORE_FAMILIES, ChordMark, ConcatError, DYNAMICS, Direction, HAIRPINS, INTL, KeyChange, Meter,
    MixErrorCode, PerformOptions, SectionOrigin, SongBar, SongBeat, SongDoc, SongMeta, SongMusic,
    SongNotation, SongNote, SongRef, SongSection, SongSeverity, SongTimeline, SongTrack, Span,
    SpanError, Spot, TabEffect, TabNote, WorkDoc, WorkNote, WorkParseOptions, WorkPrintOptions,
    arrangement, bar_ticks, chart_bars, chart_music, check_song, concat, concat_all, duration,
    embed, empty_song, mix, origin_of, parse_chord, parse_work, perform, print_work, repeat_song,
    seconds_at, skeleton_rev, slice, song_timeline, span_of_bars, span_of_entries, span_of_origin,
    spot_at, spot_index, tab_music, to_music, whole,
};
use proptest::prelude::*;

// ---------------------------------------------------------------------------------------------
// A random valid song (the reference's `songArb`), built from a seed.

const METERS: [(u32, u32); 7] = [(4, 4), (3, 4), (6, 8), (2, 4), (5, 4), (7, 8), (12, 8)];
/// Units that fill any bar of n·480 ticks: plain, dotted, whole triplet groups.
const UNITS: [&[i64]; 15] = [
    &[3840],
    &[1920],
    &[960],
    &[480],
    &[240],
    &[120],
    &[60],
    &[1440],
    &[720],
    &[360],
    &[320, 320, 320],
    &[160, 160, 160],
    &[640, 320],
    &[1680],
    &[840],
];
const SWINGS: [f64; 4] = [0.5, 0.6, 0.67, 0.75];
const ROLES: [&str; 5] = ["verse", "chorus", "intro", "riff", "mystery"];
const KEYS: [&str; 8] = [
    "C major", "Db major", "F# major", "Bb major", "A minor", "C# minor", "Eb minor", "G minor",
];
const CHORDS: [&str; 16] = [
    "C", "Am", "G7", "Dm7", "F#m7b5", "Bbmaj7", "E", "Cadd9", "Gsus4", "Ebdim7", "Abm", "C#7",
    "Bb6", "F9", "Dbmaj7", "B7",
];
const TITLES: [&str; 4] = ["Rising \"Sun\"", "Back\\slash #1", "Éé ♯ 😀", "a"];

fn strums(m: (u32, u32)) -> &'static [&'static str] {
    match m {
        (4, 4) => &["D-DU-UDU", ">DDDD", "pimamima", "D-DU-UDU|DUDUDUDU"],
        (3, 4) => &["DDU", "p-i-m-", "DDU|D-U|x-x"],
        (6, 8) => &["pimami", "D-UD-U", "pimami|D-UD-U"],
        (2, 4) => &["DU", "D-DU"],
        (5, 4) => &["DDDDD"],
        (7, 8) => &["DUDUDUD"],
        _ => &["DUUDUUDUUDUU"],
    }
}

/// mulberry32.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }
    fn chance(&mut self, q: f64) -> bool {
        self.next() < q
    }
}

fn meter((num, den): (u32, u32)) -> Meter {
    Meter { num, den }
}

fn fill(total: i64, rng: &mut Rng) -> Vec<i64> {
    let mut out = Vec::new();
    let mut left = total;
    while left > 0 {
        let fits: Vec<&[i64]> = UNITS
            .iter()
            .copied()
            .filter(|u| u.iter().sum::<i64>() <= left)
            .collect();
        let u = fits[rng.pick(fits.len())];
        out.extend_from_slice(u);
        left -= u.iter().sum::<i64>();
    }
    out
}

/// A random valid song model, as the reference's `buildSong` makes it.
fn build_song(seed: u32, chart: bool, m: (u32, u32), tempo: u32, title: &str) -> SongDoc {
    let mut rng = Rng(seed);
    let chords: Vec<_> = CHORDS
        .iter()
        .map(|c| parse_chord(c, &INTL).unwrap())
        .collect();
    let chord = |rng: &mut Rng| {
        if rng.chance(0.1) {
            None
        } else {
            Some(chords[rng.pick(chords.len())])
        }
    };
    let mut sections = Vec::new();
    let n_sec = 1 + rng.pick(3);
    for si in 0..n_sec {
        let mut cur = m;
        let n_bars = 1 + rng.pick(6);
        // 0 plain, 1 the whole section repeats, 2 voltas at the end, 3 a repeat in the middle,
        // 4 two repeats without `|:` (the second starts right after the first).
        let shape = rng.pick(5);
        let times = 2 + rng.pick(3) as u32;
        let r = rng.pick(n_bars);
        let e = r + rng.pick(n_bars - r);
        let voltas = shape == 3 && e > r && e + 1 < n_bars && rng.chance(0.5);
        let k = r.max(1);
        let implied_start = |bi: usize| shape == 4 && n_bars >= 2 && bi == k;
        let flags = |bi: usize, bar: &mut SongBar| {
            if shape == 4 && n_bars >= 2 {
                if bi == k - 1 {
                    bar.repeat_end = Some(times);
                } else if bi == n_bars - 1 {
                    bar.repeat_end = Some(2);
                }
                return;
            }
            match shape {
                1 => {
                    bar.repeat_start = bi == 0;
                    if bi == n_bars - 1 {
                        bar.repeat_end = Some(times);
                    }
                }
                2 if n_bars >= 3 => {
                    if bi == 0 {
                        bar.repeat_start = true;
                    } else if bi == n_bars - 2 {
                        bar.ending = vec![1];
                        bar.repeat_end = Some(2);
                    } else if bi == n_bars - 1 {
                        bar.ending = vec![2];
                    }
                }
                3 => {
                    bar.repeat_start = bi == r;
                    if voltas && bi == e {
                        bar.ending = (1..times).collect();
                    }
                    if bi == e {
                        bar.repeat_end = Some(times);
                    }
                    if voltas && bi == e + 1 {
                        bar.ending = vec![times];
                    }
                }
                _ => {}
            }
        };
        let section_strum = chart && rng.chance(0.7);
        let mut carried: Option<SongBeat> = None;
        let mut bars = Vec::new();
        for bi in 0..n_bars {
            let mut bar = SongBar::default();
            flags(bi, &mut bar);
            let bar_meter = if rng.chance(if bi == 0 { 0.2 } else { 0.15 }) {
                Some(METERS[rng.pick(METERS.len())])
            } else {
                None
            };
            if let Some(bm) = bar_meter {
                cur = bm;
            }
            let total = bar_ticks(meter(cur)).unwrap();
            if rng.chance(0.1) {
                bar.tempo = Some(20 + rng.pick(381) as u32);
            }
            if rng.chance(0.1) {
                bar.swing = Some(SWINGS[rng.pick(SWINGS.len())]);
            }
            if rng.chance(0.05) {
                bar.extra.insert("cue".into(), "up".into());
            }
            if rng.chance(0.08) {
                bar.key = Some(if rng.chance(0.2) {
                    KeyChange::None
                } else {
                    KeyChange::Key(parse_key(KEYS[rng.pick(KEYS.len())]).unwrap())
                });
            }
            if rng.chance(0.15) {
                bar.dynamic = Some(DYNAMICS[rng.pick(DYNAMICS.len())]);
            }
            if rng.chance(0.1) {
                bar.hairpin = Some(HAIRPINS[rng.pick(HAIRPINS.len())]);
            }
            bar.meter = bar_meter.map(meter);
            if chart {
                let slots: Vec<i64> = [1, 2, 3, 4, 6]
                    .into_iter()
                    .filter(|n| total % n == 0)
                    .collect();
                let n = slots[rng.pick(slots.len())];
                for k in 0..n {
                    if (k == 0 || rng.chance(0.5)) && (k > 0 || bi == 0 || rng.chance(0.8)) {
                        bar.chords.push(ChordMark {
                            at: k * total / n,
                            chord: chord(&mut rng),
                        });
                    }
                }
                let need = bar_meter.is_some() || (bi == 0 && !section_strum);
                if need || rng.chance(0.1) {
                    let s = strums(cur);
                    bar.strum = Some(s[rng.pick(s.len())].into());
                }
            } else {
                let n_voices = if rng.chance(0.2) { 2 } else { 1 };
                for v in 0..n_voices {
                    let durs = fill(total, &mut rng);
                    let mut onset = 0;
                    let mut prev: Option<SongBeat> = if v == 0
                        && !bar.repeat_start
                        && bar.ending.is_empty()
                        && !implied_start(bi)
                    {
                        carried.clone()
                    } else {
                        None
                    };
                    let mut voice = Vec::new();
                    for dur in durs {
                        let n_notes = if rng.chance(0.1) {
                            0
                        } else if rng.chance(0.2) {
                            2 + rng.pick(2)
                        } else {
                            1
                        };
                        let mut strings: Vec<u32> = Vec::new();
                        while strings.len() < n_notes {
                            let s = rng.pick(6) as u32;
                            if !strings.contains(&s) {
                                strings.push(s);
                            }
                        }
                        strings.sort_unstable();
                        let mut notes: Vec<TabNote> = strings
                            .into_iter()
                            .map(|string| {
                                let dead = rng.chance(0.05);
                                let mut fx: Vec<TabEffect> = Vec::new();
                                if rng.chance(0.3) {
                                    for e in [
                                        TabEffect::Legato,
                                        TabEffect::Slide,
                                        TabEffect::Bend {
                                            semitones: 0.5,
                                            release: false,
                                        },
                                        TabEffect::Bend {
                                            semitones: 2.0,
                                            release: true,
                                        },
                                        TabEffect::Vibrato,
                                        TabEffect::Harmonic,
                                        TabEffect::PalmMute,
                                        TabEffect::LetRing,
                                    ] {
                                        let bend = matches!(e, TabEffect::Bend { .. });
                                        if rng.chance(0.25)
                                            && !(bend
                                                && fx
                                                    .iter()
                                                    .any(|f| matches!(f, TabEffect::Bend { .. })))
                                        {
                                            fx.push(e);
                                        }
                                    }
                                }
                                if rng.chance(0.03) {
                                    fx.push(TabEffect::Unknown { text: "tap".into() });
                                }
                                if rng.chance(0.03) {
                                    fx.push(TabEffect::Unknown {
                                        text: "zz 3".into(),
                                    });
                                }
                                TabNote {
                                    string,
                                    fret: if dead && rng.chance(0.5) {
                                        0
                                    } else {
                                        rng.pick(23) as u32
                                    },
                                    dead,
                                    ghost: rng.chance(0.05),
                                    accent: rng.chance(0.05),
                                    velocity: rng.chance(0.05).then(|| 1 + rng.pick(127) as u32),
                                    effects: fx,
                                    ..TabNote::default()
                                }
                            })
                            .collect();
                        // A tie continues the same note of the previous beat.
                        let held = prev.as_ref().and_then(|p| match p.notes.first() {
                            Some(WorkNote::Tab(n)) => Some((n.string, n.fret)),
                            _ => None,
                        });
                        if let Some((string, fret)) = held {
                            if rng.chance(0.15) {
                                notes = vec![TabNote {
                                    string,
                                    fret,
                                    tie: true,
                                    ..TabNote::default()
                                }];
                            }
                        }
                        let brush = if notes.len() > 1 && rng.chance(0.2) {
                            Some(if rng.chance(0.5) {
                                Direction::Down
                            } else {
                                Direction::Up
                            })
                        } else {
                            None
                        };
                        let pick = (!notes.is_empty() && rng.chance(0.1)).then_some(Direction::Up);
                        if v == 0 && rng.chance(0.15) && !bar.chords.iter().any(|c| c.at == onset) {
                            let c = chord(&mut rng);
                            bar.chords.push(ChordMark {
                                at: onset,
                                chord: c,
                            });
                        }
                        onset += dur;
                        let mut beat =
                            SongBeat::new(dur, notes.into_iter().map(WorkNote::Tab).collect());
                        beat.brush = brush;
                        beat.pick = pick;
                        prev = Some(beat.clone());
                        voice.push(beat);
                    }
                    if v == 0 {
                        carried = prev;
                    }
                    bar.voices.push(voice);
                }
                bar.chords.sort_by_key(|c| c.at);
            }
            bars.push(bar);
        }
        let mut section = SongSection {
            id: format!("s{si}"),
            bars,
            ..SongSection::default()
        };
        if rng.chance(0.3) {
            section.role = Some(ROLES[rng.pick(ROLES.len())].into());
        }
        section.ring = rng.chance(0.2);
        if section_strum {
            section.strum = Some(strums(m)[0].into());
        }
        if rng.chance(0.2) {
            section.swing = Some(SWINGS[rng.pick(SWINGS.len())]);
        }
        if rng.chance(0.2) {
            section.origin = Some(SectionOrigin {
                song: "other-song".into(),
                arrangement: Some("tab".into()),
                rev: "abc123".into(),
                section: "verse".into(),
                occurrence: 1 + rng.pick(3) as u32,
                bar: rng.pick(8) as u32,
                pass: None,
                tick: None,
            });
        }
        if rng.chance(0.1) {
            section.extra.insert("mood".into(), "calm".into());
        }
        sections.push(section);
    }
    let mut meta = SongMeta {
        title: title.into(),
        license: "CC0-1.0".into(),
        source: "a property".into(),
        ..SongMeta::default()
    };
    if rng.chance(0.7) {
        meta.composer = Some("X".into());
    } else {
        meta.artist = Some("Y".into());
    }
    if rng.chance(0.2) {
        let refs = [
            SongRef {
                song: "a-song".into(),
                arrangement: Some("tab".into()),
                rev: "ff00".into(),
            },
            SongRef {
                song: "b".into(),
                arrangement: Some("tab".into()),
                rev: "1".into(),
            },
        ];
        meta.origin = Some(refs[..1 + rng.pick(2)].to_vec());
    }
    let mut form: Vec<String> = sections.iter().map(|s| s.id.clone()).collect();
    if rng.chance(0.3) {
        for _ in 0..1 + rng.pick(2) {
            form.push(sections[rng.pick(sections.len())].id.clone());
        }
    }
    SongDoc {
        format_version: 1,
        id: "prop-song".into(),
        arrangement: if chart { "chords" } else { "tab" }.into(),
        notation: if chart {
            SongNotation::Chart
        } else {
            SongNotation::Notes
        },
        meta,
        tempo,
        meter: meter(m),
        key: rng
            .chance(0.5)
            .then(|| parse_key(KEYS[rng.pick(KEYS.len())]).unwrap()),
        track: SongTrack {
            id: "guitar".into(),
            family: "fretted".into(),
            instrument: "guitar-6-std".into(),
            tuning: ["E2", "A2", "D3", "G3", "B3", "E4"]
                .iter()
                .map(|p| parse_pitch(p).unwrap())
                .collect(),
            frets: 22,
            ..SongTrack::default()
        },
        sections,
        form,
        extra_blocks: Vec::new(),
        lyrics: Vec::new(),
    }
}

fn opts() -> WorkParseOptions<'static> {
    WorkParseOptions::with_families(CORE_FAMILIES)
}

fn print(doc: &SongDoc) -> String {
    print_work(
        &embed(doc),
        &WorkPrintOptions {
            hashes: true,
            families: CORE_FAMILIES,
        },
    )
}

/// A generated song as `muss` has it: printed, read and projected (it must read).
fn song(seed: u32, chart: bool, m: usize, tempo: u32, title: usize) -> SongDoc {
    let model = build_song(seed, chart, METERS[m], tempo, TITLES[title]);
    let text = print(&model);
    match parse_work(&text, &opts()) {
        Ok(p) => arrangement(&p.work, &model.arrangement).unwrap(),
        Err(issues) => panic!(
            "a generated song does not read:\n{}\n{text}",
            issues
                .iter()
                .map(|i| i.line_text())
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

fn song_strategy() -> impl Strategy<Value = SongDoc> {
    (
        any::<u32>(),
        any::<bool>(),
        0..7usize,
        20..=400u32,
        0..4usize,
    )
        .prop_map(|(seed, chart, m, tempo, title)| song(seed, chart, m, tempo, title))
}

/// A song and played-bar indices `x ≤ y ≤ z` in `0…bars`.
fn case_strategy() -> impl Strategy<Value = (SongDoc, usize, usize, usize)> {
    (song_strategy(), any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(doc, p, q, r)| {
        let n = song_timeline(&doc).unwrap().bars.len() + 1;
        let mut v = [p as usize % n, q as usize % n, r as usize % n];
        v.sort_unstable();
        (doc, v[0], v[1], v[2])
    })
}

// ---------------------------------------------------------------------------------------------
// What a song means (the `≡` of the laws): the played bars, the notes, the strokes and chords.

#[derive(Debug, Clone, PartialEq)]
struct Meaning {
    ticks: i64,
    bars: Vec<String>,
    /// `(tick, dur, the note but its tie and place, tied in the window)`, sorted.
    notes: Vec<(i64, i64, String, bool)>,
    strokes: Vec<String>,
    chords: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Ties {
    Window,
    Ignore,
}

fn meaning(doc: &SongDoc, from: Option<usize>, to: Option<usize>, ties: Ties) -> Meaning {
    let t = song_timeline(doc).unwrap();
    let from = from.unwrap_or(0);
    let to = to.unwrap_or(t.bars.len());
    let t0 = t.bars.get(from).map_or(t.ticks, |b| b.start);
    let t1 = t.bars.get(to).map_or(t.ticks, |b| b.start);
    let inside = |tick: i64| tick >= t0 && tick < t1;
    let bars = t.bars[from..to]
        .iter()
        .map(|b| {
            format!(
                "{} {} {}/{} {} {} {:?} {:?} {:?}",
                b.start - t0,
                b.dur,
                b.meter.num,
                b.meter.den,
                b.tempo,
                b.swing.unwrap_or(0.5),
                b.key,
                b.dynamic,
                b.hairpin
            )
        })
        .collect();
    let mut notes = Vec::new();
    let mut strokes = Vec::new();
    let mut chords = Vec::new();
    if doc.notation == SongNotation::Notes {
        let events: Vec<_> = perform(&tab_music(doc, &t), PerformOptions::default())
            .unwrap()
            .events
            .into_iter()
            .filter(|e| inside(e.tick))
            .collect();
        for e in &events {
            let v = &e.value;
            let tied = v.tie
                && ties != Ties::Ignore
                && events.iter().any(|p| {
                    p.value.voice == v.voice
                        && p.value.string == v.string
                        && p.value.fret == v.fret
                        && p.tick + p.dur == e.tick
                });
            let bare = SongNote {
                tie: false,
                at: mussformat::NoteRef {
                    section: 0,
                    bar: 0,
                    voice: 0,
                    beat: 0,
                    note: 0,
                },
                ..v.clone()
            };
            notes.push((e.tick - t0, e.dur, format!("{bare:?}"), tied));
        }
        notes.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    } else {
        let m = chart_music(doc, &t);
        strokes = perform(&m.strokes, PerformOptions::default())
            .unwrap()
            .events
            .into_iter()
            .filter(|e| inside(e.tick))
            .map(|e| format!("{} {} {:?}", e.tick - t0, e.dur, e.value))
            .collect();
        let mut spans: Vec<(i64, i64, String)> = Vec::new();
        for e in perform(&m.chords, PerformOptions::default())
            .unwrap()
            .events
        {
            let start = e.tick.max(t0);
            let end = (e.tick + e.dur).min(t1);
            if start >= end {
                continue;
            }
            let chord = format!("{:?}", e.value.chord);
            match spans.last_mut() {
                Some(last) if last.2 == chord && last.1 == start => last.1 = end,
                _ => spans.push((start, end, chord)),
            }
        }
        chords = spans
            .into_iter()
            .map(|(s, e, c)| format!("{}-{} {c}", s - t0, e - t0))
            .collect();
    }
    Meaning {
        ticks: t1 - t0,
        bars,
        notes,
        strokes,
        chords,
    }
}

fn all(doc: &SongDoc) -> Meaning {
    meaning(doc, None, None, Ties::Window)
}

fn span_of(t: &SongTimeline, from: usize, to: usize) -> Span {
    Span {
        from: spot_at(t, from).unwrap(),
        to: spot_at(t, to).unwrap(),
    }
}

fn seconds(doc: &SongDoc) -> f64 {
    let t = song_timeline(doc).unwrap();
    seconds_at(&t.tempo, t.ticks as f64, None).unwrap()
}

/// The fragment is a valid file — its work — that reads back to itself, with no errors of
/// `check_song`.
fn valid_text(doc: &SongDoc) -> Result<(), TestCaseError> {
    let text = print(doc);
    let p = parse_work(&text, &opts()).map_err(|issues| {
        TestCaseError::fail(format!(
            "{}\n{text}",
            issues
                .iter()
                .map(|i| i.line_text())
                .collect::<Vec<_>>()
                .join("\n")
        ))
    })?;
    let back = arrangement(&p.work, &doc.arrangement);
    prop_assert_eq!(back.as_ref(), Some(doc));
    let errors: Vec<_> = check_song(doc, None)
        .into_iter()
        .filter(|p| p.severity == SongSeverity::Error)
        .collect();
    prop_assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 5e-7
}

fn prop_ref() -> SongRef {
    SongRef {
        song: "prop-song".into(),
        arrangement: Some("tab".into()),
        rev: "abc123".into(),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn law_1_a_slice_of_the_whole_is_the_song(doc in song_strategy()) {
        let r = prop_ref();
        let piece = slice(&doc, whole(&doc), Some(&r)).unwrap();
        prop_assert_eq!(all(&piece), all(&doc));
        valid_text(&piece)?;
    }

    #[test]
    fn law_2_concat_is_associative_with_empty_as_identity_and_plays_a_then_b(
        seed in any::<(u32, u32, u32)>(),
        chart in any::<bool>(),
        m in any::<(u8, u8, u8)>(),
    ) {
        let a = song(seed.0, chart, usize::from(m.0) % 7, 90, 0);
        let b = song(seed.1, chart, usize::from(m.1) % 7, 120, 1);
        let c = song(seed.2, chart, usize::from(m.2) % 7, 60, 2);
        // A chart and notes do not concatenate.
        let other = SongDoc { notation: if chart { SongNotation::Notes } else { SongNotation::Chart }, ..b.clone() };
        prop_assert_eq!(concat(&a, &other), Err(ConcatError::IncompatibleNotation));
        let left = concat(&concat(&a, &b).unwrap(), &c).unwrap();
        let right = concat(&a, &concat(&b, &c).unwrap()).unwrap();
        prop_assert_eq!(all(&left), all(&right));
        prop_assert_eq!(concat(&empty_song(&a), &b), Ok(b.clone()));
        prop_assert_eq!(concat(&a, &empty_song(&b)), Ok(a.clone()));
        let ab = concat(&a, &b).unwrap();
        let ta = song_timeline(&a).unwrap().bars.len();
        prop_assert_eq!(meaning(&ab, None, Some(ta), Ties::Window), all(&a));
        prop_assert_eq!(meaning(&ab, Some(ta), None, Ties::Window), all(&b));
        prop_assert_eq!(all(&ab).ticks, all(&a).ticks + all(&b).ticks);
        prop_assert!(close(seconds(&ab), seconds(&a) + seconds(&b)));
        valid_text(&left)?;
    }

    #[test]
    fn law_3_a_cut_glues_back_but_for_a_tie_at_the_cut((doc, x, y, z) in case_strategy()) {
        let t = song_timeline(&doc).unwrap();
        let xz = slice(&doc, span_of(&t, x, z), None).unwrap();
        let glued = concat(
            &slice(&doc, span_of(&t, x, y), None).unwrap(),
            &slice(&doc, span_of(&t, y, z), None).unwrap(),
        )
        .unwrap();
        prop_assert_eq!(
            meaning(&glued, None, None, Ties::Ignore),
            meaning(&xz, None, None, Ties::Ignore)
        );
        // The only difference: ties whose origin is cut off at y.
        let tick = |i: usize| t.bars.get(i).map_or(t.ticks, |b| b.start);
        let at_y = tick(y) - tick(x);
        let g = all(&glued).notes;
        for n in all(&xz).notes {
            if !g.contains(&n) {
                prop_assert!(n.0 == at_y && n.3, "{n:?} differs, not a tie at {at_y}");
            }
        }
    }

    #[test]
    fn law_4_durations_add_up_in_ticks_and_seconds((doc, x, y, z) in case_strategy()) {
        let t = song_timeline(&doc).unwrap();
        let tick = |i: usize| t.bars.get(i).map_or(t.ticks, |b| b.start);
        let cut = |a: usize, b: usize| slice(&doc, span_of(&t, a, b), None).unwrap();
        let (xy, yz, xz) = (cut(x, y), cut(y, z), cut(x, z));
        let ticks = |d: &SongDoc| song_timeline(d).unwrap().ticks;
        prop_assert_eq!(ticks(&xy) + ticks(&yz), ticks(&xz));
        prop_assert_eq!(ticks(&xz), tick(z) - tick(x));
        prop_assert!(close(seconds(&xy) + seconds(&yz), seconds(&xz)));
        let at = |i: usize| seconds_at(&t.tempo, tick(i) as f64, None).unwrap();
        prop_assert!(close(seconds(&xz), at(z) - at(x)));
    }

    #[test]
    fn law_5_a_slice_is_a_valid_text((doc, x, _y, z) in case_strategy()) {
        if x != z {
            let t = song_timeline(&doc).unwrap();
            valid_text(&slice(&doc, span_of(&t, x, z), Some(&prop_ref())).unwrap())?;
            valid_text(&slice(&doc, span_of(&t, x, z), None).unwrap())?;
        }
    }

    #[test]
    fn law_6_the_music_of_a_slice_is_the_music_of_the_song_there((doc, x, _y, z) in case_strategy()) {
        let t = song_timeline(&doc).unwrap();
        let piece = slice(&doc, span_of(&t, x, z), None).unwrap();
        prop_assert_eq!(all(&piece), meaning(&doc, Some(x), Some(z), Ties::Window));
    }

    #[test]
    fn every_bar_of_a_slice_leads_back_to_its_bar((doc, x, _y, z) in case_strategy()) {
        let r = prop_ref();
        let t = song_timeline(&doc).unwrap();
        let span = span_of(&t, x, z);
        let part = slice(&doc, span, Some(&r)).unwrap();
        let source = |q: &SongRef| (q.song == r.song).then(|| doc.clone());
        let ft = song_timeline(&part).unwrap();
        for (i, b) in ft.bars.iter().enumerate() {
            let s = &t.bars[x + i];
            let place = origin_of(&part, b.start, source, Some(&ft)).unwrap();
            let spot = spot_at(&t, x + i).unwrap();
            prop_assert_eq!(&place.section, &doc.sections[s.section].id);
            prop_assert_eq!(place.occurrence, s.occurrence);
            prop_assert_eq!((place.at, place.bar, place.pass), (spot.at, spot.bar, spot.pass));
            prop_assert_eq!(place.song_ref(), r.clone());
        }
        let one = mussformat::OriginSpan { song_ref: r.clone(), span };
        let want = if x == z { vec![] } else { vec![one.clone()] };
        prop_assert_eq!(span_of_origin(&part, source), Some(want));
        // A loop of the piece is still the same piece of the song.
        let twice = if x == z { vec![] } else { vec![one.clone(), one] };
        prop_assert_eq!(span_of_origin(&repeat_song(&part, 2), source), Some(twice));
    }

    #[test]
    fn w4_mix_is_the_concatenation_of_slices(doc in song_strategy(), pick in any::<u8>()) {
        // A work of the song and a follower that writes every section a fret lower.
        let mut work = embed(&doc);
        let mut follower = work.arrangements[0].clone();
        follower.id = "low".into();
        follower.follows = Some(doc.arrangement.clone());
        follower.form = None;
        follower.name = None;
        for s in &mut follower.sections {
            s.origin = None;
            s.name = None;
            s.role = None;
            s.swing = None;
            for b in &mut s.bars {
                for v in &mut b.voices {
                    for beat in v.iter_mut() {
                        for n in &mut beat.notes {
                            if let WorkNote::Tab(n) = n {
                                n.fret = n.fret.saturating_sub(1);
                            }
                        }
                    }
                }
            }
        }
        work.arrangements.push(follower);
        let base = doc.arrangement.clone();
        let lead = arrangement(&work, &base).unwrap();
        let chosen: Vec<&str> = lead
            .sections
            .iter()
            .enumerate()
            .filter(|(i, _)| pick & (1 << (i % 8)) != 0)
            .map(|(_, s)| s.id.as_str())
            .collect();
        let by: Vec<(&str, &str)> = chosen.iter().map(|s| (*s, "low")).collect();
        let mixed = mix(&work, &base, &by).unwrap();
        let rev = skeleton_rev(&lead);
        // Runs of the form from one arrangement, sliced, concatenated.
        let from_low = |at: usize| chosen.contains(&lead.form[at].as_str());
        let mut pieces = Vec::new();
        let mut from = 0;
        while from < lead.form.len() {
            let mut to = from + 1;
            while to < lead.form.len() && from_low(to) == from_low(from) {
                to += 1;
            }
            let id = if from_low(from) { "low" } else { base.as_str() };
            let song = arrangement(&work, id).unwrap();
            let r = SongRef { song: work.id.clone(), arrangement: Some(id.into()), rev: rev.clone() };
            pieces.push(slice(&song, Span { from: Spot::new(from, 0, 1), to: Spot::new(to, 0, 1) }, Some(&r)).unwrap());
            from = to;
        }
        prop_assert_eq!(concat_all(&pieces[0], &pieces[1..]), Ok(mixed));
    }
}

// ---------------------------------------------------------------------------------------------
// Units.

#[test]
fn the_generated_songs_have_what_the_laws_are_about() {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 0..300u32 {
        let doc = song(seed, seed % 2 == 0, (seed % 7) as usize, 100, 0);
        let bars = || doc.sections.iter().flat_map(|s| &s.bars);
        let mut count =
            |k: &'static str, yes: bool| *seen.entry(k).or_default() += usize::from(yes);
        count("chart", doc.notation == SongNotation::Chart);
        count("repeat", bars().any(|b| b.repeat_end.is_some()));
        count(
            "implied start",
            doc.sections
                .iter()
                .any(|s| s.bars.iter().filter(|b| b.repeat_end.is_some()).count() > 1),
        );
        count("volta", bars().any(|b| !b.ending.is_empty()));
        count(
            "tie",
            bars().any(|b| {
                b.voices
                    .iter()
                    .flatten()
                    .any(|beat| beat.notes.iter().any(WorkNote::tie))
            }),
        );
        count(
            "two-bar strum",
            bars().any(|b| b.strum.as_deref().is_some_and(|s| s.contains('|'))),
        );
        count("meter change", bars().any(|b| b.meter.is_some()));
        count("key change", bars().any(|b| b.key.is_some()));
        count("dynamic", bars().any(|b| b.dynamic.is_some()));
        count("hairpin", bars().any(|b| b.hairpin.is_some()));
        count("refrain", doc.form.len() > doc.sections.len());
        count("two voices", bars().any(|b| b.voices.len() > 1));
    }
    for (k, n) in &seen {
        assert!(*n >= 5, "only {n} songs with {k}: {seen:?}");
    }
}

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn doc_of(text: &str) -> SongDoc {
    let p = parse_work(text, &opts()).unwrap_or_else(|i| {
        panic!(
            "{}",
            i.iter()
                .map(|i| i.line_text())
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    arrangement(&p.work, &p.work.arrangements[0].id).unwrap()
}

fn sample(name: &str) -> SongDoc {
    doc_of(&fs::read_to_string(root().join(format!("corpus/valid/{name}.expected.muss"))).unwrap())
}

/// A one-arrangement file around `body`.
fn song_text(chart: bool, body: &str, form: &str) -> String {
    format!(
        "muss 1\n\nmeta\n  id: test-song\n  title: Test\n  composer: Example Composer\n  license: CC0-1.0\n  source: unit test\n  tempo: 100\n  meter: 4/4\n\ntrack guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n  capo: 0\n  frets: 22\narrangement {}\n  track: guitar\n{}{body}\n\nform {form}\n",
        if chart { "chords" } else { "tab" },
        if chart { "  notation: chart\n" } else { "" }
    )
}

fn tab(body: &str, form: &str) -> SongDoc {
    doc_of(&song_text(false, body, form))
}

fn chart(body: &str, form: &str) -> SongDoc {
    doc_of(&song_text(true, body, form))
}

#[test]
fn a_span_must_not_run_backwards_and_spots_must_be_played() {
    let doc = song(7, false, 0, 100, 3);
    let t = song_timeline(&doc).unwrap();
    assert!(!t.bars.is_empty());
    let back = Span {
        from: spot_at(&t, 1).unwrap(),
        to: spot_at(&t, 0).unwrap(),
    };
    assert_eq!(
        slice(&doc, back, None),
        Err(mussformat::SliceError::Span(SpanError::Backwards))
    );
    let no = Spot::new(0, 99, 1);
    assert_eq!(spot_index(&t, no), Err(SpanError::NoSpot { spot: no }));
    assert!(spot_index(&t, Spot::new(99, 0, 1)).is_err());
    assert_eq!(
        spot_at(&t, t.bars.len() + 1),
        Err(SpanError::NoIndex {
            index: t.bars.len() + 1
        })
    );
    let bad = Span {
        from: Spot::new(0, 0, 1),
        to: Spot::new(0, 99, 7),
    };
    assert!(matches!(
        slice(&doc, bad, None),
        Err(mussformat::SliceError::Span(SpanError::NoSpot { .. }))
    ));
}

#[test]
fn a_kept_repeat_whose_start_is_implied_keeps_it_when_the_group_before_is_unrolled() {
    let d = tab(
        "section a\n| :1 0.6\n| :1 1.6 :|\n| :1 2.6\n| :1 3.6 :|",
        "a a",
    );
    let part = slice(
        &d,
        Span {
            from: Spot::new(0, 0, 2),
            to: Spot::new(1, 0, 1),
        },
        None,
    )
    .unwrap();
    let t = song_timeline(&part).unwrap();
    let frets: Vec<u32> = t
        .bars
        .iter()
        .map(
            |b| match &part.sections[b.section].bars[b.bar].voices[0][0].notes[0] {
                WorkNote::Tab(n) => n.fret,
                _ => unreachable!(),
            },
        )
        .collect();
    assert_eq!(frets, [0, 1, 2, 3, 2, 3]);
    assert!(part.sections[0].bars[2].repeat_start);
}

#[test]
fn an_empty_span_is_the_empty_song_and_with_a_ref_records_where_from() {
    let doc = song(7, false, 0, 100, 3);
    let t = song_timeline(&doc).unwrap();
    let r = prop_ref();
    let none = slice(&doc, span_of(&t, 0, 0), Some(&r)).unwrap();
    let mut want = empty_song(&doc);
    want.meta.origin = Some(vec![r]);
    assert_eq!(none, want);
    assert_eq!(
        whole(&empty_song(&doc)),
        Span {
            from: Spot::new(0, 0, 1),
            to: Spot::new(0, 0, 1)
        }
    );
}

#[test]
fn concat_needs_the_same_track_and_notation_and_concat_all_stops_at_the_first_error() {
    let doc = song(7, false, 0, 100, 3);
    let mut other = doc.clone();
    other.track.capo = 2;
    assert_eq!(concat(&doc, &other), Err(ConcatError::IncompatibleTrack));
    let mut drop_d = doc.clone();
    drop_d.track.tuning[0] = parse_pitch("D2").unwrap();
    assert_eq!(concat(&doc, &drop_d), Err(ConcatError::IncompatibleTrack));
    let mut x = doc.clone();
    x.track.instrument = "x".into();
    assert!(concat(&doc, &x).is_err());
    let mut no_tuning = doc.clone();
    no_tuning.track.tuning.clear();
    assert!(concat(&doc, &no_tuning).is_err());
    let mut family = doc.clone();
    family.track.family = "x-acme-other".into();
    assert_eq!(concat(&doc, &family), Err(ConcatError::IncompatibleTrack));
    let mut voices = doc.clone();
    voices.track.voices = vec!["rh".into()];
    assert_eq!(concat(&doc, &voices), Err(ConcatError::IncompatibleTrack));
    assert_eq!(
        concat_all(&doc, &[other, doc.clone()]),
        Err(ConcatError::IncompatibleTrack)
    );
    assert_eq!(concat_all(&doc, &[]), Ok(doc.clone()));
    let three = concat_all(&doc, &[doc.clone(), doc.clone()]).unwrap();
    assert_eq!(all(&three), all(&repeat_song(&doc, 3)));
    assert_eq!(three.form.len(), 3 * doc.form.len());
    let mut ids: Vec<&String> = three.sections.iter().map(|s| &s.id).collect();
    ids.dedup();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), three.sections.len());
}

#[test]
fn concat_keeps_the_meta_of_a_with_the_origins_of_both_and_the_wider_neck() {
    let doc = song(7, false, 0, 100, 3);
    let r = prop_ref();
    let b_ref = SongRef {
        song: "b".into(),
        arrangement: None,
        rev: "1".into(),
    };
    let mut a = doc.clone();
    a.meta.origin = Some(vec![r.clone()]);
    let mut b = doc.clone();
    b.meta.origin = Some(vec![r.clone(), b_ref.clone()]);
    b.track.frets = 24;
    let ab = concat(&a, &b).unwrap();
    assert_eq!(ab.meta.origin, Some(vec![r, b_ref]));
    assert_eq!(ab.track.frets, 24);
    let mut plain = doc.clone();
    plain.meta.origin = None;
    assert_eq!(concat(&plain, &plain).unwrap().meta.origin, None);
}

#[test]
fn concat_stamps_the_meter_tempo_and_key_of_b_and_renames_its_sections() {
    let a = tab("section a\n| :1 0.6", "a");
    let mut b = tab(
        "section a\n| :1 0.5\nsection b\n| meter=3/4 :2. 0.4",
        "a b a",
    );
    b.meter = Meter { num: 6, den: 8 };
    b.tempo = 80;
    b.key = parse_key("D major");
    let ab = concat(&a, &b).unwrap();
    assert_eq!(ab.form, ["a", "a-2", "b", "a-2"]);
    let first = &ab.sections[1].bars[0];
    assert_eq!(first.meter, Some(Meter { num: 6, den: 8 }));
    assert_eq!(first.tempo, Some(80));
    assert_eq!(
        first.key,
        Some(KeyChange::Key(parse_key("D major").unwrap()))
    );
    // A bar that writes its meter keeps it.
    assert_eq!(ab.sections[2].bars[0].meter, Some(Meter { num: 3, den: 4 }));
    let mut keyed = a.clone();
    keyed.key = parse_key("A minor");
    let back = concat(&keyed, &a).unwrap();
    assert_eq!(back.sections[1].bars[0].key, Some(KeyChange::None));
}

#[test]
fn repeat_is_n_times_the_form_and_0_is_empty() {
    let doc = song(7, false, 0, 100, 3);
    assert_eq!(repeat_song(&doc, 0), empty_song(&doc));
    assert_eq!(repeat_song(&doc, 1), doc);
    assert_eq!(repeat_song(&doc, 3).form.len(), 3 * doc.form.len());
}

#[test]
fn a_cut_of_an_unrolled_repeat_writes_key_none_where_the_source_had_no_key() {
    let doc = tab("section a\n|: :1 0.6\n| key=D-major :1 0.5 :|", "a");
    let t = song_timeline(&doc).unwrap();
    let span = Span {
        from: spot_at(&t, 1).unwrap(),
        to: whole(&doc).to,
    };
    let piece = slice(&doc, span, Some(&prop_ref())).unwrap();
    let d = KeyChange::Key(parse_key("D major").unwrap());
    let keys: Vec<_> = piece.sections[0].bars.iter().map(|b| b.key).collect();
    assert_eq!(keys, [Some(d), Some(KeyChange::None), Some(d)]);
    assert_eq!(all(&piece), meaning(&doc, Some(1), None, Ties::Window));
    let printed = print(&piece);
    assert!(printed.contains("| key=none :1 0.6"), "{printed}");
    assert!(parse_work(&printed, &opts()).is_ok());
}

#[test]
fn a_chart_cut_starts_with_the_chord_held_there_and_rotates_its_strum() {
    let doc = chart(
        "section a strum=D-DU-UDU|DDDD\n| [Am] - [C] -\n| - [G]\n| [E]",
        "a",
    );
    let t = song_timeline(&doc).unwrap();
    let piece = slice(&doc, span_of(&t, 1, 3), None).unwrap();
    let s = &piece.sections[0];
    assert_eq!(s.strum.as_deref(), Some("DDDD|D-DU-UDU"));
    let held = &s.bars[0].chords[0];
    assert_eq!(held.at, 0);
    assert_eq!(held.chord, Some(parse_chord("C", &INTL).unwrap()));
    assert_eq!(all(&piece), meaning(&doc, Some(1), Some(3), Ties::Window));
}

#[test]
fn spans_of_form_entries() {
    let doc = sample("house-of-the-rising-sun");
    let t = song_timeline(&doc).unwrap();
    let span = span_of_entries(&t, 2, 4).unwrap();
    assert_eq!(span.from, Spot::new(2, 0, 1));
    assert_eq!(span.to, Spot::new(5, 0, 1));
    assert_eq!(span_of_entries(&t, 0, 4), Ok(whole(&doc)));
    assert_eq!(
        span_of_entries(&t, 3, 2),
        Err(SpanError::NoEntries { first: 3, last: 2 })
    );
    assert!(span_of_entries(&t, 0, 9).is_err());
}

#[test]
fn spans_of_written_bars_play_a_repeat_among_them_as_written() {
    let doc = tab("section a\n|: :1 0.6\n| :1 1.6 :|\n| :1 2.6\n| :1 3.6", "a");
    let t = song_timeline(&doc).unwrap();
    let span = span_of_bars(&doc, &t, 0, 0, 2).unwrap(); // 0 1 :| 2 → 0 1 0 1 2
    assert_eq!(
        spot_index(&t, span.to).unwrap() - spot_index(&t, span.from).unwrap(),
        5
    );
    assert_eq!(span.from, Spot::new(0, 0, 1));
    assert_eq!(span.to, Spot::new(0, 3, 1));
    assert_eq!(
        span_of_bars(&doc, &t, 0, 3, 3),
        Ok(Span {
            from: Spot::new(0, 3, 1),
            to: Spot::new(1, 0, 1)
        })
    );
    // Inside a repeat body, no repeat end among them: each bar once.
    let doc = tab("section a\n|: :1 0.6\n| :1 1.6\n| :1 2.6 :|\n| :1 3.6", "a");
    let t = song_timeline(&doc).unwrap();
    assert_eq!(
        span_of_bars(&doc, &t, 0, 0, 1),
        Ok(Span {
            from: Spot::new(0, 0, 1),
            to: Spot::new(0, 2, 1)
        })
    );
}

#[test]
fn spans_of_written_bars_refuse_bars_that_do_not_play_there() {
    let doc = sample("house-of-the-rising-sun");
    let t = song_timeline(&doc).unwrap();
    for (at, a, b) in [
        (0, 5, 2),
        (0, 0, 99),
        (0, 99, 99),
        (9, 0, 0),
        (0, 0, usize::MAX),
    ] {
        assert_eq!(
            span_of_bars(&doc, &t, at, a, b),
            Err(SpanError::NoBars {
                at,
                from_bar: a,
                to_bar: b
            })
        );
    }
    let v = tab(
        "section a\n|: :1 0.6\n| ending=1 :1 1.6\n| ending=1 :1 2.6 :|\n| ending=2 :1 3.6",
        "a",
    );
    let vt = song_timeline(&v).unwrap();
    assert!(span_of_bars(&v, &vt, 0, 1, 1).is_ok());
    assert!(span_of_bars(&v, &vt, 0, 3, 3).is_ok());
}

// Origins.

fn sun_ref() -> SongRef {
    SongRef {
        song: "house-of-the-rising-sun".into(),
        arrangement: None,
        rev: "0123456789abcdef".into(),
    }
}

fn king_ref() -> SongRef {
    SongRef {
        song: "in-the-hall-of-the-mountain-king".into(),
        arrangement: None,
        rev: "fedcba".into(),
    }
}

fn sources() -> impl Fn(&SongRef) -> Option<SongDoc> + Copy {
    |r: &SongRef| match r.song.as_str() {
        "house-of-the-rising-sun" => Some(sample("house-of-the-rising-sun")),
        "in-the-hall-of-the-mountain-king" => Some(sample("in-the-hall-of-the-mountain-king")),
        _ => None,
    }
}

const VERSE_2_TO_END: Span = Span {
    from: Spot::new(2, 0, 1),
    to: Spot::new(5, 0, 1),
};

#[test]
fn every_played_bar_of_verse_2_to_the_end_leads_back_to_its_bar() {
    let sun = sample("house-of-the-rising-sun");
    let part = slice(&sun, VERSE_2_TO_END, Some(&sun_ref())).unwrap();
    assert_eq!(part.form, ["verse", "verse-2", "outro"]);
    let t = song_timeline(&sun).unwrap();
    let pt = song_timeline(&part).unwrap();
    let first = t.sections[2].first;
    assert_eq!(pt.bars.len(), t.bars.len() - first);
    for (i, b) in pt.bars.iter().enumerate() {
        let s = &t.bars[first + i];
        let entry = &t.sections[s.form];
        assert_eq!(
            origin_of(&part, b.start, sources(), Some(&pt)),
            Some(mussformat::SongPlace {
                song: sun_ref().song,
                arrangement: None,
                rev: sun_ref().rev,
                section: entry.section_id.clone(),
                occurrence: entry.occurrence,
                at: entry.form,
                bar: s.bar,
                pass: s.pass,
            })
        );
    }
    assert_eq!(
        span_of_origin(&part, sources()),
        Some(vec![mussformat::OriginSpan {
            song_ref: sun_ref(),
            span: VERSE_2_TO_END
        }])
    );
}

#[test]
fn the_joint_of_two_songs_leads_to_both_and_pieces_that_meet_are_one_span() {
    let sun = sample("house-of-the-rising-sun");
    let king = sample("in-the-hall-of-the-mountain-king");
    let verse_span = Span {
        from: Spot::new(1, 2, 2),
        to: Spot::new(2, 0, 1),
    };
    let riff_span = Span {
        from: Spot::new(1, 3, 1),
        to: Spot::new(2, 0, 1),
    };
    let verse = slice(&sun, verse_span, Some(&sun_ref())).unwrap();
    let riff = slice(&king, riff_span, Some(&king_ref())).unwrap();
    let both = concat(&verse, &riff).unwrap();
    let t = song_timeline(&both).unwrap();
    let at0 = origin_of(&both, 0, sources(), Some(&t)).unwrap();
    assert_eq!(
        (
            at0.section.as_str(),
            at0.occurrence,
            at0.at,
            at0.bar,
            at0.pass
        ),
        ("verse", 1, 1, 2, 2)
    );
    let at6 = origin_of(&both, t.bars[6].start, sources(), None).unwrap();
    assert_eq!(at6.song_ref(), king_ref());
    assert_eq!(
        (
            at6.section.as_str(),
            at6.occurrence,
            at6.at,
            at6.bar,
            at6.pass
        ),
        ("theme", 1, 1, 3, 1)
    );
    let os = |r: SongRef, span: Span| mussformat::OriginSpan { song_ref: r, span };
    assert_eq!(
        span_of_origin(&both, sources()),
        Some(vec![os(sun_ref(), verse_span), os(king_ref(), riff_span)])
    );
    let next = slice(&sun, VERSE_2_TO_END, Some(&sun_ref())).unwrap();
    let glued = concat(&verse, &next).unwrap();
    assert_eq!(
        span_of_origin(&glued, sources()),
        Some(vec![os(
            sun_ref(),
            Span {
                from: verse_span.from,
                to: VERSE_2_TO_END.to
            }
        )])
    );
}

#[test]
fn a_source_is_asked_once_per_song_revision() {
    let sun = sample("house-of-the-rising-sun");
    let part = slice(&sun, VERSE_2_TO_END, Some(&sun_ref())).unwrap();
    let mut calls = 0;
    let fresh = |r: &SongRef| {
        calls += 1;
        sources()(r)
    };
    assert_eq!(span_of_origin(&part, fresh).map(|s| s.len()), Some(1));
    assert_eq!(calls, 1);
}

#[test]
fn no_origin_no_source_or_a_changed_source_gives_none() {
    let sun = sample("house-of-the-rising-sun");
    let part = slice(&sun, VERSE_2_TO_END, Some(&sun_ref())).unwrap();
    let with_origin = |f: &dyn Fn(&mut SectionOrigin)| {
        let mut d = part.clone();
        f(d.sections[0].origin.as_mut().unwrap());
        d
    };
    assert_eq!(origin_of(&sun, 0, sources(), None), None);
    assert_eq!(origin_of(&empty_song(&part), 0, sources(), None), None);
    assert_eq!(origin_of(&part, 0, |_: &SongRef| None, None), None);
    assert_eq!(
        origin_of(&with_origin(&|o| o.occurrence = 9), 0, sources(), None),
        None
    );
    assert_eq!(
        origin_of(&with_origin(&|o| o.bar = 99), 0, sources(), None),
        None
    );
    // Starts at the last bar of the occurrence: the rest of the piece is not in the song.
    let late = with_origin(&|o| {
        o.bar = 11;
        o.pass = Some(2);
    });
    let place = origin_of(&late, 0, sources(), None).unwrap();
    assert_eq!((place.bar, place.pass), (11, 2));
    let lt = song_timeline(&late).unwrap();
    assert_eq!(origin_of(&late, lt.bars[1].start, sources(), None), None);
    assert_eq!(span_of_origin(&late, sources()), None);
    assert_eq!(span_of_origin(&empty_song(&part), sources()), Some(vec![]));
    // The reserved `+TICK` is kept and ignored.
    let ticked = with_origin(&|o| o.tick = Some(480));
    assert_eq!(
        origin_of(&ticked, 0, sources(), None),
        origin_of(&part, 0, sources(), None)
    );
}

#[test]
fn two_arrangements_of_one_song_are_two_sources() {
    let sun = sample("house-of-the-rising-sun");
    let tab_ref = SongRef {
        arrangement: Some("tab".into()),
        ..sun_ref()
    };
    let chords_ref = SongRef {
        arrangement: Some("chords".into()),
        ..sun_ref()
    };
    let both = concat(
        &slice(&sun, VERSE_2_TO_END, Some(&tab_ref)).unwrap(),
        &slice(&sun, VERSE_2_TO_END, Some(&chords_ref)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        both.sections[0]
            .origin
            .as_ref()
            .unwrap()
            .arrangement
            .as_deref(),
        Some("tab")
    );
    let os = |r: SongRef| mussformat::OriginSpan {
        song_ref: r,
        span: VERSE_2_TO_END,
    };
    assert_eq!(
        span_of_origin(&both, sources()),
        Some(vec![os(tab_ref), os(chords_ref)])
    );
}

// Mix.

fn mix_work() -> WorkDoc {
    let text = [
        "muss 1",
        "",
        "meta\n  id: case\n  title: Case\n  composer: Traditional\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4",
        "",
        "track guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4",
        "",
        "track low\n  family: fretted\n  instrument: guitar-6-std\n  tuning: D2 A2 D3 G3 B3 E4",
        "",
        "arrangement melody\n  track: guitar\nsection a\n| :2 0.1 2.1\nsection b\n| :2 3.1 0.1\nform a b a",
        "",
        "arrangement full\n  track: guitar\n  follows: melody\nsection a\n| :2 0.1 (2.1 0.4)\nsection b\n| :2 0.4 3.1",
        "",
        "arrangement strum\n  track: guitar\n  notation: chart\n  follows: melody\nsection a strum=>D-D-\n| [Am]\nsection b strum=>D-D-\n| [C]",
        "",
        "arrangement drop\n  track: low\n  follows: melody\nsection a\n| :2 0.1 2.1\nsection b\n| :2 3.1 0.1",
        "",
        "arrangement other\n  track: guitar\nsection a\n| :1 0.6\n| :1 0.6\nform a",
        "",
    ]
    .join("\n");
    parse_work(&text, &opts()).unwrap().work
}

#[test]
fn w4_the_mix_is_the_concatenation_of_the_slices_of_the_form_runs() {
    let work = mix_work();
    let song = |id: &str| arrangement(&work, id).unwrap();
    let mixed = mix(&work, "melody", &[("b", "full")]).unwrap();
    let rev = skeleton_rev(&song("melody"));
    let r = |arr: &str| SongRef {
        song: "case".into(),
        arrangement: Some(arr.into()),
        rev: rev.clone(),
    };
    let run = |doc: SongDoc, at: usize, to: usize, arr: &str| {
        slice(
            &doc,
            Span {
                from: Spot::new(at, 0, 1),
                to: Spot::new(to, 0, 1),
            },
            Some(&r(arr)),
        )
        .unwrap()
    };
    let glued = concat_all(
        &run(song("melody"), 0, 1, "melody"),
        &[
            run(song("full"), 1, 2, "full"),
            run(song("melody"), 2, 3, "melody"),
        ],
    );
    assert_eq!(glued.as_ref(), Ok(&mixed));
    let arrs: Vec<_> = mixed
        .sections
        .iter()
        .map(|s| s.origin.as_ref().unwrap().arrangement.clone().unwrap())
        .collect();
    assert_eq!(arrs, ["melody", "full", "melody"]);
    assert_eq!(mixed.meta.origin, Some(vec![r("melody"), r("full")]));
}

#[test]
fn a_run_from_one_arrangement_is_one_slice_and_no_choice_is_the_base() {
    let work = mix_work();
    let full = arrangement(&work, "full").unwrap();
    assert_eq!(all(&mix(&work, "full", &[]).unwrap()), all(&full));
    let both = mix(&work, "melody", &[("a", "full"), ("b", "full")]).unwrap();
    assert_eq!(both.form, ["a", "b", "a-2"]);
    assert_eq!(all(&both), all(&full));
}

#[test]
fn mix_names_what_does_not_mix() {
    let work = mix_work();
    let err = |base: &str, by: &[(&str, &str)]| {
        let e = mix(&work, base, by).unwrap_err();
        (e.code, e.at.unwrap())
    };
    assert_eq!(
        err("none", &[]),
        (MixErrorCode::UnknownArrangement, "none".into())
    );
    assert_eq!(
        err("melody", &[("c", "full")]),
        (MixErrorCode::UnknownSection, "c".into())
    );
    assert_eq!(
        err("melody", &[("a", "gone")]),
        (MixErrorCode::UnknownArrangement, "gone".into())
    );
    assert_eq!(
        err("melody", &[("a", "other")]),
        (MixErrorCode::Unaligned, "other".into())
    );
    assert_eq!(
        err("melody", &[("a", "strum")]),
        (MixErrorCode::IncompatibleNotation, "strum".into())
    );
    assert_eq!(
        err("melody", &[("a", "drop")]),
        (MixErrorCode::IncompatibleTrack, "drop".into())
    );
    // The pairs are checked in their order.
    assert_eq!(
        err("melody", &[("a", "drop"), ("c", "full")]),
        (MixErrorCode::IncompatibleTrack, "drop".into())
    );
    assert_eq!(MixErrorCode::Unaligned.as_str(), "unaligned");
}

#[test]
fn an_empty_form_mixes_to_the_base_itself() {
    let mut work = mix_work();
    work.arrangements[0].form = Some(vec![]);
    assert_eq!(
        mix(&work, "melody", &[]),
        Ok(arrangement(&work, "melody").unwrap())
    );
}

#[test]
fn a_section_named_like_an_object_property_mixes_from_the_base() {
    // The reference looks the choice up in a plain object: `constructor` finds its prototype's.
    let text = mix_work_text_with_section("constructor");
    let work = parse_work(&text, &opts()).unwrap().work;
    let base = arrangement(&work, "melody").unwrap();
    assert_eq!(all(&mix(&work, "melody", &[]).unwrap()), all(&base));
}

fn mix_work_text_with_section(id: &str) -> String {
    format!(
        "muss 1\n\nmeta\n  id: case\n  title: Case\n  composer: Traditional\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4\n\ntrack guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement melody\n  track: guitar\nsection {id}\n| :2 0.1 2.1\nform {id} {id}\n"
    )
}

// The notes in ticks.

#[test]
fn tab_music_is_form_mark_played_bars_voices_beats_and_a_note_knows_where_it_is_written() {
    let doc = tab(
        "section a\n|: :2 (0.6 2.5){bd} r & :1 x.1{g}\n| :2 5.3{pm} 5.3{t} :|",
        "a a",
    );
    let SongMusic::Tab { notes } = to_music(&doc, None).unwrap() else {
        panic!("tab");
    };
    assert_eq!(duration(&notes), 2 * 4 * 3840);
    let p = perform(&notes, PerformOptions::default()).unwrap();
    let sections: Vec<_> = p
        .sections
        .iter()
        .map(|s| (s.section_id.as_str(), s.start, s.end))
        .collect();
    assert_eq!(sections, [("a", 0, 15360), ("a", 15360, 30720)]);
    let ev: Vec<_> = p.events[..5]
        .iter()
        .map(|e| (e.tick, e.dur, e.value.clone()))
        .collect();
    let at = |bar, voice, beat, note| mussformat::NoteRef {
        section: 0,
        bar,
        voice,
        beat,
        note,
    };
    let n = |string, fret, voice| SongNote {
        string,
        fret,
        voice,
        tie: false,
        dead: false,
        ghost: false,
        accent: false,
        velocity: None,
        effects: vec![],
        brush: None,
        at: at(0, 0, 0, 0),
    };
    assert_eq!(
        ev,
        [
            (
                0,
                1920,
                SongNote {
                    brush: Some(Direction::Down),
                    ..n(0, 0, 0)
                }
            ),
            (
                0,
                1920,
                SongNote {
                    brush: Some(Direction::Down),
                    at: at(0, 0, 0, 1),
                    ..n(1, 2, 0)
                }
            ),
            (
                0,
                3840,
                SongNote {
                    dead: true,
                    ghost: true,
                    at: at(0, 1, 0, 0),
                    ..n(5, 0, 1)
                }
            ),
            (
                3840,
                1920,
                SongNote {
                    effects: vec![TabEffect::PalmMute],
                    at: at(1, 0, 0, 0),
                    ..n(3, 5, 0)
                }
            ),
            (
                5760,
                1920,
                SongNote {
                    tie: true,
                    at: at(1, 0, 1, 0),
                    ..n(3, 5, 0)
                }
            ),
        ]
    );
    assert_eq!(
        p.events.iter().filter(|e| e.value.at.bar == 0).count(),
        2 * 2 * 3
    );
}

#[test]
fn accents_velocities_and_labelled_voices_reach_the_notes() {
    let doc = doc_of(&song_text(
        false,
        "section a\n| :2 0.6{acc} 0.6{vel 96}",
        "a",
    ));
    let t = song_timeline(&doc).unwrap();
    let p = perform(&tab_music(&doc, &t), PerformOptions::default()).unwrap();
    assert!(p.events[0].value.accent);
    assert_eq!(p.events[1].value.velocity, Some(96));
}

#[test]
fn a_bar_without_voices_rests() {
    let doc = sample("house-of-the-rising-sun-chart");
    let t = song_timeline(&doc).unwrap();
    let m = tab_music(&doc, &t);
    assert_eq!(duration(&m), t.ticks);
    assert!(
        perform(&m, PerformOptions::default())
            .unwrap()
            .events
            .is_empty()
    );
}

#[test]
fn chart_chords_hold_to_the_next_mark_across_bar_lines() {
    let doc = chart(
        "section a strum=DDDD\n| [Am] - [C] -\n| - [N.C.]\n| [E]",
        "a",
    );
    let SongMusic::Chart(m) = to_music(&doc, None).unwrap() else {
        panic!("chart");
    };
    let chords: Vec<_> = perform(&m.chords, PerformOptions::default())
        .unwrap()
        .events
        .into_iter()
        .map(|e| {
            (
                e.tick,
                e.dur,
                e.value.chord.map(|c| format!("{:?}", c.root.step)),
                e.value.at.map(|a| (a.bar, a.mark)),
            )
        })
        .collect();
    let s = |x: &str| Some(String::from(x));
    assert_eq!(
        chords,
        [
            (0, 1920, s("A"), Some((0, 0))),
            (1920, 1920, s("C"), Some((0, 1))),
            (3840, 1920, s("C"), Some((0, 1))),
            (5760, 1920, None, Some((1, 0))),
            (7680, 3840, s("E"), Some((2, 0))),
        ]
    );
}

#[test]
fn a_chart_bar_plays_bar_k_mod_n_of_its_strum() {
    let doc = chart(
        "section a strum=D-DU-UDU|DDDD\n|: [Am]\n| [C] :|x3\n| strum=DUDUDUDU [E]",
        "a a",
    );
    let t = song_timeline(&doc).unwrap();
    let m = chart_music(&doc, &t);
    let events = perform(&m.strokes, PerformOptions::default())
        .unwrap()
        .events;
    let per_bar: Vec<usize> = t
        .bars
        .iter()
        .map(|b| {
            events
                .iter()
                .filter(|e| e.tick >= b.start && e.tick < b.start + b.dur)
                .count()
        })
        .collect();
    assert_eq!(per_bar, [8, 4, 8, 4, 8, 4, 8, 8, 4, 8, 4, 8, 4, 8]);
    assert!(chart_bars(&t).iter().all(|b| b.unit == 480));
    assert_eq!(chart_bars(&t).len(), 14);
}

#[test]
fn a_chart_bar_without_a_readable_strum_rests() {
    let mut doc = chart("section a strum=DDDD\n| [Am]\n| [C]", "a");
    doc.sections[0].strum = Some("Q".into());
    let t = song_timeline(&doc).unwrap();
    let bars = chart_bars(&t);
    assert_eq!(bars.len(), 2);
    for b in bars {
        assert_eq!(b.strokes, mussformat::Music::Rest { dur: 3840 });
        assert_eq!(b.unit, 3840);
    }
    let king = song_timeline(&sample("in-the-hall-of-the-mountain-king")).unwrap();
    assert!(
        chart_bars(&king)
            .iter()
            .all(|b| matches!(b.strokes, mussformat::Music::Rest { .. }))
    );
}

#[test]
fn keyboard_music_has_hands_as_voices_pitches_and_rolls() {
    let text = fs::read_to_string(root().join("samples/b-piano-hands.muss")).unwrap();
    let doc = doc_of(&text);
    let t = song_timeline(&doc).unwrap();
    let m = mussformat::keyboard_music(&doc, &t);
    assert_eq!(duration(&m), t.ticks);
    let events = perform(&m, PerformOptions::default()).unwrap().events;
    assert!(!events.is_empty());
    for e in &events {
        assert_eq!(e.value.midi, mussformat::midi(e.value.note.pitch));
        let hand = e.value.hand.as_deref().unwrap();
        assert_eq!(
            Some(e.value.voice),
            doc.track.voices.iter().position(|v| v == hand)
        );
    }
    // A tab song read as keys has no keys.
    let tab_doc = tab("section a\n| :1 0.6", "a");
    let tt = song_timeline(&tab_doc).unwrap();
    let none = perform(
        &mussformat::keyboard_music(&tab_doc, &tt),
        PerformOptions::default(),
    )
    .unwrap();
    assert!(none.events.is_empty());
}

#[test]
fn a_keyboard_roll_marks_every_note_of_the_beat() {
    let text = "muss 1\n\nmeta\n  id: keys\n  title: Keys\n  composer: X\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4\n\ntrack piano\n  family: keyboard\n  instrument: piano-88\n  voices: rh lh\n\narrangement keys\n  track: piano\nsection a\n| rh: :2 (C4 E4 G4){roll} C5 & lh: :1 C3\n\nform a\n";
    let doc = doc_of(text);
    let t = song_timeline(&doc).unwrap();
    let events = perform(
        &mussformat::keyboard_music(&doc, &t),
        PerformOptions::default(),
    )
    .unwrap()
    .events;
    let rolled: Vec<_> = events
        .iter()
        .map(|e| (e.tick, e.value.midi, e.value.roll, e.value.voice))
        .collect();
    assert!(rolled.contains(&(0, 60, true, 0)));
    assert!(rolled.contains(&(0, 67, true, 0)));
    assert!(rolled.contains(&(1920, 72, false, 0)));
    assert!(rolled.contains(&(0, 48, false, 1)));
}

#[test]
fn the_music_of_a_song_without_a_timeline_is_an_error() {
    let mut doc = tab("section a\n| :1 0.6", "a");
    doc.form.push("zz".into());
    assert!(to_music(&doc, None).is_err());
    assert!(slice(&doc, whole(&doc), None).is_err());
}

/// The model is plain data: a serialized span reads back (the corpus spans).
#[cfg(feature = "serde")]
#[test]
fn spans_and_errors_serialize_as_the_reference_shapes_them() {
    let span = VERSE_2_TO_END;
    let json = serde_json::to_string(&span).unwrap();
    assert_eq!(
        json,
        r#"{"from":{"at":2,"bar":0,"pass":1},"to":{"at":5,"bar":0,"pass":1}}"#
    );
    assert_eq!(serde_json::from_str::<Span>(&json).unwrap(), span);
    assert_eq!(
        serde_json::to_string(&ConcatError::IncompatibleTrack).unwrap(),
        r#""incompatible-track""#
    );
    let e = mussformat::MixError {
        code: MixErrorCode::UnknownSection,
        at: Some("c".into()),
    };
    assert_eq!(
        serde_json::to_string(&e).unwrap(),
        r#"{"code":"unknown-section","at":"c"}"#
    );
}

/// Breaks a valid song as a hand-built model might: no bars, no chords, a repeat of no passes, a
/// volta of no pass, a negative beat, a form entry of no section, a duplicate section id.
fn broken(mut doc: SongDoc, how: u8, at: usize) -> SongDoc {
    let n = doc.sections.len();
    let s = &mut doc.sections[at % n];
    match how % 8 {
        0 => s.bars.clear(),
        1 => s.bars.iter_mut().for_each(|b| b.chords.clear()),
        2 => s.bars.iter_mut().for_each(|b| {
            if b.repeat_end.is_some() {
                b.repeat_end = Some(0);
            }
        }),
        3 => {
            if let Some(b) = s.bars.first_mut() {
                b.ending = vec![7];
            }
        }
        4 => s
            .bars
            .iter_mut()
            .flat_map(|b| b.voices.iter_mut().flatten())
            .for_each(|beat| beat.dur = -beat.dur),
        5 => doc.form.push("nowhere".into()),
        6 => {
            let copy = doc.sections[at % n].clone();
            doc.sections.push(copy);
        }
        _ => s.bars.iter_mut().for_each(|b| {
            b.chords.iter_mut().for_each(|c| c.at += 100_000);
        }),
    }
    doc
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Errors are data: any spot, any broken model, no panic.
    #[test]
    fn the_algebra_never_panics(
        doc in song_strategy(),
        how in any::<u8>(),
        at in any::<usize>(),
        spots in any::<[(u8, u8, u8); 2]>(),
        tick in any::<i64>(),
    ) {
        let bad = broken(doc.clone(), how, at);
        let spot = |(a, b, p): (u8, u8, u8)| Spot::new(usize::from(a % 8), usize::from(b % 12), u32::from(p % 4));
        let span = Span { from: spot(spots[0]), to: spot(spots[1]) };
        let r = prop_ref();
        for d in [&doc, &bad] {
            let _ = slice(d, span, Some(&r));
            let _ = slice(d, whole(d), None);
            let _ = to_music(d, None);
            let _ = concat(d, &bad);
            let _ = concat(&bad, d);
            let _ = concat_all(d, &[bad.clone(), doc.clone()]);
            let _ = repeat_song(d, 3);
            if let Ok(t) = song_timeline(d) {
                let _ = chart_bars(&t);
                let _ = chart_music(d, &t);
                let _ = tab_music(d, &t);
                let _ = mussformat::keyboard_music(d, &t);
                let _ = span_of_entries(&t, at % 5, usize::from(spots[0].0 % 5));
                let _ = span_of_bars(d, &t, at % 5, usize::from(spots[0].1 % 9), usize::from(spots[1].1 % 9));
                let _ = spot_index(&t, span.from);
                let _ = spot_at(&t, at % 50);
                if let Ok(piece) = slice(d, whole(d), Some(&r)) {
                    let source = |q: &SongRef| (q.song == r.song).then(|| bad.clone());
                    let _ = origin_of(&piece, tick, source, None);
                    let _ = span_of_origin(&piece, source);
                    let _ = span_of_origin(&broken(piece.clone(), how.wrapping_add(1), at), source);
                }
            }
            let mut work = embed(d);
            work.arrangements.push(mussformat::Arrangement { id: "b".into(), follows: Some(d.arrangement.clone()), ..work.arrangements[0].clone() });
            let ids: Vec<String> = d.sections.iter().map(|s| s.id.clone()).collect();
            let by: Vec<(&str, &str)> = ids.iter().map(|s| (s.as_str(), "b")).collect();
            let _ = mix(&work, &d.arrangement, &by);
        }
    }
}

/// Where the reference fails on a model the reader refuses, the crate answers: a chart cut with no
/// chord before it starts with N.C.; a section of `b` without bars is not stamped.
#[test]
fn models_the_reader_refuses_still_slice_and_concatenate() {
    let mut doc = chart("section a strum=DDDD\n| [Am]\n| [C]", "a");
    doc.sections[0]
        .bars
        .iter_mut()
        .for_each(|b| b.chords.clear());
    let t = song_timeline(&doc).unwrap();
    let piece = slice(&doc, span_of(&t, 1, 2), None).unwrap();
    assert_eq!(
        piece.sections[0].bars[0].chords,
        [ChordMark { at: 0, chord: None }]
    );
    let a = tab("section a\n| :1 0.6", "a");
    let mut b = a.clone();
    b.tempo = 60;
    b.sections[0].bars.clear();
    let ab = concat(&a, &b).unwrap();
    assert!(ab.sections[1].bars.is_empty());
}
