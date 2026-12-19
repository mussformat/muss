//! MIDI: the corpus of `corpus/midi` (the export of works byte for byte, files read into the model,
//! files refused with their code), the round trip of the writer and the reader, and the reader on
//! any bytes.
//!
//! `MUSS_BLESS_MIDI=1 cargo test --test midi` rewrites the expected files of the corpus from this
//! crate: review the difference before committing it.

use std::fs;
use std::path::{Path, PathBuf};

use mussformat::midi::{Event, EventKind, MidiErrorCode, Smf, SmfLimits, Track, meta};
use mussformat::{
    CORE_FAMILIES, GM_DRUMS, MIDI_ERROR_CODES, MidiExportError, MidiExportOptions, SongDoc,
    WorkParseOptions, arrangement, gm_drum, gm_drum_key, parse_work, read_smf, read_smf_with,
    smf_json, smf_notes, song_to_smf, songs_to_smf, write_smf,
};
use proptest::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn midi_dir() -> PathBuf {
    root().join("corpus/midi")
}

fn bless() -> bool {
    std::env::var_os("MUSS_BLESS_MIDI").is_some()
}

/// The files of a directory with this suffix, sorted by name (the stem without the suffix).
fn stems(dir: &Path, suffix: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(suffix).map(str::to_owned))
        .collect();
    out.sort();
    out
}

/// Compares `got` with the file at `path`, or writes it there when blessing.
fn expect(path: &Path, got: &[u8], failures: &mut Vec<String>) {
    if bless() {
        fs::write(path, got).unwrap();
        return;
    }
    match fs::read(path) {
        Ok(want) if want == got => {}
        Ok(_) => failures.push(format!("{}: differs", path.display())),
        Err(e) => failures.push(format!("{}: {e}", path.display())),
    }
}

fn songs_of(text: &str) -> Vec<SongDoc> {
    let parsed = parse_work(text, &WorkParseOptions::with_families(CORE_FAMILIES))
        .unwrap_or_else(|issues| panic!("{issues:?}"));
    parsed
        .work
        .arrangements
        .iter()
        .map(|a| arrangement(&parsed.work, &a.id).unwrap())
        .collect()
}

/// The works whose arrangements `corpus/midi/export/` holds.
fn export_works() -> Vec<String> {
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(midi_dir().join("export.json")).unwrap()).unwrap();
    manifest["works"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_sample_is_in_the_export_corpus() {
    let works = export_works();
    for sample in stems(&root().join("samples"), ".muss") {
        assert!(
            works.contains(&format!("samples/{sample}.muss")),
            "samples/{sample}.muss"
        );
    }
}

#[test]
fn works_export_as_the_corpus_says() {
    let dir = midi_dir().join("export");
    let mut failures = Vec::new();
    let mut count = 0;
    let mut expected_files = Vec::new();
    for work in export_works() {
        let text = fs::read_to_string(root().join(&work)).unwrap();
        let stem = Path::new(&work).file_stem().unwrap().to_str().unwrap();
        for song in songs_of(&text) {
            count += 1;
            let name = format!("{stem}.{}", song.arrangement);
            let smf = song_to_smf(&song, &MidiExportOptions::default()).unwrap();
            let bytes = write_smf(&smf);
            // The writer's bytes read back to the model, and the model prints as the corpus says.
            assert_eq!(read_smf(&bytes).as_ref(), Ok(&smf), "{name}");
            expect(&dir.join(format!("{name}.mid")), &bytes, &mut failures);
            expected_files.push(format!("{name}.mid"));
        }
    }
    assert!(count >= 30, "{count} arrangements");
    // No stale expected file.
    let mut present: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    present.sort();
    expected_files.sort();
    assert_eq!(present, expected_files);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn files_read_as_the_corpus_says() {
    let dir = midi_dir().join("read");
    let names = stems(&dir, ".mid");
    assert!(names.len() >= 4);
    let mut failures = Vec::new();
    for name in names {
        let bytes = fs::read(dir.join(format!("{name}.mid"))).unwrap();
        match read_smf(&bytes) {
            Ok(smf) => {
                expect(
                    &dir.join(format!("{name}.json")),
                    smf_json(&smf).as_bytes(),
                    &mut failures,
                );
                // The canonical writer may write other bytes; they read to the same model.
                assert_eq!(read_smf(&write_smf(&smf)), Ok(smf), "{name}");
            }
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn invalid_files_are_refused_as_the_corpus_says() {
    let dir = midi_dir().join("invalid");
    let names = stems(&dir, ".mid");
    assert!(names.len() >= 8);
    let mut failures = Vec::new();
    let mut codes = Vec::new();
    for name in names {
        let bytes = fs::read(dir.join(format!("{name}.mid"))).unwrap();
        let got = match read_smf(&bytes) {
            Ok(_) => String::from("ok\n"),
            Err(e) => {
                codes.push(e.code);
                format!("{} {}\n", e.code, e.offset)
            }
        };
        expect(
            &dir.join(format!("{name}.expected")),
            got.as_bytes(),
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    codes.sort();
    codes.dedup();
    // Every code a file can show has a case (`too-large` and `too-many-events` need huge files:
    // they are tested with small limits).
    let all = [
        MidiErrorCode::NotSmf,
        MidiErrorCode::BadHeader,
        MidiErrorCode::BadFormat,
        MidiErrorCode::SmpteDivision,
        MidiErrorCode::BadDivision,
        MidiErrorCode::TrackCount,
        MidiErrorCode::TooManyTracks,
        MidiErrorCode::Truncated,
        MidiErrorCode::BadVlq,
        MidiErrorCode::NoRunningStatus,
        MidiErrorCode::BadStatus,
        MidiErrorCode::BadData,
        MidiErrorCode::BadMeta,
    ];
    for code in all {
        assert!(codes.contains(&code), "no case of {code}");
    }
}

// ---------------------------------------------------------------------------------------------
// The export, case by case.

fn work(body: &str) -> String {
    format!(
        "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 120\n  meter: 4/4\n\n{body}"
    )
}

const GUITAR: &str =
    "track guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\n";

const PIANO: &str = "track piano\n  family: keyboard\n  instrument: piano-88\n  voices: rh lh\n\n";

/// (tick, key, velocity) of every onset.
type Onsets = Vec<(u64, u8, u8)>;

/// (tick, key) of every end of a note.
type Ends = Vec<(u64, u8)>;

/// The notes of the part track.
fn notes(smf: &Smf) -> (Onsets, Ends) {
    let mut on = Vec::new();
    let mut off = Vec::new();
    for e in &smf.tracks[1].events {
        match e.kind {
            EventKind::NoteOn { key, velocity, .. } => on.push((e.tick, key, velocity)),
            EventKind::NoteOff { key, .. } => off.push((e.tick, key)),
            _ => {}
        }
    }
    (on, off)
}

fn export(body: &str) -> Smf {
    let song = &songs_of(&work(body))[0];
    let smf = song_to_smf(song, &MidiExportOptions::default()).unwrap();
    assert_eq!(read_smf(&write_smf(&smf)).as_ref(), Ok(&smf));
    smf
}

#[test]
fn repeats_and_voltas_play_in_order_and_ties_merge() {
    let smf = export(&format!(
        "{GUITAR}arrangement tab\n  track: guitar\nsection a\n|: :2 0.1 0.1{{t}}\n| ending=1 :1 1.1 :|\n| ending=2 :1 3.1\nform a\n"
    ));
    let (on, off) = notes(&smf);
    // Bar 1, the first ending, bar 1, the second ending; the tied half is one note.
    assert_eq!(
        on,
        [(0, 64, 80), (3840, 65, 80), (7680, 64, 80), (11520, 67, 80)]
    );
    assert_eq!(off, [(3840, 64), (7680, 65), (11520, 64), (15360, 67)]);
    assert_eq!(smf.tracks[1].end, 15360);
    assert_eq!(smf.tracks[0].end, 15360);
}

#[test]
fn the_conductor_has_meter_key_tempo_and_markers() {
    let smf = export(&format!(
        "{GUITAR}arrangement tab\n  track: guitar\nsection a \"Verse\"\n| key=A-minor :1 0.1\n| meter=3/4 tempo=90 key=G#-major :2. 0.1\nsection b\n| key=none :1 0.1\nform a b\n"
    ));
    let kinds: Vec<(u64, EventKind)> = smf.tracks[0]
        .events
        .iter()
        .map(|e| (e.tick, e.kind.clone()))
        .collect();
    let text = |meta: u8, s: &str| EventKind::Text {
        meta,
        text: s.as_bytes().to_vec(),
    };
    let ts = |numerator, denominator_power, clocks_per_click| EventKind::TimeSignature {
        numerator,
        denominator_power,
        clocks_per_click,
        thirty_seconds_per_quarter: 8,
    };
    assert_eq!(
        kinds,
        [
            (0, text(meta::TRACK_NAME, "T")),
            (0, ts(4, 2, 24)),
            (
                0,
                EventKind::KeySignature {
                    sharps: 0,
                    minor: true
                }
            ),
            (
                0,
                EventKind::Tempo {
                    micros_per_quarter: 500_000
                }
            ),
            (0, text(meta::MARKER, "Verse")),
            (3840, ts(3, 2, 24)),
            (
                3840,
                EventKind::Tempo {
                    micros_per_quarter: 666_667
                }
            ),
            // Section b starts again from the song's meter; `key=none` after a key: C major.
            (6720, ts(4, 2, 24)),
            (
                6720,
                EventKind::KeySignature {
                    sharps: 0,
                    minor: false
                }
            ),
            (
                6720,
                EventKind::Tempo {
                    micros_per_quarter: 500_000
                }
            ),
            (6720, text(meta::MARKER, "b")),
        ]
    );
}

#[test]
fn dynamics_accents_ghosts_and_velocities() {
    let smf = export(&format!(
        "{GUITAR}arrangement tab\n  track: guitar\nsection a\n| dyn=p :4 0.1 0.1{{acc}} 0.1{{g}} 0.1{{vel 7}}\n| dyn=ff :4 0.1{{x}} 0.1{{nh}} 0.1{{b 1}} r\nform a\n"
    ));
    let (on, off) = notes(&smf);
    assert_eq!(
        on,
        [
            (0, 64, 49),
            (960, 64, 61),
            (1920, 64, 28),
            (2880, 64, 7),
            (3840, 64, 112),
            (4800, 64, 112),
            (5760, 65, 112)
        ]
    );
    // The dead note is short; the harmonic at fret 0 is the open string.
    assert_eq!(off[4], (3840 + 120, 64));
}

#[test]
fn keyboard_hands_staccato_and_ties() {
    let smf = export(&format!(
        "{PIANO}arrangement keys\n  track: piano\nsection a\n| rh: :4 C4{{st}} E4 G4 G4{{t}} & lh: :1 C3\nform a\n"
    ));
    let (on, off) = notes(&smf);
    assert_eq!(
        on,
        [(0, 48, 80), (0, 60, 80), (960, 64, 80), (1920, 67, 80)]
    );
    assert_eq!(off, [(480, 60), (1920, 64), (3840, 48), (3840, 67)]);
    let programs: Vec<&EventKind> = smf.tracks[1]
        .events
        .iter()
        .map(|e| &e.kind)
        .filter(|k| matches!(k, EventKind::ProgramChange { .. }))
        .collect();
    assert_eq!(
        programs,
        [&EventKind::ProgramChange {
            channel: 0,
            program: 0
        }]
    );
}

#[test]
fn a_tie_after_a_shortened_note_continues_it() {
    // Staccato: the chain is one note; its last part is played short.
    let smf = export(&format!(
        "{PIANO}arrangement keys\n  track: piano\nsection a\n| rh: :2 C4{{st}} C4{{t}}\nform a\n"
    ));
    assert_eq!(notes(&smf), (vec![(0, 60, 80)], vec![(3840, 60)]));
    let smf = export(&format!(
        "{PIANO}arrangement keys\n  track: piano\nsection a\n| rh: :4 C4 C4{{t st}} C4{{t}} r\nform a\n"
    ));
    assert_eq!(notes(&smf), (vec![(0, 60, 80)], vec![(2880, 60)]));
    let smf = export(&format!(
        "{PIANO}arrangement keys\n  track: piano\nsection a\n| rh: :2 C4 C4{{t st}}\nform a\n"
    ));
    assert_eq!(notes(&smf), (vec![(0, 60, 80)], vec![(2880, 60)]));
    // A dead note tied: one note, the last part at most a thirty-second.
    let smf = export(&format!(
        "{GUITAR}arrangement tab\n  track: guitar\nsection a\n| :2 0.1{{x}} 0.1{{t}}\nform a\n"
    ));
    assert_eq!(notes(&smf), (vec![(0, 64, 80)], vec![(3840, 64)]));
    let smf = export(&format!(
        "{GUITAR}arrangement tab\n  track: guitar\nsection a\n| :2 0.1 0.1{{t x}}\nform a\n"
    ));
    assert_eq!(notes(&smf), (vec![(0, 64, 80)], vec![(1920 + 120, 64)]));
}

#[test]
fn a_chart_strums_its_chords() {
    let smf = export(&format!(
        "{GUITAR}arrangement chart\n  track: guitar\n  notation: chart\nsection a strum=D-DU\n| [Am] - [C] -\n| [N.C.]\n| strum=x.p- [E]\n| strum=>U:2-a- [D]\nform a\n"
    ));
    let (on, off) = notes(&smf);
    let at = |tick: u64| -> Vec<u8> { on.iter().filter(|n| n.0 == tick).map(|n| n.1).collect() };
    // Am down: every string from the A bass.
    assert_eq!(at(0), [45, 52, 57, 60, 64]);
    // C down on the third step: the chord changed at beat 3.
    assert_eq!(at(1920), [48, 52, 55, 60, 64]);
    // The up stroke: the 4 thinnest.
    assert_eq!(at(2880), [52, 55, 60, 64]);
    // N.C.: silent bar; and Am's strings stopped when the chord changed.
    assert!(at(3840).is_empty() && at(4800).is_empty());
    assert!(off.contains(&(1920, 57)));
    // E: a muted hit (short), a damp, the bass alone.
    assert_eq!(at(7680), [40, 47, 52, 56, 59, 64]);
    assert!(off.contains(&(7680 + 120, 64)));
    assert_eq!(at(9600), [40]);
    // D: an accented up stroke on 2 strings, then the highest string.
    assert_eq!(at(11520), [62, 66]);
    assert_eq!(on.iter().find(|n| n.0 == 11520).unwrap().2, 100);
    assert_eq!(at(13440), [66]);
    // A note rings to the end of the form entry at most.
    assert!(off.iter().all(|o| o.0 <= 15360));
}

#[test]
fn a_chord_change_without_a_stroke_stops_the_strings() {
    let smf = export(&format!(
        "{GUITAR}arrangement chart\n  track: guitar\n  notation: chart\nsection a strum=D---\n| [Am] - [C] -\nform a\n"
    ));
    let (on, off) = notes(&smf);
    assert_eq!(on.len(), 5);
    assert!(off.iter().all(|o| o.0 == 1920), "{off:?}");
}

#[test]
fn a_family_without_notes_exports_the_conductor_and_an_empty_part() {
    let smf = export(
        "track drums\n  family: percussion\n  instrument: drum-kit\n\narrangement beat\n  track: drums\nsection a\n| :4 bd sn bd sn\nform a\n",
    );
    assert_eq!(smf.tracks.len(), 2);
    assert_eq!(
        smf.tracks[1].events,
        [Event {
            tick: 0,
            kind: EventKind::Text {
                meta: meta::TRACK_NAME,
                text: b"beat".to_vec()
            }
        }]
    );
    assert_eq!(smf.tracks[1].end, 3840);
    // Not even with a program given.
    let song = &songs_of(&work(
        "track drums\n  family: percussion\n  instrument: drum-kit\n\narrangement beat\n  track: drums\nsection a\n| :4 bd sn bd sn\nform a\n",
    ))[0];
    let options = MidiExportOptions {
        channel: 9,
        program: Some(5),
    };
    let smf = song_to_smf(song, &options).unwrap();
    assert_eq!(smf.tracks[1].events.len(), 1);
}

#[test]
fn songs_sound_together_on_their_channels() {
    let text = work(&format!(
        "{GUITAR}arrangement a\n  track: guitar\nsection s\n| :1 0.1\nform s\n\narrangement b\n  track: guitar\n  follows: a\nsection s\n| :1 0.2\n"
    ));
    let songs = songs_of(&text);
    let refs: Vec<&SongDoc> = songs.iter().collect();
    let options = MidiExportOptions {
        channel: 8,
        program: Some(30),
    };
    let smf = songs_to_smf(&refs, &options).unwrap();
    assert_eq!(smf.tracks.len(), 3);
    let channels: Vec<Option<u8>> = smf
        .tracks
        .iter()
        .skip(1)
        .map(|t| t.events[1].kind.channel())
        .collect();
    assert_eq!(channels, [Some(8), Some(10)]);
    assert_eq!(
        smf.tracks[2].events[1].kind,
        EventKind::ProgramChange {
            channel: 10,
            program: 30
        }
    );
    assert_eq!(songs_to_smf(&[], &options), Err(MidiExportError::NoSong));
    // A channel each: 15 songs fit (9 skipped), 16 do not; from channel 9, 16 fit.
    let many = |n: usize| -> Vec<&SongDoc> { (0..n).map(|_| &songs[0]).collect() };
    let from = |channel| MidiExportOptions {
        channel,
        program: None,
    };
    assert!(songs_to_smf(&many(15), &from(0)).is_ok());
    assert_eq!(
        songs_to_smf(&many(16), &from(0)),
        Err(MidiExportError::TooManySongs(16))
    );
    let all = songs_to_smf(&many(16), &from(9)).unwrap();
    let mut channels: Vec<u8> = all
        .tracks
        .iter()
        .skip(1)
        .filter_map(|t| t.events[1].kind.channel())
        .collect();
    channels.sort_unstable();
    assert_eq!(channels, (0..16).collect::<Vec<u8>>());
    assert!(songs_to_smf(&many(17), &from(9)).is_err());
}

#[test]
fn a_song_without_a_timeline_does_not_export() {
    let mut song = songs_of(&work(&format!(
        "{GUITAR}arrangement a\n  track: guitar\nsection s\n| :1 0.1\nform s\n"
    )))
    .remove(0);
    song.form.push(String::from("missing"));
    let e = song_to_smf(&song, &MidiExportOptions::default()).unwrap_err();
    assert!(matches!(e, MidiExportError::Timeline(_)));
    assert_eq!(e.to_string(), "no timeline: No section missing");
}

// ---------------------------------------------------------------------------------------------
// The reader and the writer.

fn data(max: usize) -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..max)
}

fn kind() -> impl Strategy<Value = EventKind> {
    let ch = 0u8..16;
    let d = 0u8..128;
    prop_oneof![
        (ch.clone(), d.clone(), d.clone()).prop_map(|(channel, key, velocity)| {
            EventKind::NoteOff {
                channel,
                key,
                velocity,
            }
        }),
        (ch.clone(), d.clone(), d.clone()).prop_map(|(channel, key, velocity)| {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
            }
        }),
        (ch.clone(), d.clone(), d.clone()).prop_map(|(channel, key, pressure)| {
            EventKind::KeyPressure {
                channel,
                key,
                pressure,
            }
        }),
        (ch.clone(), d.clone(), d.clone()).prop_map(|(channel, controller, value)| {
            EventKind::ControlChange {
                channel,
                controller,
                value,
            }
        }),
        (ch.clone(), d.clone())
            .prop_map(|(channel, program)| EventKind::ProgramChange { channel, program }),
        (ch.clone(), d.clone())
            .prop_map(|(channel, pressure)| EventKind::ChannelPressure { channel, pressure }),
        (ch, 0u16..16384).prop_map(|(channel, value)| EventKind::PitchBend { channel, value }),
        (1u32..0x100_0000).prop_map(|micros_per_quarter| EventKind::Tempo { micros_per_quarter }),
        any::<[u8; 4]>().prop_map(|[a, b, c, d]| EventKind::TimeSignature {
            numerator: a,
            denominator_power: b,
            clocks_per_click: c,
            thirty_seconds_per_quarter: d,
        }),
        (-7i8..=7, any::<bool>())
            .prop_map(|(sharps, minor)| EventKind::KeySignature { sharps, minor }),
        (1u8..16, data(40)).prop_map(|(meta, text)| EventKind::Text { meta, text }),
        (
            any::<u8>().prop_filter("untyped", |m| !meta::is_typed(*m)),
            data(40)
        )
            .prop_map(|(meta, data)| EventKind::Meta { meta, data }),
        data(300).prop_map(|data| EventKind::SysEx { data }),
        data(20).prop_map(|data| EventKind::Escape { data }),
    ]
}

fn track() -> impl Strategy<Value = Track> {
    (
        proptest::collection::vec((0u64..70_000, kind()), 0..40),
        0u64..70_000,
    )
        .prop_map(|(events, tail)| {
            let mut tick = 0;
            let events: Vec<Event> = events
                .into_iter()
                .map(|(delta, kind)| {
                    // Mostly small deltas, now and then a long one (a 3-byte quantity).
                    tick += if delta % 7 == 0 { delta } else { delta % 200 };
                    Event { tick, kind }
                })
                .collect();
            Track {
                end: tick + tail,
                events,
            }
        })
}

fn smf() -> impl Strategy<Value = Smf> {
    prop_oneof![
        (1u16..0x8000, track()).prop_map(|(division, t)| Smf {
            format: 0,
            division,
            tracks: vec![t],
        }),
        (
            1u16..=2,
            1u16..0x8000,
            proptest::collection::vec(track(), 0..5)
        )
            .prop_map(|(format, division, tracks)| Smf {
                format,
                division,
                tracks,
            }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn write_then_read_is_the_identity(x in smf()) {
        let bytes = write_smf(&x);
        prop_assert_eq!(read_smf(&bytes), Ok(x.clone()));
        // Canonical: the bytes of the model read back are the same bytes.
        prop_assert_eq!(write_smf(&read_smf(&bytes).unwrap()), bytes);
    }

    #[test]
    fn the_reader_never_panics_on_any_bytes(bytes in data(600)) {
        let _ = read_smf(&bytes);
    }

    #[test]
    fn the_reader_never_panics_on_a_damaged_file(x in smf(), cuts in proptest::collection::vec((any::<usize>(), any::<u8>()), 1..6), len in any::<usize>()) {
        let mut bytes = write_smf(&x);
        for (at, b) in cuts {
            if !bytes.is_empty() {
                let i = at % bytes.len();
                bytes[i] = b;
            }
        }
        if !bytes.is_empty() {
            bytes.truncate(len % (bytes.len() + 1));
        }
        let small = SmfLimits { bytes: 1 << 16, tracks: 3, events: 50 };
        let _ = read_smf(&bytes);
        let _ = read_smf_with(&bytes, &small);
    }
}

/// Any model at all: values out of range, typed meta numbers in `Text` and `Meta`, any format.
fn any_kind() -> impl Strategy<Value = EventKind> {
    prop_oneof![
        kind(),
        (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(channel, key, velocity)| {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
            }
        }),
        (any::<u8>(), any::<u16>())
            .prop_map(|(channel, value)| EventKind::PitchBend { channel, value }),
        any::<u32>().prop_map(|micros_per_quarter| EventKind::Tempo { micros_per_quarter }),
        (any::<i8>(), any::<bool>())
            .prop_map(|(sharps, minor)| EventKind::KeySignature { sharps, minor }),
        (any::<u8>(), data(8)).prop_map(|(meta, text)| EventKind::Text { meta, text }),
        (
            prop::sample::select(vec![0x2Fu8, 0x51, 0x58, 0x59, 0x03, 0x00]),
            data(8)
        )
            .prop_map(|(meta, data)| EventKind::Meta { meta, data }),
    ]
}

fn any_smf() -> impl Strategy<Value = Smf> {
    let track = (
        proptest::collection::vec((any::<u64>(), any_kind()), 0..20),
        any::<u64>(),
    )
        .prop_map(|(events, end)| Track {
            events: events
                .into_iter()
                .map(|(tick, kind)| Event { tick, kind })
                .collect(),
            end,
        });
    (
        any::<u16>(),
        any::<u16>(),
        proptest::collection::vec(track, 0..4),
    )
        .prop_map(|(format, division, tracks)| Smf {
            format,
            division,
            tracks,
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// The writer never writes what the reader refuses, whatever the model.
    #[test]
    fn whatever_is_written_reads(x in any_smf()) {
        let bytes = write_smf(&x);
        let back = read_smf(&bytes);
        prop_assert!(back.is_ok(), "{:?}", back);
        prop_assert_eq!(write_smf(&back.unwrap()), bytes);
    }
}

#[cfg(feature = "serde")]
proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// The JSON of `smf_json` is the serde form of the model, and reads back to the model.
    #[test]
    fn smf_json_is_the_serde_form(x in smf()) {
        let ours: serde_json::Value = serde_json::from_str(&smf_json(&x)).unwrap();
        let theirs = serde_json::to_value(&x).unwrap();
        prop_assert_eq!(&ours, &theirs);
        let back: Smf = serde_json::from_value(ours).unwrap();
        prop_assert_eq!(back, x);
    }
}

// ---------- smf_notes, the drum map, the codes ----------

fn on(tick: u64, channel: u8, key: u8, velocity: u8) -> Event {
    Event {
        tick,
        kind: EventKind::NoteOn {
            channel,
            key,
            velocity,
        },
    }
}

fn off(tick: u64, channel: u8, key: u8) -> Event {
    Event {
        tick,
        kind: EventKind::NoteOff {
            channel,
            key,
            velocity: 64,
        },
    }
}

#[test]
fn notes_pair_first_in_first_out_per_channel_and_key() {
    let track = Track {
        events: vec![
            on(0, 0, 60, 100),
            on(10, 0, 60, 90), // the same key again: a second note
            on(10, 1, 60, 80), // another channel
            off(20, 0, 60),    // ends the first
            on(30, 1, 60, 0),  // velocity 0 ends channel 1
            off(35, 0, 62),    // nothing sounds: ignored
            off(40, 0, 60),    // ends the second
            off(45, 0, 60),    // nothing left: ignored
            on(50, 0, 64, 70), // runs to End of Track
            on(60, 0, 65, 70),
            off(60, 0, 65), // a note of length 0
        ],
        end: 100,
    };
    let other = Track {
        events: vec![on(10, 2, 40, 50), off(20, 2, 40)],
        end: 20,
    };
    let smf = Smf {
        format: 1,
        division: 480,
        tracks: vec![track, other],
    };
    let got: Vec<(usize, u8, u8, u8, u64, u64)> = smf_notes(&smf)
        .iter()
        .map(|n| (n.track, n.channel, n.key, n.velocity, n.start, n.end))
        .collect();
    assert_eq!(
        got,
        [
            (0, 0, 60, 100, 0, 20),
            (0, 0, 60, 90, 10, 40),
            (0, 1, 60, 80, 10, 30),
            (1, 2, 40, 50, 10, 20),
            (0, 0, 64, 70, 50, 100),
            (0, 0, 65, 70, 60, 60),
        ]
    );
    assert!(
        smf_notes(&Smf {
            format: 0,
            division: 96,
            tracks: vec![Track::default()]
        })
        .is_empty()
    );
}

#[test]
fn the_notes_of_an_export_are_the_notes_of_the_song() {
    let smf = export(&format!(
        "{GUITAR}arrangement a\n  track: guitar\nsection s\n|: :4 0.6 2.5 (0.1 0.2) r :|\nform s\n"
    ));
    let notes = smf_notes(&smf);
    let (onsets, ends) = self::notes(&smf);
    assert_eq!(notes.len(), onsets.len());
    assert_eq!(notes.len(), ends.len());
    assert!(notes.iter().all(|n| n.track == 1 && n.end > n.start));
    assert_eq!(notes.first().map(|n| (n.start, n.key)), Some((0, 40)));
}

#[test]
fn the_drum_map_names_every_general_midi_percussion_key() {
    assert_eq!(gm_drum(35), Some("kick-acoustic"));
    assert_eq!(gm_drum(36), Some("kick"));
    assert_eq!(gm_drum(38), Some("snare"));
    assert_eq!(gm_drum(42), Some("hi-hat-closed"));
    assert_eq!(gm_drum(46), Some("hi-hat-open"));
    assert_eq!(gm_drum(49), Some("crash"));
    assert_eq!(gm_drum(51), Some("ride"));
    assert_eq!(gm_drum(81), Some("triangle-open"));
    assert_eq!(gm_drum(34), None);
    assert_eq!(gm_drum(82), None);
    assert_eq!(gm_drum_key("ride-bell"), Some(53));
    assert_eq!(GM_DRUMS.len(), 47);
}

#[test]
fn every_midi_code_has_words_and_the_specification_lists_it() {
    let spec = fs::read_to_string(root().join("spec/muss.md")).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for code in MIDI_ERROR_CODES {
        assert!(spec.contains(&format!("`{}`", code.as_str())), "{code}");
        let words = code.describe();
        assert!(!words.is_empty() && words.is_ascii(), "{code}");
        assert!(seen.insert(words), "{code}: words used twice");
    }
    assert_eq!(
        MidiErrorCode::Truncated.describe(),
        "a chunk or an event runs past the end of its data"
    );
}

/// `kit-atom` of the grammar: lower-case letters and digits, words joined by `-`, a letter first.
fn is_kit_atom(s: &str) -> bool {
    let mut words = s.split('-');
    let first = words.next().unwrap_or("");
    let word = |w: &str| {
        !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    first.bytes().next().is_some_and(|b| b.is_ascii_lowercase()) && word(first) && words.all(word)
}

#[test]
fn every_gm_drum_name_is_a_kit_atom() {
    for d in GM_DRUMS {
        assert!(is_kit_atom(d.atom), "{} is not a kit-atom", d.atom);
    }
    assert!(
        !is_kit_atom("Hi-hat")
            && !is_kit_atom("hi--hat")
            && !is_kit_atom("-hat")
            && !is_kit_atom("1hat")
    );
}
