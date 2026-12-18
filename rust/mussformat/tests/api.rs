//! The helpers of the API that producers of `muss` need (release 0.3): the spelling of a tick
//! length, the check of tuplet runs, the key of a MIDI key signature, the inverse of
//! `bar_contexts`, the atoms of any family in ticks and the instrument registry. Unit cases and
//! properties; the differential harness holds them equal to the TypeScript reader.

use std::fs;
use std::path::{Path, PathBuf};

use mussformat::*;
use proptest::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn opts() -> WorkParseOptions<'static> {
    WorkParseOptions::with_families(CORE_FAMILIES)
}

/// Every valid work of the corpus and the samples.
fn works() -> Vec<(String, WorkDoc)> {
    let mut out = Vec::new();
    for dir in ["corpus/valid", "corpus/algebra", "samples"] {
        let mut paths: Vec<PathBuf> = fs::read_dir(root().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                name.ends_with(".muss") && !name.ends_with(".expected.muss")
            })
            .collect();
        paths.sort();
        for p in paths {
            let text = String::from_utf8_lossy(&fs::read(&p).unwrap()).into_owned();
            if let Ok(parsed) = parse_work(&text, &opts()) {
                out.push((p.display().to_string(), parsed.work));
            }
        }
    }
    assert!(out.len() > 40, "the corpus is there");
    out
}

/// Every arrangement of every valid work with a timeline.
fn songs() -> Vec<(String, SongDoc, SongTimeline)> {
    let mut out = Vec::new();
    for (name, work) in works() {
        for a in &work.arrangements {
            if let Some(doc) = arrangement(&work, &a.id) {
                if let Ok(t) = song_timeline(&doc) {
                    out.push((format!("{name} {}", a.id), doc, t));
                }
            }
        }
    }
    out
}

// ---------- spell_ticks, check_tuplet_runs ----------

fn grid(at: Ticks, unit: Ticks) -> SpellGrid {
    SpellGrid { at, unit }
}

fn is_tuplet(t: Ticks) -> bool {
    duration_spelling(t).is_some_and(|s| s.tuplet.is_some())
}

#[test]
fn spells_a_length_in_tied_durations_on_the_grid() {
    let s = |len, at, unit| spell_ticks(len, grid(at, unit));
    assert_eq!(s(0, 0, 0), Some(vec![]));
    assert_eq!(s(960, 0, 0), Some(vec![960]));
    // An allowed length is one piece wherever it starts.
    assert_eq!(s(1440, 480, 960), Some(vec![1440]));
    assert_eq!(s(320, 0, 960), Some(vec![320]));
    // Cut at the beats it crosses.
    assert_eq!(s(2400, 480, 960), Some(vec![480, 960, 960]));
    assert_eq!(s(1200, 480, 960), Some(vec![480, 720]));
    // No grid: the fewest pieces, longest first.
    assert_eq!(s(2400, 480, 0), Some(vec![1920, 480]));
    assert_eq!(s(4800, 0, 0), Some(vec![3840, 960]));
    // On the plain lattice no tuplet appears; off it, tuplets do.
    assert_eq!(s(1020, 0, 0), Some(vec![960, 60]));
    assert_eq!(s(1600, 0, 0), Some(vec![1440, 160]));
    // Two bars of 4/4 cut at the bar line.
    assert_eq!(s(7680, 1920, 3840), Some(vec![1920, 3840, 1920]));
    // Nothing spells a few ticks, and arguments are not negative.
    assert_eq!(s(8, 0, 0), None);
    assert_eq!(s(2, 0, 0), None);
    assert_eq!(s(-1, 0, 0), None);
    assert_eq!(s(960, -1, 0), None);
    assert_eq!(s(960, 0, -1), None);
    assert_eq!(s(SPELL_LIMIT + 60, 0, 0), None);
    assert_eq!(s(Ticks::MAX, 1, 0), None);
    // The whole length is bounded, with a grid too (no piece per beat of a huge length).
    assert_eq!(s(Ticks::MAX / 2, 0, 960), None);
    assert_eq!(s(SPELL_LIMIT + 960, 0, 960), None);
    assert_eq!(s(1000, Ticks::MAX, 0), None);
    assert_eq!(s(SPELL_LIMIT, 0, 0).map(|p| p.len()), Some(37));
}

/// The fewest pieces of allowed durations that add up to `len`, by breadth-first search.
fn fewest_count(len: Ticks, plain: bool) -> Option<usize> {
    let all: Vec<Ticks> = allowed_durations()
        .into_iter()
        .filter(|t| !plain || !is_tuplet(*t))
        .collect();
    let n = usize::try_from(len).unwrap();
    let mut best: Vec<Option<usize>> = vec![None; n + 1];
    best[0] = Some(0);
    for x in 1..=n {
        best[x] = all
            .iter()
            .filter(|&&t| t as usize <= x)
            .filter_map(|&t| best[x - t as usize].map(|c| c + 1))
            .min();
    }
    best[n]
}

#[test]
fn spells_with_the_fewest_pieces() {
    for len in (0..=4000).step_by(20) {
        let got = spell_ticks(len, grid(0, 0));
        let plain = len % 60 == 0;
        if duration_spelling(len).is_some() || len == 0 {
            continue;
        }
        assert_eq!(
            got.as_ref().map(Vec::len),
            fewest_count(len, plain),
            "{len}: {got:?}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn spelled_pieces_are_allowed_add_up_and_keep_to_the_grid(
        len in 0i64..12_000,
        at in 0i64..4000,
        unit in prop::sample::select(vec![0i64, 240, 480, 960, 1440, 1920, 3840]),
    ) {
        let Some(pieces) = spell_ticks(len, grid(at, unit)) else {
            // Only off the plain lattice may a length have no spelling.
            prop_assert!(at % 60 != 0 || len % 60 != 0 || unit % 60 != 0);
            return Ok(());
        };
        prop_assert_eq!(pieces.iter().sum::<Ticks>(), len);
        prop_assert!(pieces.iter().all(|p| duration_spelling(*p).is_some()));
        if pieces.len() > 1 && unit > 0 {
            // No piece crosses a grid line.
            let mut x = at;
            for p in &pieces {
                prop_assert!(x / unit == (x + p - 1) / unit, "{:?}", pieces);
                x += p;
            }
        }
        if pieces.len() > 1 && at % 60 == 0 && len % 60 == 0 && unit % 60 == 0 {
            prop_assert!(pieces.iter().all(|p| !is_tuplet(*p)), "{:?}", pieces);
        }
    }
}

#[test]
fn finds_the_first_tuplet_run_that_is_not_whole() {
    let run = |durs: &[Ticks]| check_tuplet_runs(durs);
    assert_eq!(run(&[]), None);
    assert_eq!(run(&[960, 480, 480]), None);
    assert_eq!(run(&[320, 320, 320]), None);
    assert_eq!(run(&[640, 320]), None);
    assert_eq!(
        run(&[960, 320, 320, 960]),
        Some(IncompleteTuplet { beat: 1, tuplet: 3 })
    );
    // Two runs: the first whole, the second not.
    assert_eq!(
        run(&[320, 320, 320, 480, 192, 192]),
        Some(IncompleteTuplet { beat: 4, tuplet: 5 })
    );
    // A duration without a spelling is no tuplet.
    assert_eq!(run(&[100, 7]), None);
    assert_eq!(tuplet_time(3), Some(2));
    assert_eq!(tuplet_time(4), None);
    assert_eq!(TUPLETS.len(), 5);
    assert_eq!(NOTE_VALUES[0], 1);
}

#[test]
fn the_reader_reports_what_check_tuplet_runs_finds() {
    for (name, doc, _) in songs() {
        for s in &doc.sections {
            for b in &s.bars {
                for voice in &b.voices {
                    let durs: Vec<Ticks> = voice.iter().map(|x| x.dur).collect();
                    assert_eq!(check_tuplet_runs(&durs), None, "{name}");
                }
            }
        }
    }
    let text = "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 120\n  meter: 2/4\n\ntrack g\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement a\n  track: g\nsection s\n| :8/3 0.1 0.1 :4 0.1 :8/3 0.1\nform s\n";
    let issues = parse_work(text, &opts()).unwrap_err();
    assert!(
        issues
            .iter()
            .any(|i| i.code == SongIssueCode::IncompleteTuplet)
    );
}

// ---------- key_from_signature, parse_key, parse_pitch ----------

#[test]
fn a_key_signature_gives_its_key() {
    for sharps in -7..=7i8 {
        for minor in [false, true] {
            let k = key_from_signature(sharps, minor).unwrap();
            assert_eq!(key_signature(k), i64::from(sharps));
            assert_eq!(k.mode == Mode::Minor, minor);
            assert_eq!(parse_key(&print_key(k)), Some(k));
        }
    }
    let name = |s, m| print_key(key_from_signature(s, m).unwrap());
    assert_eq!(name(0, false), "C major");
    assert_eq!(name(0, true), "A minor");
    assert_eq!(name(-3, false), "Eb major");
    assert_eq!(name(3, true), "F# minor");
    assert_eq!(name(-7, false), "Cb major");
    assert_eq!(name(7, true), "A# minor");
    assert_eq!(key_from_signature(8, false), None);
    assert_eq!(key_from_signature(-8, true), None);
    assert_eq!(parse_pitch("Bb-1").map(midi), Some(10));
    assert_eq!(parse_pitch("H4"), None);
    assert_eq!(print_pitch(parse_pitch("F#3").unwrap()), "F#3");
    assert_eq!(print_meter(parse_meter("6/8").unwrap()), "6/8");
}

// ---------- bar_attributes ----------

/// `section` with every bar's context attributes taken off and `attrs` written instead.
fn rewritten(section: &SongSection, attrs: &[BarAttributes]) -> SongSection {
    let mut s = section.clone();
    for (b, a) in s.bars.iter_mut().zip(attrs) {
        // Whatever the bar wrote before, it writes exactly `a` after.
        b.dynamic = Some(Dynamic::Fff);
        b.tempo = Some(33);
        a.apply(b);
    }
    s
}

#[test]
fn bar_attributes_write_back_what_every_bar_of_the_corpus_means() {
    let mut written = 0;
    for (name, doc, _) in songs() {
        for section in &doc.sections {
            let ctx = bar_contexts(&doc, section);
            let start = section_start(&doc, section);
            let attrs: Vec<BarAttributes> = ctx
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let before = if i == 0 { &start } else { &ctx[i - 1] };
                    bar_attributes(Some(before), c).unwrap()
                })
                .collect();
            let again = rewritten(section, &attrs);
            assert_eq!(bar_contexts(&doc, &again), ctx, "{name} {}", section.id);
            written += attrs
                .iter()
                .filter(|a| **a != BarAttributes::default())
                .count();
            // Minimal: a bar writes no more than the source did.
            for (a, b) in attrs.iter().zip(&section.bars) {
                assert!(a.meter.is_none() || b.meter.is_some(), "{name}");
                assert!(a.tempo.is_none() || b.tempo.is_some(), "{name}");
                assert!(a.key.is_none() || b.key.is_some(), "{name}");
                assert!(a.dynamic.is_none() || b.dynamic.is_some(), "{name}");
            }
            // After nothing known: every bar on its own means the same.
            if section.strum.is_none() && section.swing.is_none() {
                let full: Vec<BarAttributes> = ctx
                    .iter()
                    .map(|c| bar_attributes(None, c).unwrap())
                    .collect();
                assert_eq!(
                    bar_contexts(&doc, &rewritten(section, &full)),
                    ctx,
                    "{name}"
                );
            }
        }
    }
    assert!(written > 10, "the corpus changes contexts");
}

fn context() -> impl Strategy<Value = BarContext> {
    (
        prop::sample::select(vec![Meter::new(4, 4), Meter::new(3, 4), Meter::new(6, 8)]),
        prop::sample::select(vec![90u32, 120]),
        prop::option::of(prop::sample::select(vec![
            "D-DU".to_string(),
            "D-D-".into(),
        ])),
        prop::option::of(prop::sample::select(vec![0.5f64, 0.67])),
        -2i8..3,
        prop::sample::select(DYNAMICS.to_vec()),
        prop::sample::select(HAIRPINS.to_vec()),
    )
        .prop_map(
            |(meter, tempo, strum, swing, k, dynamic, hairpin)| BarContext {
                meter,
                tempo,
                strum,
                swing,
                key: (k > -2).then(|| key_from_signature(k, k == 0).unwrap()),
                dynamic,
                hairpin,
                doc_start: 0,
            },
        )
}

/// A song of one section of one bar.
fn tiny_song() -> SongDoc {
    let text = "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 120\n  meter: 4/4\n\ntrack g\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement a\n  track: g\nsection s\n| :1 0.1\nform s\n";
    let work = parse_work(text, &opts()).unwrap().work;
    arrangement(&work, "a").unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn a_bar_with_its_attributes_read_after_the_one_before_means_its_context(
        before in context(),
        ctx in context(),
        prior in context(),
    ) {
        let mut doc = tiny_song();
        doc.meter = before.meter;
        doc.tempo = before.tempo;
        doc.key = before.key;
        let mut lead = SongBar::default();
        BarAttributes {
            strum: before.strum.clone(),
            swing: before.swing,
            dynamic: Some(before.dynamic),
            hairpin: Some(before.hairpin),
            ..BarAttributes::default()
        }
        .apply(&mut lead);
        // The second bar writes some attributes already: `apply` replaces them all.
        let mut second = SongBar::default();
        bar_attributes(None, &prior).unwrap().apply(&mut second);
        let mut section = SongSection { bars: vec![lead, second], ..SongSection::default() };
        let read_before = bar_contexts(&doc, &section)[0].clone();
        match bar_attributes(Some(&read_before), &ctx) {
            Some(a) => {
                a.apply(&mut section.bars[1]);
                let mut got = bar_contexts(&doc, &section)[1].clone();
                got.doc_start = 0;
                prop_assert_eq!(got, ctx);
            }
            None => prop_assert!(
                (ctx.strum.is_none() && read_before.strum.is_some())
                    || (ctx.swing.is_none() && read_before.swing.is_some())
            ),
        }
    }
}

// ---------- atom_music ----------

#[test]
fn atoms_of_every_family_in_ticks() {
    let text = fs::read_to_string(root().join("corpus/valid/drums-seam.muss")).unwrap();
    let work = parse_work(&text, &opts()).unwrap().work;
    let doc = arrangement(&work, "quarters").unwrap();
    let atoms = atom_music(&doc, None).unwrap();
    // 4 passes of 6 hands and 2 feet, then a crash and a kick.
    assert_eq!(atoms.len(), 4 * 8 + 2);
    let pass: Vec<(Ticks, &str, usize)> = atoms
        .iter()
        .take(8)
        .map(|a| (a.onset, a.atom.as_str(), a.voice))
        .collect();
    assert_eq!(
        pass,
        [
            (0, "hh", 0),
            (960, "hh", 0),
            (960, "sn", 0),
            (1920, "hh", 0),
            (2880, "hh", 0),
            (2880, "sn", 0),
            (0, "bd", 1),
            (1920, "bd", 1),
        ]
    );
    assert_eq!(atoms[8].onset, 3840);
    assert!(
        atoms
            .iter()
            .all(|a| a.pitch.is_none() && !a.tie && a.dur == 960)
    );
    let eighths = arrangement(&work, "eighths").unwrap();
    let all = atom_music(&eighths, None).unwrap();
    let accented: Vec<&AtomNote> = all.iter().filter(|a| !a.effects.is_empty()).collect();
    assert!(
        accented
            .iter()
            .all(|a| a.atom == "sn" && a.effects == ["ac"])
    );
    assert_eq!(accented.len(), 8);
}

#[test]
fn atoms_agree_with_the_music_of_their_family() {
    let mut families = std::collections::BTreeSet::new();
    for (name, doc, t) in songs() {
        let atoms = atom_music(&doc, Some(&t)).unwrap();
        families.insert(doc.track.family.clone());
        if doc.notation == SongNotation::Chart {
            assert!(atoms.is_empty(), "{name}");
            continue;
        }
        // As many atoms as notes in the played bars, in play order.
        let count: usize = t
            .bars
            .iter()
            .map(|b| {
                doc.sections[b.section].bars[b.bar]
                    .voices
                    .iter()
                    .flatten()
                    .map(|beat| beat.notes.len())
                    .sum::<usize>()
            })
            .sum();
        assert_eq!(atoms.len(), count, "{name}");
        for a in &atoms {
            // Inside a played bar of its written bar.
            assert!(
                t.bars.iter().any(|b| b.section == a.at.section
                    && b.bar == a.at.bar
                    && a.onset >= b.start
                    && a.onset + a.dur <= b.start + b.dur),
                "{name}"
            );
            let note = &doc.sections[a.at.section].bars[a.at.bar].voices[a.at.voice][a.at.beat]
                .notes[a.at.note];
            match note {
                WorkNote::Key(k) => assert_eq!(a.pitch, Some(key_pitch_of(k) as f64)),
                WorkNote::Tab(n) => assert_eq!(a.pitch, pitch_of(n, &doc.track)),
                WorkNote::Opaque(o) => {
                    assert_eq!((a.atom.as_str(), &a.effects), (o.atom.as_str(), &o.effects))
                }
            }
            assert_eq!(a.tie, note.tie());
        }
    }
    assert!(families.len() >= 4, "{families:?}");
    // A timeline of another song: its bars the song does not have are left out.
    let (_, short, _) = songs()
        .into_iter()
        .find(|(_, d, t)| d.notation == SongNotation::Notes && t.bars.len() == 1)
        .unwrap();
    let (_, long, t) = songs()
        .into_iter()
        .find(|(_, d, t)| d.notation == SongNotation::Notes && t.bars.len() > 4)
        .unwrap();
    let stale = atom_music(&short, Some(&t)).unwrap();
    assert!(!stale.is_empty());
    assert!(stale.iter().all(|a| a.at.section < short.sections.len()));
    assert!(atom_music(&long, Some(&t)).unwrap().len() >= stale.len());
    // Without a timeline there are no atoms.
    let mut broken = songs().remove(0).1;
    broken.form = vec!["nope".into()];
    assert!(atom_music(&broken, None).is_err());
}

// ---------- the instrument registry ----------

fn read_json(path: &str) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(root().join(path)).unwrap()).unwrap()
}

#[test]
fn instruments_json_is_the_table() {
    let json = read_json("spec/instruments.json");
    assert_eq!(json["status"], "non-normative");
    let list = json["instruments"].as_array().unwrap();
    assert_eq!(list.len(), instruments().len());
    for (j, i) in list.iter().zip(instruments()) {
        assert_eq!(j["id"], i.id);
        assert_eq!(j["family"], i.family);
        assert_eq!(j["name"], i.name);
        assert_eq!(j["strings"].as_u64(), i.strings.map(u64::from), "{}", i.id);
        assert_eq!(j["frets"].as_u64(), i.frets.map(u64::from), "{}", i.id);
        let tunings: Vec<(String, String, String)> = i
            .tunings
            .iter()
            .map(|t| {
                let pitches: Vec<String> = t.pitches.iter().map(|p| print_pitch(*p)).collect();
                (t.id.into(), t.name.into(), pitches.join(" "))
            })
            .collect();
        let want: Vec<(String, String, String)> = j["tunings"]
            .as_array()
            .map(|ts| {
                ts.iter()
                    .map(|t| {
                        let s = |k: &str| t[k].as_str().unwrap().to_string();
                        (s("id"), s("name"), s("pitches"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(tunings, want, "{}", i.id);
        let range = i.range.map(|r| r.map(print_pitch).to_vec());
        let want = j["range"]
            .as_array()
            .map(|r| r.iter().map(|p| p.as_str().unwrap().to_string()).collect());
        assert_eq!(range, want, "{}", i.id);
    }
    for id in [
        "guitar-6-std",
        "guitar-7-std",
        "guitar-12-std",
        "bass-4-std",
        "bass-5-std",
        "bass-6-std",
        "ukulele-std",
        "piano-88",
        "piano-61",
    ] {
        assert!(instrument(id).is_some(), "{id}");
    }
    let guitar = instrument("guitar-6-std").unwrap();
    for t in ["drop-d", "eb-std", "d-std", "drop-c", "open-g", "dadgad"] {
        assert!(guitar.tuning(t).is_some(), "{t}");
    }
    assert_eq!(
        instrument("piano-88").unwrap().midi_range(),
        keyboard_range("piano-88")
    );
    assert_eq!(
        keyboard_range("piano-61"),
        None,
        "readers check piano-88 only"
    );
}

#[test]
fn the_crate_carries_the_registries_of_the_specification() {
    for f in [
        "instruments.json",
        "instruments.schema.json",
        "gm-drums.json",
    ] {
        let spec = fs::read(root().join("spec").join(f)).unwrap();
        let copy = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("spec").join(f)).unwrap();
        assert_eq!(
            spec, copy,
            "rust/mussformat/spec/{f}: run node tools/registry/gen.mjs"
        );
    }
}

#[test]
fn every_tuning_of_the_registry_reads_as_a_track_tuning() {
    for i in instruments().iter().filter(|i| i.family == "fretted") {
        for t in i.tunings {
            let pitches: Vec<String> = t.pitches.iter().map(|p| print_pitch(*p)).collect();
            let text = format!(
                "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 120\n  meter: 4/4\n\ntrack g\n  family: fretted\n  instrument: {}\n  tuning: {}\n  frets: {}\n\narrangement a\n  track: g\nsection s\n| :1 0.1\nform s\n",
                i.id,
                pitches.join(" "),
                i.frets.unwrap()
            );
            let work = parse_work(&text, &opts())
                .unwrap_or_else(|e| panic!("{} {}: {e:?}", i.id, t.id))
                .work;
            assert_eq!(work.tracks[0].tuning.len(), i.strings.unwrap() as usize);
        }
    }
}

#[cfg(feature = "midi")]
#[test]
fn gm_drums_json_is_the_table() {
    let json = read_json("spec/gm-drums.json");
    assert_eq!(json["status"], "non-normative");
    let list = json["drums"].as_array().unwrap();
    assert_eq!(list.len(), GM_DRUMS.len());
    for (j, d) in list.iter().zip(GM_DRUMS) {
        assert_eq!(j["key"].as_u64(), Some(u64::from(d.key)));
        assert_eq!(j["atom"], d.atom);
        assert_eq!(j["name"], d.name);
        assert_eq!(gm_drum(d.key), Some(d.atom));
        // A name is an atom any family may write: a slug.
        let text = format!("| :4 {} r r r", d.atom);
        assert!(
            text.len() < 40
                && d.atom
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        );
    }
}
