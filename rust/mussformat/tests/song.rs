//! Behaviour of the reader beyond the corpus: ports of the reference's unit specs (checks, ties,
//! timeline, comments, the family seam, projection and hashes, lexis) and properties (never a panic,
//! print/parse a fixed point on mutated works).

use std::fs;
use std::path::{Path, PathBuf};

use mussformat::song::bar::{BarPrintContext, BarReadContext, parse_bar, print_bar};
use mussformat::song::family::{
    AtomScan, BeatBody, FamilyIssues, NoteRead, RawEffect, SongFamily, atom_end,
};
use mussformat::song::read_lines::{cut, trailing_comment};
use mussformat::song::source::LineFail;
use mussformat::{
    CORE_FAMILIES, DEFAULT_FAMILIES, FormPlace, Meter, OpaqueFamily, OpaqueNote, SongBar, SongBeat,
    SongDoc, SongIssue, SongIssueArgs, SongIssueCode, SongTrack, WORK_LIMITS, WorkDoc, WorkNote,
    WorkParseOptions, WorkPrintOptions, arrangement, bar_at, bar_start, chain_of, check_song,
    embed, parse_work, played_bar_at, print_work, repeat_groups, skeleton_rev, song_timeline,
    to_doc_tick, to_perf_ticks, unroll, with_hashes, work_hashes,
};
use proptest::prelude::*;

// ---------- fixtures ----------

/// A one-arrangement file around `body` (sections and bars as written).
#[derive(Default)]
struct Parts<'a> {
    chart: bool,
    meter: Option<&'a str>,
    meta: Option<&'a str>,
    track: Option<&'a str>,
    body: Option<&'a str>,
    form: Option<&'a str>,
    after: Option<&'a str>,
}

fn song_text(p: Parts<'_>) -> String {
    let arrangement_keys = ["status", "level", "arranger", "review", "name"];
    let meta_lines: Vec<&str> = p.meta.map(|m| m.split('\n').collect()).unwrap_or_default();
    let is_arr = |l: &&str| {
        let word: String = l
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect();
        arrangement_keys.contains(&word.as_str())
    };
    let mut lines: Vec<String> = vec![
        "muss 1".into(),
        "".into(),
        "meta".into(),
        "  id: test-song".into(),
        "  title: Test".into(),
        "  composer: Example Composer".into(),
        "  license: CC0-1.0".into(),
        "  source: unit test".into(),
        "  tempo: 100".into(),
        format!("  meter: {}", p.meter.unwrap_or("4/4")),
    ];
    lines.extend(
        meta_lines
            .iter()
            .filter(|l| !is_arr(l))
            .map(|l| l.to_string()),
    );
    lines.extend([
        "".into(),
        "track guitar".into(),
        "  family: fretted".into(),
        "  instrument: guitar-6-std".into(),
        p.track
            .unwrap_or("  tuning: E2 A2 D3 G3 B3 E4\n  capo: 0\n  frets: 22")
            .into(),
        format!("arrangement {}", if p.chart { "chords" } else { "tab" }),
        "  track: guitar".into(),
    ]);
    if p.chart {
        lines.push("  notation: chart".into());
    }
    lines.extend(
        meta_lines
            .iter()
            .filter(|l| is_arr(l))
            .map(|l| l.to_string()),
    );
    lines.push(
        p.body
            .unwrap_or(if p.chart {
                "section a strum=D-DU-UDU\n| [Am] [C]"
            } else {
                "section a\n| :4 0.6 0.5 0.4 0.3"
            })
            .into(),
    );
    lines.push("".into());
    lines.push(format!("form {}", p.form.unwrap_or("a")));
    if let Some(a) = p.after {
        lines.push(a.into());
    }
    lines.push("".into());
    lines.join("\n")
}

/// A minimal valid file; parts replaced by the cases.
#[derive(Default)]
struct Muss<'a> {
    meta: Option<&'a str>,
    arrangements: Option<&'a str>,
    tail: Option<&'a str>,
}

fn muss_text(p: Muss<'_>) -> String {
    [
        "muss 1",
        "",
        p.meta.unwrap_or(
            "meta\n  id: case\n  title: Case\n  composer: Traditional\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4",
        ),
        "",
        "track guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4",
        "",
        p.arrangements
            .unwrap_or("arrangement tab\n  track: guitar\nsection a\n| :1 0.6\nform a"),
        p.tail.unwrap_or(""),
    ]
    .join("\n")
}

fn default_opts() -> WorkParseOptions<'static> {
    WorkParseOptions::default()
}

fn issues_of(text: &str) -> Vec<SongIssue> {
    match parse_work(text, &default_opts()) {
        Ok(p) => p.warnings,
        Err(i) => i,
    }
}

fn lines_of(text: &str) -> Vec<String> {
    issues_of(text).iter().map(SongIssue::line_text).collect()
}

fn codes_of(text: &str) -> Vec<&'static str> {
    issues_of(text).iter().map(|i| i.code.as_str()).collect()
}

fn bar_codes(bars: &[&str]) -> Vec<&'static str> {
    let body = format!("section a\n{}", bars.join("\n"));
    codes_of(&song_text(Parts {
        body: Some(&body),
        ..Parts::default()
    }))
}

fn read(text: &str) -> WorkDoc {
    match parse_work(text, &default_opts()) {
        Ok(p) => p.work,
        Err(issues) => panic!(
            "{}",
            issues
                .iter()
                .map(SongIssue::line_text)
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

fn doc_of(text: &str) -> SongDoc {
    let w = read(text);
    arrangement(&w, &w.arrangements[0].id).unwrap()
}

fn print(w: &WorkDoc) -> String {
    print_work(w, &WorkPrintOptions::default())
}

fn corpus_valid() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/valid");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.ends_with(".muss") && !n.ends_with(".expected.muss"))
        .map(|n| {
            let bytes = fs::read(dir.join(&n)).unwrap();
            (n, String::from_utf8_lossy(&bytes).into_owned())
        })
        .collect();
    out.sort();
    out
}

const B: &str = ":2 0.6 0.6"; // a full bar of 4/4

// ---------- checkSong ----------

#[test]
fn repeats_and_voltas_one_problem_per_group() {
    let cases: Vec<(Vec<String>, &str)> = vec![
        (
            vec![format!("|: {B}"), format!("|: {B} :|")],
            "nested-repeat",
        ),
        (vec![format!("|: {B}"), format!("| {B}")], "unclosed-repeat"),
        (
            vec![format!("|: {B} :|"), format!("| ending=2 {B}")],
            "ending-outside-repeat",
        ),
        (
            vec![format!("| ending=1 {B}"), format!("| ending=1 {B}")],
            "ending-outside-repeat",
        ),
        (
            vec![
                format!("|: {B}"),
                format!("| ending=1 {B} :|"),
                format!("| ending=2 {B}"),
                format!("| ending=3 {B}"),
            ],
            "ending-layout",
        ),
        (
            vec![
                format!("|: {B}"),
                format!("| ending=1 {B} :|"),
                format!("|: ending=2 {B}"),
            ],
            "ending-layout",
        ),
        (
            vec![
                format!("|: {B}"),
                format!("| ending=1 {B} :|"),
                format!("| ending=2 {B} :|"),
            ],
            "ending-layout",
        ),
        (
            vec![
                format!("|: {B}"),
                format!("| ending=1 {B} :|x3"),
                format!("| ending=2 {B}"),
            ],
            "last-ending-pass",
        ),
        (
            vec![
                format!("|: {B}"),
                format!("| ending=1 {B} :|x3"),
                format!("| ending=3 {B}"),
            ],
            "bad-endings",
        ),
        (
            vec![format!("|: ending=1 {B}"), format!("| {B} :|")],
            "bar-between-endings",
        ),
    ];
    for (bars, code) in cases {
        let bars: Vec<&str> = bars.iter().map(String::as_str).collect();
        assert_eq!(bar_codes(&bars), [code], "{bars:?}");
    }
    let empty: [&str; 0] = [];
    assert_eq!(
        bar_codes(&[
            &format!("| {B} :|"),
            &format!("| {B} :|x3"),
            &format!("| {B}")
        ]),
        empty
    );
}

#[test]
fn ties_in_play_order() {
    assert_eq!(
        bar_codes(&["| :4 5.3 5.3{t} 5.3{t} 5.2{t}"]),
        ["tie-without-origin"]
    );
    assert_eq!(
        bar_codes(&["| :2 5.3 r", "| :1 5.3{t}"]),
        ["tie-without-origin"]
    );
    assert!(bar_codes(&["| :2 5.3 5.3 & :1 0.6", "| :1 0.4 & :1 0.6{t}"]).is_empty());
    assert!(
        bar_codes(&["| :1 0.6 & :1 0.4", "| :1 0.4{t}", "| :1 0.4 & :1 0.4{t}"])
            .contains(&"tie-without-origin")
    );
    assert!(bar_codes(&["| :1 0.1", "|: :4 0.1{t} 0.2 0.3 0.1 :|"]).is_empty());
    let text = song_text(Parts {
        body: Some("section a\n|: :4 0.1{t} 0.2 0.3 0.4 :|x3"),
        ..Parts::default()
    });
    assert_eq!(
        lines_of(&text),
        ["21:7:6 error tie-without-origin fret=0 string=1"]
    );
    // The last ending follows the bar before the repeat sign, not the first ending.
    assert!(bar_codes(&["|: :1 0.1", "| ending=1 :1 0.2 :|", "| ending=2 :1 0.1{t}"]).is_empty());
    assert_eq!(
        bar_codes(&["|: :1 0.1", "| ending=1 :1 0.2 :|", "| ending=2 :1 0.2{t}"]),
        ["tie-without-origin"]
    );
}

#[test]
fn bars_frets_tuplets_and_charts() {
    let none: [&str; 0] = [];
    assert_eq!(
        bar_codes(&["| meter=3/4 :2. 0.6", "| :2. 0.6", "| meter=4/4 :1 0.6"]),
        none
    );
    assert_eq!(
        bar_codes(&["| meter=3/4 :2. 0.6", "| :1 0.6"]),
        ["bad-bar-length"]
    );
    let capo = |c: u32, bar: &str| {
        let track = format!("  tuning: E2 A2 D3 G3 B3 E4\n  capo: {c}\n  frets: 12");
        let body = format!("section a\n{bar}");
        codes_of(&song_text(Parts {
            track: Some(&track),
            body: Some(&body),
            ..Parts::default()
        }))
    };
    assert_eq!(capo(2, "| :1 10.6"), none);
    assert_eq!(capo(2, "| :1 11.6"), ["fret-out-of-range"]);
    assert_eq!(
        bar_codes(&["| :2 12.1{nh} 7.1{nh}", "| :1 6.2{nh}"]),
        ["harmonic-off-node"]
    );
    assert_eq!(
        bar_codes(&["| :8/3 0.6 0.6 0.6 :4/3 0.6 0.6 0.6 :16/3 0.6 0.6 0.6 0.6 0.6 0.6"]),
        none
    );
    assert_eq!(bar_codes(&["| :4/3 0.6 :8/3 0.6 :2 0.6 :4 0.6"]), none);
    assert_eq!(
        bar_codes(&["| :16/5 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 :2 0.6"]),
        none
    );
    assert_eq!(
        bar_codes(&["| :4/3 0.6 0.6 :8/3 0.6 0.6 :4 0.6 :8 0.6 0.6"]),
        none
    );
    let chart = |body: &str| {
        codes_of(&song_text(Parts {
            chart: true,
            body: Some(body),
            ..Parts::default()
        }))
    };
    assert_eq!(
        chart("section a strum=DDDD\n| [A]\n| strum=DDU meter=3/4 [D]\n| [E]"),
        ["against-pendulum"]
    );
    assert_eq!(
        chart("section a\n| [A]\n| strum=DDDD [D]"),
        ["missing-strum"]
    );
    assert_eq!(
        chart("section a\n| meter=7/8 strum=DUDUDUD [A]\n| meter=3/4 [D]"),
        ["bad-strum"]
    );
    assert_eq!(
        chart("section a strum=DUDUDUD\n| meter=3/4 [A]"),
        ["bad-strum"]
    );
    assert_eq!(
        chart("section a strum=DDDD\n| meter=4/4 strum=DDDD [A]"),
        none
    );
    assert_eq!(
        codes_of(&song_text(Parts {
            body: Some("section a strum=DDDD\n| :1 0.6"),
            ..Parts::default()
        })),
        ["strum-in-tab"]
    );
}

#[test]
fn check_song_on_the_model() {
    let d = doc_of(&song_text(Parts {
        body: Some("section a\n| :1 0.6 :|x16\n\nsection b\n| :1 0.6"),
        form: Some("a b"),
        ..Parts::default()
    }));
    let long = SongDoc {
        form: vec!["a".into(); 251],
        ..d.clone()
    };
    let problems: Vec<(SongIssueCode, SongIssueArgs)> = check_song(&long, None)
        .into_iter()
        .map(|p| (p.code, p.args))
        .collect();
    assert_eq!(
        problems,
        [
            (
                SongIssueCode::UnusedSection,
                SongIssueArgs::new().with("section", "b")
            ),
            (
                SongIssueCode::SongTooLong,
                SongIssueArgs::new()
                    .with("bars", 4016usize)
                    .with("limit", 4000usize)
            ),
        ]
    );
    assert_eq!(check_song(&long, None)[1].at.form, Some(FormPlace::Line));
    // A section with a broken repeat counts by its written bars.
    let mut broken = doc_of(&song_text(Parts::default()));
    broken.sections[0].bars[0].repeat_start = true;
    broken.form = vec!["a".into(); 4001];
    let codes: Vec<&str> = check_song(&broken, None)
        .iter()
        .map(|p| p.code.as_str())
        .collect();
    assert_eq!(codes, ["unclosed-repeat", "song-too-long"]);
}

// ---------- timeline ----------

fn bars(flags: &[fn(&mut SongBar)]) -> Vec<SongBar> {
    flags
        .iter()
        .map(|f| {
            let mut b = SongBar::default();
            f(&mut b);
            b
        })
        .collect()
}

fn order(bars: &[SongBar]) -> Vec<String> {
    unroll(bars)
        .iter()
        .map(|s| {
            if s.pass > 1 {
                format!("{}*{}", s.bar, s.pass)
            } else {
                format!("{}", s.bar)
            }
        })
        .collect()
}

#[test]
fn unroll_plays_repeats_voltas_and_the_bars_around_them() {
    assert_eq!(order(&bars(&[|_| {}, |_| {}])), ["0", "1"]);
    assert_eq!(
        order(&bars(&[
            |b| b.repeat_start = true,
            |b| b.repeat_end = Some(3)
        ])),
        ["0", "1", "0*2", "1*2", "0*3", "1*3"]
    );
    // Without `|:` a repeat starts at the section start or after the previous group.
    assert_eq!(
        order(&bars(&[
            |b| b.repeat_end = Some(2),
            |_| {},
            |b| b.repeat_end = Some(2)
        ])),
        ["0", "0*2", "1", "2", "1*2", "2*2"]
    );
    assert_eq!(
        order(&bars(&[
            |_| {},
            |b| b.repeat_start = true,
            |b| b.ending = vec![1, 2],
            |b| {
                b.ending = vec![1, 2];
                b.repeat_end = Some(3);
            },
            |b| b.ending = vec![3],
            |_| {},
        ])),
        ["0", "1", "2", "3", "1*2", "2*2", "3*2", "1*3", "4*3", "5"]
    );
    let groups = repeat_groups(&bars(&[
        |_| {},
        |b| b.repeat_start = true,
        |b| {
            b.ending = vec![1];
            b.repeat_end = Some(2);
        },
        |b| b.ending = vec![2],
    ]));
    assert_eq!(groups.len(), 1);
    assert_eq!(
        (
            groups[0].start,
            groups[0].end,
            groups[0].times,
            groups[0].after
        ),
        (1, 2, 2, 4)
    );
}

#[test]
fn the_positional_rule_a_repeat_comes_back_with_the_context_of_its_place() {
    let doc = doc_of(&song_text(Parts {
        body: Some(
            "section a swing=0.6\n|: :1 0.6\n| tempo=50 meter=2/4 swing=0.5 :2 0.6 :|\n\nsection b\n| :1 0.6",
        ),
        form: Some("a b a"),
        ..Parts::default()
    }));
    let t = song_timeline(&doc).unwrap();
    let got: Vec<(usize, usize, u32, u32, u32, Option<f64>)> = t
        .bars
        .iter()
        .map(|b| (b.section, b.bar, b.pass, b.tempo, b.meter.num, b.swing))
        .collect();
    assert_eq!(
        got,
        [
            (0, 0, 1, 100, 4, Some(0.6)),
            (0, 1, 1, 50, 2, Some(0.5)),
            (0, 0, 2, 100, 4, Some(0.6)),
            (0, 1, 2, 50, 2, Some(0.5)),
            (1, 0, 1, 100, 4, None),
            (0, 0, 1, 100, 4, Some(0.6)),
            (0, 1, 1, 50, 2, Some(0.5)),
            (0, 0, 2, 100, 4, Some(0.6)),
            (0, 1, 2, 50, 2, Some(0.5)),
        ]
    );
    let sections: Vec<(&str, u32, usize, usize, isize)> = t
        .sections
        .iter()
        .map(|s| (s.section_id.as_str(), s.occurrence, s.form, s.first, s.last))
        .collect();
    assert_eq!(
        sections,
        [("a", 1, 0, 0, 3), ("b", 1, 1, 4, 4), ("a", 2, 2, 5, 8)]
    );
    let tempo: Vec<(i64, f64)> = t.tempo.iter().map(|p| (p.tick, p.bpm)).collect();
    assert_eq!(
        tempo,
        [
            (0, 100.0),
            (3840, 50.0),
            (5760, 100.0),
            (9600, 50.0),
            (11520, 100.0),
            (19200, 50.0),
            (21120, 100.0),
            (24960, 50.0)
        ]
    );
    assert_eq!(t.doc_ticks, 3840 + 1920 + 3840);
    let starts: Vec<i64> = t.bars.iter().map(|b| b.doc_start).collect();
    assert_eq!(starts, [0, 3840, 0, 3840, 5760, 0, 3840, 0, 3840]);
}

#[test]
fn the_timeline_of_the_corpus_translates_ticks_both_ways() {
    let mut seen = 0;
    for (name, text) in corpus_valid() {
        let Ok(parsed) = parse_work(&text, &WorkParseOptions::with_families(CORE_FAMILIES)) else {
            panic!("{name}");
        };
        let doc = arrangement(&parsed.work, &parsed.work.arrangements[0].id).unwrap();
        let t = song_timeline(&doc).unwrap();
        for (i, b) in t.bars.iter().enumerate() {
            assert_eq!(to_doc_tick(&t, b.start + 1), b.doc_start + 1, "{name}");
            assert!(to_perf_ticks(&t, b.doc_start + 1).contains(&(b.start + 1)));
            assert_eq!(bar_start(&t.meters, i as u32).unwrap(), b.start);
            assert_eq!(bar_at(&t.meters, b.start as f64).unwrap().bar, i as u32);
            assert_eq!(played_bar_at(&t, b.start + b.dur - 1), i);
        }
        if let Some(last) = t.bars.last() {
            assert_eq!(to_doc_tick(&t, t.ticks), last.doc_start + last.dur);
        }
        seen += 1;
        if name == "in-the-hall-of-the-mountain-king.muss" {
            let written: usize = doc.sections.iter().map(|s| s.bars.len()).sum();
            assert_eq!(
                (written, t.bars.len(), t.tempo.len(), t.meters.len()),
                (18, 21, 10, 2)
            );
        }
        if name.starts_with("house-of-the-rising-sun") {
            let written: usize = doc.sections.iter().map(|s| s.bars.len()).sum();
            assert_eq!(
                (written, t.bars.len(), t.tempo.len(), t.meters.len()),
                (22, 58, 1, 1)
            );
            let ids: Vec<String> = t
                .sections
                .iter()
                .map(|s| format!("{}#{}", s.section_id, s.occurrence))
                .collect();
            assert_eq!(ids.join(" "), "intro#1 verse#1 verse#2 verse#3 outro#1");
        }
    }
    assert!(seen > 20);
}

#[test]
fn an_empty_song_has_a_timeline_of_nothing_an_unknown_form_entry_is_an_error() {
    let doc = doc_of(&song_text(Parts::default()));
    let empty = SongDoc {
        sections: vec![],
        form: vec![],
        ..doc.clone()
    };
    let t = song_timeline(&empty).unwrap();
    assert!(t.bars.is_empty() && t.sections.is_empty());
    assert_eq!((t.ticks, t.doc_ticks), (0, 0));
    assert_eq!(t.tempo.len(), 1);
    assert_eq!(t.tempo[0].bpm, f64::from(doc.tempo));
    assert_eq!(t.meters.len(), 1);
    assert_eq!(to_doc_tick(&t, 0), 0);
    assert!(to_perf_ticks(&t, 0).is_empty());
    let unknown = SongDoc {
        form: vec!["nope".into()],
        ..doc
    };
    assert!(song_timeline(&unknown).is_err());
}

// ---------- comments ----------

#[test]
fn comments_are_kept_by_address_and_printed_back_in_place() {
    let plain = muss_text(Muss::default());
    let commented = plain
        .replace("meta\n", "# about the work\nmeta\n")
        .replace("\n| :1 0.6", "\n# the first bar\n| :1 0.6 # open low E")
        + "\n# the end\n";
    let w = read(&commented);
    assert_eq!(w.comments.get("meta").unwrap().before, ["# about the work"]);
    assert_eq!(w.comments.get("eof").unwrap().before, ["# the end"]);
    let printed = print(&w);
    assert!(printed.contains("# the first bar\n| :1 0.6 # open low E"));
    assert_eq!(read(&printed), w);
    assert_eq!(print(&read(&printed)), printed);
    // Not music: the hashes and the skeleton do not see them.
    let a = read(&plain);
    assert_eq!(
        work_hashes(&w, DEFAULT_FAMILIES),
        work_hashes(&a, DEFAULT_FAMILIES)
    );
    let id = &a.arrangements[0].id;
    assert_eq!(
        skeleton_rev(&arrangement(&w, id).unwrap()),
        skeleton_rev(&arrangement(&a, id).unwrap())
    );
}

#[test]
fn trailing_comments_follow_a_blank_outside_quotes() {
    assert_eq!(trailing_comment("| :1 0.6 # x", 0, 12, true), Some("# x"));
    assert_eq!(trailing_comment("[F#] :1 0.6", 0, 11, true), None);
    assert_eq!(
        trailing_comment("a \"b # c\" # d", 0, 13, true),
        Some("# d")
    );
    assert_eq!(
        trailing_comment("a \"b \\\" # c\" # d", 0, 16, true),
        Some("# d")
    );
    assert_eq!(trailing_comment("# only", 0, 6, true), None);
    assert_eq!(cut("a  # d", 6, Some("# d")), 1);
    assert_eq!(cut("a", 1, None), 1);
    assert_eq!(
        trailing_comment("| x-note=\"a # b\" :1 0.6", 0, 24, false),
        Some("# b\" :1 0.6")
    );
}

#[test]
fn comments_before_lyric_lines_gather_and_a_skipped_key_keeps_its_comment() {
    let lyrics = muss_text(Muss::default()).replace(
        "\narrangement tab",
        "\nlyrics main\n  lang: en\n  license: CC0-1.0\n  source: own\n\narrangement tab",
    );
    let text = lyrics
        .replace(
            "| :1 0.6",
            "| :2 0.6 0.5\n# first\n\" la la\n# second\n\"2 lo lo",
        )
        .replace(
            "  track: guitar\n",
            "  track: guitar\n  # plain tab\n  notation: notes\n",
        );
    let printed = print(&read(&text));
    assert!(
        printed.contains("# first\n# second\n\" la la\n\"2 lo lo"),
        "{printed}"
    );
    assert!(
        printed.contains("  track: guitar\n# plain tab\nsection"),
        "{printed}"
    );
    assert_eq!(print(&read(&printed)), printed);
}

// ---------- the family seam ----------

fn opaque_ctx<'a>(family: &'a dyn SongFamily, track: &'a SongTrack) -> BarReadContext<'a> {
    BarReadContext {
        line: 1,
        meter: Meter::new(4, 4),
        family,
        track,
        voices: None,
    }
}

fn opaque(atom: &str, effects: &[&str]) -> WorkNote {
    WorkNote::Opaque(OpaqueNote {
        atom: atom.into(),
        effects: effects.iter().map(|e| e.to_string()).collect(),
    })
}

#[test]
fn where_an_atom_ends() {
    for (text, end) in [
        ("hh rest", 2),
        ("F#4{t}", 3),
        ("sn)", 2),
        ("a=b", 1),
        ("rh:", 2),
        ("x&", 1),
        ("", 0),
    ] {
        assert_eq!(atom_end(text, 0), end, "{text}");
    }
}

#[test]
fn an_opaque_family_keeps_atoms_and_techniques_as_text() {
    let drums = OpaqueFamily::new("percussion");
    let track = SongTrack::default();
    let ctx = opaque_ctx(&drums, &track);
    let line = "| :8 hh (hh sn){x-acme-flam 2 roll} hh hh{ac} :2 wobble{x-acme-glide 3 ac}";
    let mut issues = Vec::new();
    let bar = parse_bar(line, &ctx, &mut issues).unwrap().bar;
    assert!(issues.is_empty());
    let mut group = SongBeat::new(480, vec![opaque("hh", &[]), opaque("sn", &[])]);
    group.effects = vec!["x-acme-flam 2".into(), "roll".into()];
    assert_eq!(
        bar.voices[0],
        [
            SongBeat::new(480, vec![opaque("hh", &[])]),
            group,
            SongBeat::new(480, vec![opaque("hh", &[])]),
            SongBeat::new(480, vec![opaque("hh", &["ac"])]),
            SongBeat::new(1920, vec![opaque("wobble", &["x-acme-glide 3", "ac"])]),
        ]
    );
    let pctx = BarPrintContext {
        family: &drums,
        track: &track,
    };
    assert_eq!(print_bar(&bar, &pctx, Meter::new(4, 4)), line);

    assert!(!drums.starts_note("cue=up", 0));
    assert!(!drums.starts_note("rh: C4", 0));
    assert!(!drums.starts_note("#x", 0));
    assert!(!drums.starts_note(" ", 0));

    // `r` alone is the rest; an atom that starts with `r` is an atom.
    let mut issues = Vec::new();
    let bar = parse_bar("| :4 ride r rock rh", &ctx, &mut issues)
        .unwrap()
        .bar;
    assert!(issues.is_empty());
    assert_eq!(
        bar.voices[0],
        [
            SongBeat::new(960, vec![opaque("ride", &[])]),
            SongBeat::new(960, vec![]),
            SongBeat::new(960, vec![opaque("rock", &[])]),
            SongBeat::new(960, vec![opaque("rh", &[])]),
        ]
    );

    // An extension attribute is kept silently, another is warned.
    let mut issues = Vec::new();
    let bar = parse_bar("| x-acme-cue=go cue=up :1 hh", &ctx, &mut issues)
        .unwrap()
        .bar;
    assert_eq!(bar.extra.get("x-acme-cue").map(String::as_str), Some("go"));
    assert_eq!(bar.extra.get("cue").map(String::as_str), Some("up"));
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    assert_eq!(codes, ["unknown-attribute"]);
}

/// A family module of a host: atoms are one lower-case letter; `!` techniques are its own.
struct Bells;

impl SongFamily for Bells {
    fn id(&self) -> &str {
        "x-acme-bells"
    }
    fn track_keys(&self) -> &[&str] {
        &["bells"]
    }
    fn starts_note(&self, text: &str, at: usize) -> bool {
        text.as_bytes()
            .get(at)
            .is_some_and(|c| (b'a'..=b'g').contains(c))
    }
    fn note(
        &self,
        scan: &AtomScan<'_>,
        _track: &SongTrack,
        io: &mut FamilyIssues<'_>,
    ) -> Result<NoteRead, LineFail> {
        if scan.end != scan.at + 1 {
            return Err(io.fail(
                SongIssueCode::BadNote,
                scan.at,
                scan.end,
                SongIssueArgs::new(),
                None,
            ));
        }
        for f in &scan.effects {
            io.warn(
                SongIssueCode::UnknownEffect,
                f.at,
                f.end,
                SongIssueArgs::new().with("effect", f.key.as_str()),
                None,
            );
        }
        Ok(NoteRead {
            note: opaque(&scan.text[scan.at..scan.end], &[]),
            beat_effects: Vec::new(),
        })
    }
    fn is_beat_effect(&self, _key: &str) -> bool {
        false
    }
    fn beat(
        &self,
        notes: Vec<WorkNote>,
        _effects: &[RawEffect],
        _span: (usize, usize),
        _track: &SongTrack,
        _io: &mut FamilyIssues<'_>,
    ) -> Result<BeatBody, LineFail> {
        Ok(BeatBody {
            notes,
            ..BeatBody::default()
        })
    }
    fn print_note(&self, note: &WorkNote, _track: &SongTrack, _beat_effects: &[String]) -> String {
        match note {
            WorkNote::Opaque(n) => n.atom.clone(),
            _ => String::new(),
        }
    }
    fn print_beat_effects(&self, _beat: &SongBeat) -> Vec<String> {
        Vec::new()
    }
}

static BELLS: Bells = Bells;

#[test]
fn a_host_registers_its_own_family_module() {
    let text = muss_text(Muss::default())
        .replace("track guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4", "track bells\n  family: x-acme-bells\n  instrument: x-acme-tubular\n  bells: 8\n  odd: 1")
        .replace("  track: guitar\nsection a\n| :1 0.6", "  track: bells\nsection a\n| :4 a b (c d) g{zz}");
    // Without the module: opaque, its keys its own.
    let opaque_lines: Vec<String> = lines_of(&text);
    assert_eq!(
        opaque_lines,
        ["13:11:12 warning opaque-family family=x-acme-bells"]
    );
    // With it: its keys are known, others are warned; its atoms are read by it.
    let families: [&dyn SongFamily; 2] = [&BELLS, CORE_FAMILIES[0]];
    let opts = WorkParseOptions::with_families(&families);
    let parsed = parse_work(&text, &opts).unwrap();
    let lines: Vec<String> = parsed.warnings.iter().map(SongIssue::line_text).collect();
    assert_eq!(
        lines,
        [
            "16:3:3 warning unknown-track-key key=odd",
            "21:18:2 warning unknown-effect effect=zz"
        ]
    );
    let bad = text.replace("g{zz}", "gg");
    let issues = parse_work(&bad, &opts).unwrap_err();
    let lines: Vec<String> = issues.iter().map(SongIssue::line_text).collect();
    assert_eq!(
        lines,
        [
            "16:3:3 warning unknown-track-key key=odd",
            "21:16:2 error bad-note"
        ]
    );
    let printed = print_work(
        &parsed.work,
        &WorkPrintOptions {
            hashes: true,
            families: &families,
        },
    );
    assert!(printed.contains("| :4 a b (c d) g\n"), "{printed}");
}

// ---------- work and arrangement ----------

#[test]
fn w1_w2_w3_on_the_corpus() {
    let all = WorkParseOptions::with_families(CORE_FAMILIES);
    let print_all = WorkPrintOptions {
        hashes: true,
        families: CORE_FAMILIES,
    };
    for (name, text) in corpus_valid() {
        let work = parse_work(&text, &all).unwrap().work;
        for a in &work.arrangements {
            let song = arrangement(&work, &a.id).unwrap();
            // W1: an arrangement embedded and projected back is itself.
            assert_eq!(
                arrangement(&embed(&song), &a.id).as_ref(),
                Some(&song),
                "{name}"
            );
            // W2: the embedded song prints as a file that reads back to the same work.
            let again = parse_work(&print_work(&embed(&song), &print_all), &all);
            assert_eq!(
                again.map(|p| p.work).ok(),
                Some(embed(&song)),
                "{name} {}",
                a.id
            );
            // W3: a follower has the rev of its leader.
            if let Some(lead) = &a.follows {
                assert_eq!(
                    skeleton_rev(&song),
                    skeleton_rev(&arrangement(&work, lead).unwrap()),
                    "{name}"
                );
            }
        }
        // A stamped work reads back to itself; a changed note breaks its hash.
        let stamped = with_hashes(&work, CORE_FAMILIES);
        let printed = print_work(&stamped, &print_all);
        let r = parse_work(&printed, &all).unwrap();
        assert_eq!(r.work, stamped, "{name}");
        assert!(
            stamped
                .end
                .as_ref()
                .unwrap()
                .hash
                .as_ref()
                .unwrap()
                .starts_with("sha256-")
        );
    }
}

#[test]
fn w5_a_skipped_section_of_a_follower_is_the_section_of_its_leader() {
    let text = muss_text(Muss {
        arrangements: Some(
            "arrangement tab\n  track: guitar\nsection a \"A\" role=verse swing=0.6\n| :1 0.6\nsection b\n| :1 0.5\nform a b a\n\narrangement more\n  track: guitar\n  follows: tab\n  key: E minor\n  status: draft\nsection b ring origin=s~tab@1:v#1/0 x=1\n| :2 0.5 0.4",
        ),
        ..Muss::default()
    });
    let w = read(&text);
    let lead = arrangement(&w, "tab").unwrap();
    let more = arrangement(&w, "more").unwrap();
    assert_eq!(more.sections[0], lead.sections[0]);
    assert!(more.sections[1].ring);
    assert_eq!(
        more.sections[1].extra.get("x").map(String::as_str),
        Some("1")
    );
    assert_eq!(more.meta.status, Some(mussformat::SongStatus::Draft));
    assert_eq!(arrangement(&embed(&more), "more"), Some(more.clone()));
    assert_eq!(more.form, ["a", "b", "a"]);
    assert_eq!(more.key.map(|k| k.mode.as_str()), Some("minor"));
    let chain: Vec<&str> = chain_of(&w, "more").iter().map(|a| a.id.as_str()).collect();
    assert_eq!(chain, ["more", "tab"]);
    assert!(arrangement(&w, "none").is_none());
    assert!(chain_of(&w, "none").is_empty());
}

#[test]
fn the_rev_ignores_notes_key_and_notation_and_changes_with_the_frame() {
    let (_, text) = corpus_valid()
        .into_iter()
        .find(|(n, _)| n == "guitar-levels-and-chords.muss")
        .unwrap();
    let work = read(&text);
    let melody = arrangement(&work, "melody").unwrap();
    let strum = arrangement(&work, "strum").unwrap();
    assert_eq!(strum.notation, mussformat::SongNotation::Chart);
    assert_eq!(skeleton_rev(&strum), skeleton_rev(&melody));
    let mut repeated = melody.clone();
    repeated.sections[0].bars[0].repeat_start = true;
    assert_ne!(skeleton_rev(&repeated), skeleton_rev(&melody));
    let rev = skeleton_rev(&melody);
    assert!(rev.len() == 16 && rev.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn prints_the_reserved_signature_block_and_the_meta_of_a_converted_file() {
    let hash = format!("  source-hash: sha256-{}", "a".repeat(64));
    let meta = [
        "meta",
        "  id: case",
        "  title: Case",
        "  title-en-us: A Case",
        "  title-en-gb: The Case",
        "  artist: Somebody",
        "  license: CC0-1.0",
        "  source: own",
        "  tempo: 100",
        "  meter: 4/4",
        "  key: D major",
        "  origin: other~tab@1a2b",
        "  source-license: CC-BY-4.0",
        &hash,
    ]
    .join("\n");
    let text = muss_text(Muss {
        meta: Some(&meta),
        tail: Some("\nsignature ml-dsa-65\n  value: AAAA\n  key: publisher"),
        ..Muss::default()
    });
    let r = parse_work(&text, &default_opts()).unwrap();
    let codes: Vec<&str> = r.warnings.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes, ["unsupported-signature"]);
    let printed = print(&r.work);
    assert!(printed.contains(
        "  title: Case\n  title-en-gb: The Case\n  title-en-us: A Case\n  artist: Somebody\n"
    ));
    assert!(printed.contains("  origin: other~tab@1a2b\n"));
    assert!(printed.ends_with("signature ml-dsa-65\n  key: publisher\n  value: AAAA\n"));
    let song = arrangement(&r.work, "tab").unwrap();
    assert_eq!(arrangement(&embed(&song), "tab"), Some(song));
}

// ---------- lexis ----------

#[test]
fn the_header_line_accepts_blanks_a_bom_and_crlf() {
    let text = song_text(Parts::default())
        .replace("muss 1", "\u{feff}muss 1 \t")
        .replace('\n', "\r\n");
    assert!(parse_work(&text, &default_opts()).is_ok());
}

#[test]
fn counts_the_size_in_utf8_bytes() {
    let filler = format!("# {}\n", "é".repeat(1900)); // 3 802 bytes, 1 902 code points
    let lines = WORK_LIMITS.bytes.div_ceil(3802);
    let text = song_text(Parts::default()) + &filler.repeat(lines);
    assert_eq!(codes_of(&text), ["too-large"]);
    assert!(
        parse_work(
            &(song_text(Parts::default()) + &filler.repeat(lines - 2)),
            &default_opts()
        )
        .is_ok()
    );
    let emoji = song_text(Parts::default()) + &format!("# {}\n", "😀".repeat(1000)).repeat(140);
    assert_eq!(codes_of(&emoji), ["too-large"]);
}

#[test]
fn counts_line_length_in_code_points() {
    let ok = format!("# {}", "😀".repeat(1998));
    assert!(
        parse_work(
            &song_text(Parts {
                after: Some(&ok),
                ..Parts::default()
            }),
            &default_opts()
        )
        .is_ok()
    );
    let long = format!("# {}", "😀".repeat(1999));
    assert_eq!(
        lines_of(&song_text(Parts {
            after: Some(&long),
            ..Parts::default()
        })),
        ["24:1:1 error line-too-long length=2001 limit=2000"]
    );
}

#[test]
fn reports_every_control_character_and_reads_on() {
    let text = song_text(Parts {
        meta: Some("  album: a\u{1}b\u{7f}c"),
        ..Parts::default()
    });
    assert_eq!(
        lines_of(&text),
        [
            "11:3:5 warning unknown-meta key=album",
            "11:11:1 error control-char code=U+0001",
            "11:13:1 error control-char code=U+007F",
        ]
    );
    assert_eq!(
        codes_of(&song_text(Parts::default()).replace("form a", "form a\r#")),
        ["control-char"]
    );
}

#[test]
fn sorts_issues_by_line_column_and_code_columns_count_code_points() {
    let text = song_text(Parts {
        track: Some("  tuning: E2 😀 H2 D3 G3 B3 E4"),
        ..Parts::default()
    });
    assert_eq!(
        lines_of(&text),
        ["15:14:1 error bad-pitch", "15:16:2 error bad-pitch"]
    );
    let r = parse_work(
        &song_text(Parts {
            meta: Some("  zeta: 1\n  alpha: 2"),
            ..Parts::default()
        }),
        &default_opts(),
    )
    .unwrap();
    let keys: Vec<String> = r
        .warnings
        .iter()
        .map(|i| i.args.get("key").unwrap().to_string())
        .collect();
    assert_eq!(keys, ["zeta", "alpha"]);
}

#[test]
fn nfc_is_checked_and_the_text_is_read_in_nfc() {
    let text = song_text(Parts::default()).replace("  title: Test", "  title: Cafe\u{301}");
    let r = parse_work(&text, &default_opts()).unwrap();
    let lines: Vec<String> = r.warnings.iter().map(SongIssue::line_text).collect();
    assert_eq!(lines, ["5:1:14 warning not-nfc"]);
    assert_eq!(r.work.meta.title, "Caf\u{e9}");
    // A host normalizer wins over the crate's own.
    let identity = |s: &str| s.to_string();
    let opts = WorkParseOptions {
        normalize: Some(&identity),
        ..WorkParseOptions::default()
    };
    let r = parse_work(&text, &opts).unwrap();
    assert!(r.warnings.is_empty());
    assert_eq!(r.work.meta.title, "Cafe\u{301}");
}

// ---------- properties ----------

fn seeds() -> Vec<String> {
    let mut texts: Vec<String> = corpus_valid().into_iter().map(|(_, t)| t).collect();
    texts.push(song_text(Parts::default()));
    texts.push(song_text(Parts {
        chart: true,
        ..Parts::default()
    }));
    texts
}

const ALPHABET: &[&str] = &[
    "|", ":", "[", "]", "{", "}", "(", ")", "&", "#", "-", "=", ".", "x", " ", "r", "0", "1", "9",
    "/", "\n", "\t", "\"", "\\", "a", "b", "A", "Z", "😀", "é", "e\u{301}", "\r", "\u{7}", ",",
    "section", ":8/3", "{h}", "[Am]", "ending=1", ":|", "|:", "rh:", "\" la", "  key: v",
    "\u{feff}",
];

#[derive(Debug, Clone)]
enum Edit {
    Delete(usize, usize),
    Insert(usize, usize),
    Replace(usize, usize),
    DuplicateLine(usize, usize),
    DeleteLine(usize),
}

fn edit_strategy() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (any::<usize>(), 1usize..4).prop_map(|(a, n)| Edit::Delete(a, n)),
        (any::<usize>(), any::<usize>()).prop_map(|(a, c)| Edit::Insert(a, c)),
        (any::<usize>(), any::<usize>()).prop_map(|(a, c)| Edit::Replace(a, c)),
        (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Edit::DuplicateLine(a, b)),
        any::<usize>().prop_map(Edit::DeleteLine),
    ]
}

fn boundary(text: &str, at: usize) -> usize {
    let mut k = at % (text.len() + 1);
    while !text.is_char_boundary(k) {
        k -= 1;
    }
    k
}

fn apply(text: &str, e: &Edit) -> String {
    match *e {
        Edit::Delete(a, n) => {
            let s = boundary(text, a);
            let mut end = s;
            for c in text[s..].chars().take(n) {
                end += c.len_utf8();
            }
            format!("{}{}", &text[..s], &text[end..])
        }
        Edit::Insert(a, c) => {
            let s = boundary(text, a);
            format!(
                "{}{}{}",
                &text[..s],
                ALPHABET[c % ALPHABET.len()],
                &text[s..]
            )
        }
        Edit::Replace(a, c) => {
            let s = boundary(text, a);
            let end = text[s..].chars().next().map_or(s, |ch| s + ch.len_utf8());
            format!(
                "{}{}{}",
                &text[..s],
                ALPHABET[c % ALPHABET.len()],
                &text[end..]
            )
        }
        Edit::DuplicateLine(a, b) => {
            let mut lines: Vec<&str> = text.split('\n').collect();
            let line = lines[b % lines.len()];
            let at = a % lines.len();
            lines.insert(at, line);
            lines.join("\n")
        }
        Edit::DeleteLine(a) => {
            let mut lines: Vec<&str> = text.split('\n').collect();
            let at = a % lines.len();
            lines.remove(at);
            lines.join("\n")
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 600, ..ProptestConfig::default() })]

    /// Never a panic, every place in range; and W6 on every mutant that reads: parse ∘ print is the
    /// identity on works and print is a fixed point.
    #[test]
    fn mutated_works_never_panic_and_print_as_a_fixed_point(
        seed in any::<usize>(),
        edits in proptest::collection::vec(edit_strategy(), 1..4),
    ) {
        let texts = seeds();
        let mut text = texts[seed % texts.len()].clone();
        for e in &edits {
            text = apply(&text, e);
        }
        let all = WorkParseOptions::with_families(CORE_FAMILIES);
        let print_all = WorkPrintOptions { hashes: true, families: CORE_FAMILIES };
        match parse_work(&text, &all) {
            Err(issues) => {
                prop_assert!(!issues.is_empty());
                for i in &issues {
                    prop_assert!(i.line >= 1 && i.col >= 1 && i.length >= 1);
                }
            }
            Ok(p) => {
                let printed = print_work(&p.work, &print_all);
                let again = parse_work(&printed, &all);
                prop_assert!(again.is_ok(), "{}\n{:?}", printed, again.err());
                let again = again.unwrap();
                prop_assert_eq!(&again.work, &p.work);
                prop_assert_eq!(print_work(&again.work, &print_all), printed);
                let _ = work_hashes(&p.work, CORE_FAMILIES);
                for a in &p.work.arrangements {
                    if let Some(s) = arrangement(&p.work, &a.id) {
                        let _ = skeleton_rev(&s);
                        let _ = song_timeline(&s);
                    }
                }
            }
        }
    }

    /// Never a panic on garbage.
    #[test]
    fn garbage_never_panics(s in "\\PC{0,300}") {
        let _ = parse_work(&s, &default_opts());
        let _ = parse_work(&format!("muss 1\n{s}"), &default_opts());
    }
}

#[test]
fn the_corpus_dir_is_there() {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/valid");
    assert!(p.is_dir());
}

// ---------- bar lines ----------

fn six() -> SongTrack {
    SongTrack {
        family: "fretted".into(),
        tuning: (0..6)
            .map(|_| mussformat::song::values::parse_pitch("E2").unwrap())
            .collect(),
        ..SongTrack::default()
    }
}

fn read_bar(text: &str) -> (Option<SongBar>, Vec<String>) {
    let track = six();
    let ctx = BarReadContext {
        line: 1,
        meter: Meter::new(4, 4),
        family: &mussformat::FRETTED,
        track: &track,
        voices: None,
    };
    let mut issues = Vec::new();
    let bar = parse_bar(text, &ctx, &mut issues).map(|p| p.bar);
    (bar, issues.iter().map(SongIssue::line_text).collect())
}

fn tab(string: u32, fret: u32) -> mussformat::TabNote {
    mussformat::TabNote {
        string,
        fret,
        ..mussformat::TabNote::default()
    }
}

#[test]
fn reads_a_tab_bar_durations_hold_notes_sorted_bass_first_chords_on_beats() {
    let (bar, issues) =
        read_bar("|: [Am] :8 (0.1 2.4){bu su} r [N.C.] :4. 3.6{t} & :1 0.5 :|x3 # done");
    assert!(issues.is_empty(), "{issues:?}");
    let bar = bar.unwrap();
    assert!(bar.repeat_start);
    assert_eq!(bar.repeat_end, Some(3));
    let chords: Vec<(i64, bool)> = bar
        .chords
        .iter()
        .map(|c| (c.at, c.chord.is_some()))
        .collect();
    assert_eq!(chords, [(0, true), (960, false)]);
    let mut first = SongBeat::new(
        480,
        vec![WorkNote::Tab(tab(2, 2)), WorkNote::Tab(tab(5, 0))],
    );
    first.brush = Some(mussformat::Direction::Up);
    first.pick = Some(mussformat::Direction::Up);
    let mut tied = tab(0, 3);
    tied.tie = true;
    assert_eq!(
        bar.voices,
        [
            vec![
                first,
                SongBeat::new(480, vec![]),
                SongBeat::new(1440, vec![WorkNote::Tab(tied)])
            ],
            vec![SongBeat::new(3840, vec![WorkNote::Tab(tab(1, 0))])],
        ]
    );
}

#[test]
fn reads_a_chart_bar_and_attributes() {
    let at = |text: &str| -> Vec<i64> {
        read_bar(text)
            .0
            .unwrap()
            .chords
            .iter()
            .map(|c| c.at)
            .collect()
    };
    assert_eq!(at("| [D] - [D/F#] -"), [0, 1920]);
    assert_eq!(at("| meter=6/8 [D] [G] -"), [0, 960]);
    assert_eq!(read_bar("| -").0, Some(SongBar::default()));
    let (bar, issues) = read_bar("| ending=1,3 meter=3/4 tempo=90 strum=DDU swing=0.6 cue=up [A]");
    let bar = bar.unwrap();
    assert_eq!(bar.ending, [1, 3]);
    assert_eq!(bar.meter, Some(Meter::new(3, 4)));
    assert_eq!(
        (bar.tempo, bar.strum.as_deref(), bar.swing),
        (Some(90), Some("DDU"), Some(0.6))
    );
    assert_eq!(bar.extra.get("cue").map(String::as_str), Some("up"));
    assert_eq!(issues, ["1:53:3 warning unknown-attribute key=cue"]);
    // A broken context is no panic: a meter that has no ticks gives an empty grid.
    let track = six();
    let ctx = BarReadContext {
        line: 1,
        meter: Meter::new(0, 4),
        family: &mussformat::FRETTED,
        track: &track,
        voices: None,
    };
    let _ = parse_bar("| [A]", &ctx, &mut Vec::new());
}

#[test]
fn hints_for_frequent_slips_and_the_place_of_a_chord_error() {
    let hints = |bar: &str| -> Vec<(&'static str, Option<String>)> {
        let body = format!("section a\n{bar}");
        issues_of(&song_text(Parts {
            body: Some(&body),
            ..Parts::default()
        }))
        .into_iter()
        .map(|i| (i.code.as_str(), i.hint))
        .collect()
    };
    let h = |s: &str| Some(String::from(s));
    assert_eq!(hints("| :1 X.6"), [("unexpected-char", h("x"))]);
    assert_eq!(hints("| :4 0.6 0.6 0.6 R"), [("unexpected-char", h("r"))]);
    assert_eq!(hints("| 0.6"), [("missing-duration", h(":8"))]);
    assert_eq!(hints("| :1 0.6{p}"), [("unknown-effect", h("h"))]);
    assert_eq!(hints("| :1 0.6{pmm}"), [("unknown-effect", h("pm"))]);
    assert_eq!(hints("| :1 0.6{pmmmm}"), [("unknown-effect", None)]);
    assert_eq!(hints("| :1 0.6{lrr}"), [("unknown-effect", h("lr"))]);
    assert_eq!(hints("| :1 0.6{ht}"), [("unknown-effect", None)]);
    assert_eq!(
        lines_of(&song_text(Parts {
            body: Some("section a\n| [Cxyz] :1 0.6"),
            ..Parts::default()
        })),
        ["21:5:3 error bad-chord reason=unknown-quality"]
    );
    // The mark is the symbol exactly: whitespace other than blanks inside it is not trimmed.
    assert_eq!(
        lines_of(&song_text(Parts {
            body: Some(
                "section a\n| [\u{a0}Cx] :1 0.6\n| [C\u{3000}] :1 0.6\n| [\u{feff}C] :1 0.6"
            ),
            ..Parts::default()
        })),
        [
            "21:4:1 error bad-chord reason=unknown-root",
            "22:5:1 error bad-chord reason=unknown-quality",
            "23:4:1 error bad-chord reason=unknown-root",
        ]
    );
    assert_eq!(
        bar_codes(&["| :1 0.6{", "| :1 0.6 :|x99"]),
        ["unclosed-effects", "bad-repeat-count"]
    );
}

#[test]
fn prints_chart_slots_at_the_coarsest_grid_and_beats() {
    let track = six();
    let ctx = BarPrintContext {
        family: &mussformat::FRETTED,
        track: &track,
    };
    let am = mussformat::parse_chord("Am", &mussformat::INTL).unwrap();
    let chart = |chords: Vec<mussformat::ChordMark>, meter: Meter| {
        print_bar(
            &SongBar {
                chords,
                ..SongBar::default()
            },
            &ctx,
            meter,
        )
    };
    let mark = |at: i64, chord| mussformat::ChordMark { at, chord };
    assert_eq!(chart(vec![mark(0, Some(am))], Meter::new(4, 4)), "| [Am]");
    assert_eq!(
        chart(vec![mark(2880, None)], Meter::new(4, 4)),
        "| - - - [N.C.]"
    );
    assert_eq!(chart(vec![], Meter::new(3, 4)), "| -");
    let beat = |notes: Vec<mussformat::TabNote>, brush| {
        let mut b = SongBeat::new(960, notes.into_iter().map(WorkNote::Tab).collect());
        b.brush = brush;
        mussformat::song::bar::print_beat(&b, &ctx)
    };
    assert_eq!(beat(vec![], None), "r");
    let mut dead = tab(0, 0);
    dead.dead = true;
    assert_eq!(
        beat(vec![dead.clone()], Some(mussformat::Direction::Down)),
        "x.6{bd}"
    );
    dead.fret = 5;
    assert_eq!(beat(vec![dead, tab(1, 7)], None), "(5.6{x} 7.5)");
    let text = song_text(Parts {
        body: Some("section a\n| :8 0.6{b 0.5} 0.6{br 4} :4 0.6 :2 0.6{zz 1.25}"),
        ..Parts::default()
    });
    assert_eq!(codes_of(&text), ["unknown-effect"]);
    let printed = print(&read(&text));
    assert!(
        printed.contains("| :8 0.6{b 0.5} 0.6{br 4} :4 0.6 :2 0.6{zz 1.25}\n"),
        "{printed}"
    );
}

/// The notes of every beat of a work's first arrangement.
fn beats_of(text: &str) -> Vec<Vec<WorkNote>> {
    let parsed = parse_work(text, &WorkParseOptions::with_families(CORE_FAMILIES)).unwrap();
    let song = arrangement(&parsed.work, &parsed.work.arrangements[0].id).unwrap();
    song.sections
        .iter()
        .flat_map(|s| &s.bars)
        .flat_map(|b| &b.voices)
        .flatten()
        .map(|beat| beat.notes.clone())
        .collect()
}

#[test]
fn sort_beat_notes_gives_the_order_the_reader_gives() {
    let guitar = "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4\n\ntrack guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement tab\n  track: guitar\nsection a\n| :2 (0.1 2.3 3.6) (1.2 0.5)\nform a\n";
    let piano = "muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 100\n  meter: 4/4\n\ntrack piano\n  family: keyboard\n  instrument: piano-88\n  voices: rh\n\narrangement keys\n  track: piano\nsection a\n| rh: :2 (G4 C4 E4) (B#3 D4)\nform a\n";
    for (text, family) in [(guitar, "fretted"), (piano, "keyboard")] {
        for read in beats_of(text) {
            let mut built = read.clone();
            built.reverse();
            mussformat::sort_beat_notes(CORE_FAMILIES, family, &mut built);
            assert_eq!(built, read, "{family}");
        }
    }
    let tab = |n: &WorkNote| match n {
        WorkNote::Tab(t) => t.string,
        _ => 99,
    };
    assert_eq!(
        beats_of(guitar)[0].iter().map(tab).collect::<Vec<_>>(),
        [0, 3, 5]
    );
    // A family without a module keeps the order as written.
    let mut notes = beats_of(guitar).remove(0);
    notes.reverse();
    let before = notes.clone();
    mussformat::sort_beat_notes(CORE_FAMILIES, "percussion", &mut notes);
    assert_eq!(notes, before);
}
