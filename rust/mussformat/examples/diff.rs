//! The Rust side of the differential harness (`tools/diff/`): for every `.muss` file given (or every
//! `.muss` file of a directory given), one JSON line with what the reader and the algebra make of
//! it. `tools/diff/ts.mjs` prints the same lines from the TypeScript reader; `tools/diff/run.mjs`
//! compares them. Keep the two in step: same probes, same order, same shapes.
//!
//! `cargo run --release --example diff --features serde -- FILE_OR_DIR...`

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use mussformat::*;
use serde_json::{Value, json};

fn val<T: serde::Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap()
}

/// The bar indices probed: the ends, a third, a half, and spans between them.
fn picks(n: usize) -> Vec<(usize, usize)> {
    let mut xs: Vec<usize> = Vec::new();
    for x in [0, 1, n / 3, n / 2, n.wrapping_sub(1), n] {
        if x <= n && !xs.contains(&x) {
            xs.push(x);
        }
    }
    let mut out = Vec::new();
    for x in xs {
        let mut zs: Vec<usize> = Vec::new();
        for z in [x, x + 1, (x + n) / 2 + 1, n] {
            if !zs.contains(&z) {
                zs.push(z);
            }
        }
        out.extend(zs.into_iter().filter(|&z| z <= n).map(|z| (x, z)));
    }
    out
}

fn lines(issues: &[SongIssue]) -> Value {
    Value::from(issues.iter().map(SongIssue::line_text).collect::<Vec<_>>())
}

fn print(d: &SongDoc) -> Value {
    let opts = WorkPrintOptions {
        hashes: true,
        families: CORE_FAMILIES,
    };
    Value::from(print_work(&embed(d), &opts))
}

const THROW: &str = "THROW";
const PIECE_BARS: usize = 64;

/// Every bar's attributes after the bar before it (or the section start), after nothing, and the
/// way back (a bar's after the next one's: a strum or a swing may not be unset).
fn bar_attributes_of(doc: &SongDoc, section: &SongSection) -> Value {
    let ctx = bar_contexts(doc, section);
    let start = section_start(doc, section);
    let rows: Vec<Value> = ctx
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let before = if i == 0 { &start } else { &ctx[i - 1] };
            json!([
                val(&bar_attributes(Some(before), c)),
                val(&bar_attributes(None, c)),
                ctx.get(i + 1)
                    .map_or(Value::Null, |next| val(&bar_attributes(Some(next), c))),
            ])
        })
        .collect();
    Value::from(rows)
}

/// A deterministic sequence of numbers in [0, n): a linear congruential generator.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as usize % n
    }
}

/// What does not depend on a file: the helpers of the API over ranges of their arguments.
fn api() -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let grids: [(Ticks, Ticks); 8] = [
        (0, 0),
        (0, 960),
        (480, 960),
        (320, 960),
        (100, 960),
        (0, 3840),
        (1440, 1920),
        (0, 1440),
    ];
    for (at, unit) in grids {
        let row: Vec<Value> = (0..=7680)
            .step_by(4)
            .map(|len| val(&spell_ticks(len, SpellGrid { at, unit })))
            .collect();
        out.push(json!(["spell ticks", at, unit, row]));
    }
    let edges: Vec<Value> = [
        (-1, 0, 0),
        (960, -1, 0),
        (960, 0, -1),
        (SPELL_LIMIT + 8, 0, 0),
        (SPELL_LIMIT + 60, 0, 0),
        (SPELL_LIMIT * 2, 0, SPELL_LIMIT),
        (8, 0, 0),
        (4, 0, 0),
    ]
    .into_iter()
    .map(|(len, at, unit)| val(&spell_ticks(len, SpellGrid { at, unit })))
    .collect();
    out.push(json!(["spell ticks edges", edges]));
    let mut spell: Vec<Value> = Vec::new();
    for value in (0..=70).chain([128, 256, 3840]) {
        for dots in 0..=3 {
            for tuplet in [None, Some(0), Some(1), Some(2), Some(3), Some(4)]
                .into_iter()
                .chain((5..=10).map(Some))
            {
                spell.push(val(&spelling_ticks(DurationSpelling {
                    value,
                    dots,
                    tuplet,
                })));
            }
        }
    }
    out.push(json!(["spelling ticks", spell]));
    let times: Vec<Value> = (0..13).map(|n| val(&tuplet_time(n))).collect();
    out.push(json!(["tuplet time", times]));
    let mut r = Lcg(7);
    let mut pool = allowed_durations();
    pool.extend([100, 7, 1000]);
    let mut runs: Vec<Value> = Vec::new();
    for _ in 0..3000 {
        let n = 1 + r.next(9);
        let mut durs: Vec<Ticks> = (0..n).map(|_| pool[r.next(pool.len())]).collect();
        if r.next(2) == 0 {
            let k = r.next(6);
            let first = durs[0];
            durs.extend(core::iter::repeat_n(first, k));
        }
        let res = val(&check_tuplet_runs(&durs));
        runs.push(json!([durs, res]));
    }
    out.push(json!(["tuplet runs", runs]));
    let mut keys: Vec<Value> = Vec::new();
    for sharps in -9..=9i8 {
        for minor in [false, true] {
            let k = key_from_signature(sharps, minor);
            let words = k.map(|k| json!([print_key(k), key_signature(k)]));
            keys.push(json!([sharps, minor, val(&k), words]));
        }
    }
    out.push(json!(["key from signature", keys]));
    let words = [
        "C4", "F#3", "Bb-1", "B##9", "Cbb0", "H4", "c4", "C10", "C-10", "E", "", "C#-1",
    ];
    let pitches: Vec<Value> = words.iter().map(|w| val(&parse_pitch(w))).collect();
    out.push(json!(["parse pitch", pitches]));
    let key_words = [
        "A minor",
        "F# major",
        "Bb major",
        "A  minor",
        "a minor",
        "A",
        "Cb major",
        "E#\tminor",
    ];
    let parsed: Vec<Value> = key_words.iter().map(|w| val(&parse_key(w))).collect();
    out.push(json!(["parse key", parsed]));
    out.push(json!(["numerals", numerals()]));
    out.push(json!(["instruments", val(&instruments())]));
    let mut ids: Vec<&str> = instruments().iter().map(|i| i.id).collect();
    ids.extend(["piano", "guitar-6"]);
    let found: Vec<Value> = ids
        .iter()
        .map(|id| match instrument(id) {
            Some(i) => json!([
                id,
                val(&i.default_tuning()),
                val(&i.midi_range()),
                val(&keyboard_range(id))
            ]),
            None => json!([id, null, null, val(&keyboard_range(id))]),
        })
        .collect();
    out.push(json!(["instrument", found]));
    out
}

fn probe(text: &str) -> Vec<Value> {
    let opts = WorkParseOptions::with_families(CORE_FAMILIES);
    let popts = WorkPrintOptions {
        hashes: true,
        families: CORE_FAMILIES,
    };
    let mut out: Vec<Value> = Vec::new();
    let parsed = match parse_work(text, &opts) {
        Err(issues) => {
            out.push(json!(["issues", lines(&issues)]));
            return out;
        }
        Ok(p) => p,
    };
    out.push(json!(["warnings", lines(&parsed.warnings)]));
    let work = parsed.work;
    let printed = print_work(&work, &popts);
    out.push(json!(["print", printed]));
    let hashes = work_hashes(&work, CORE_FAMILIES);
    let facts: Vec<Value> = work
        .arrangements
        .iter()
        .zip(&hashes.arrangements)
        .map(|(a, h)| {
            let rev = arrangement(&work, &a.id).map(|s| skeleton_rev(&s));
            json!([a.id, rev, h])
        })
        .collect();
    out.push(json!(["facts", facts, hashes.file]));
    out.push(match parse_work(&printed, &opts) {
        Ok(again) => json!(["again", true, lines(&again.warnings)]),
        Err(issues) => json!(["again", false, lines(&issues)]),
    });

    // The source of a fragment: the arrangement its `ref` names, of this work.
    let first = work.arrangements.first().map(|a| a.id.clone());
    let source = |q: &SongRef| {
        if q.song != work.id {
            return None;
        }
        arrangement(&work, q.arrangement.as_deref().or(first.as_deref())?)
    };

    let lead_timeline = first
        .as_deref()
        .and_then(|id| arrangement(&work, id))
        .and_then(|d| song_timeline(&d).ok());
    for a in &work.arrangements {
        let Some(doc) = arrangement(&work, &a.id) else {
            out.push(json!(["arrangement", a.id, "none"]));
            continue;
        };
        let Ok(t) = song_timeline(&doc) else {
            out.push(json!(["arrangement", a.id, "no timeline"]));
            continue;
        };
        let keys = doc.track.family == "keyboard" && doc.notation == SongNotation::Notes;
        let known = doc.notation == SongNotation::Chart
            || doc.track.family == "fretted"
            || doc.track.family == "keyboard";
        let music = |d: &SongDoc, t: &SongTimeline| -> Value {
            if keys {
                val(&keyboard_music(d, t))
            } else {
                to_music(d, Some(t)).map_or(Value::from(THROW), |m| val(&m))
            }
        };
        if known {
            out.push(json!(["music", a.id, music(&doc, &t)]));
        }
        out.push(json!([
            "atoms",
            a.id,
            atom_music(&doc, Some(&t)).map_or(Value::from(THROW), |x| val(&x))
        ]));
        // With the timeline of the first arrangement: the bars this one does not have are left out.
        if let Some(lt) = &lead_timeline {
            out.push(json!([
                "stale atoms",
                a.id,
                atom_music(&doc, Some(lt)).map_or(Value::from(THROW), |x| val(&x))
            ]));
        }
        // The song cut short read with its own timeline: the played bars it lost are left out.
        let mut cut = doc.clone();
        if cut.sections.len() > 1 {
            cut.sections.pop();
        } else {
            for s in &mut cut.sections {
                s.bars.truncate(1);
            }
        }
        out.push(json!([
            "cut atoms",
            a.id,
            atom_music(&cut, Some(&t)).map_or(Value::from(THROW), |x| val(&x))
        ]));
        let attrs: Vec<Value> = doc
            .sections
            .iter()
            .map(|s| bar_attributes_of(&doc, s))
            .collect();
        out.push(json!(["bar attributes", a.id, attrs]));
        if doc.notation == SongNotation::Chart {
            out.push(json!(["chart bars", val(&chart_bars(&t))]));
        }
        let sref = SongRef {
            song: work.id.clone(),
            arrangement: Some(a.id.clone()),
            rev: skeleton_rev(&doc),
        };
        let n = t.bars.len();
        let spot = |x: usize| spot_at(&t, x).ok();
        for (x, z) in picks(n) {
            let (Some(from), Some(to)) = (spot(x), spot(z)) else {
                out.push(json!(["span", x, z, THROW]));
                continue;
            };
            let span = Span { from, to };
            out.push(json!(["span", x, z, val(&span)]));
            let piece = slice(&doc, span, Some(&sref));
            out.push(json!([
                "slice",
                piece.as_ref().map_or(Value::from(THROW), print)
            ]));
            out.push(json!([
                "bare slice",
                slice(&doc, span, None)
                    .as_ref()
                    .map_or(Value::from(THROW), print)
            ]));
            if let Ok(piece) = &piece {
                out.push(json!(["origin", val(&span_of_origin(piece, source))]));
                // Long pieces repeat what the short ones show: their bars and notes are left out.
                if let Some(pt) = song_timeline(piece)
                    .ok()
                    .filter(|pt| pt.bars.len() <= PIECE_BARS)
                {
                    let places: Vec<Option<SongPlace>> = pt
                        .bars
                        .iter()
                        .map(|b| origin_of(piece, b.start, source, Some(&pt)))
                        .collect();
                    out.push(json!(["places", val(&places)]));
                    if known {
                        out.push(json!(["piece music", music(piece, &pt)]));
                    }
                }
                out.push(json!([
                    "repeat origin",
                    val(&span_of_origin(&repeat_song(piece, 2), source))
                ]));
            }
            let y = (x + z) / 2;
            let glued = spot(y).ok_or(()).and_then(|sy| {
                let left = slice(&doc, Span { from, to: sy }, None).map_err(|_| ())?;
                let right = slice(&doc, Span { from: sy, to }, None).map_err(|_| ())?;
                Ok(concat(&left, &right))
            });
            out.push(json!([
                "glued",
                match glued {
                    Err(()) => Value::from(THROW),
                    Ok(Ok(d)) => print(&d),
                    Ok(Err(e)) => json!(["error", e.as_str()]),
                }
            ]));
        }
        out.push(json!([
            "concat all",
            match concat_all(&doc, &[repeat_song(&doc, 2), empty_song(&doc)]) {
                Ok(d) => print(&d),
                Err(e) => json!(["error", e.as_str()]),
            }
        ]));
    }

    // Mix: from the first arrangement, every section from each other one; and the first only.
    if let Some(base) = first.as_deref() {
        if let Some(lead) = arrangement(&work, base) {
            for other in work.arrangements.iter().skip(1) {
                let all: Vec<(&str, &str)> = lead
                    .sections
                    .iter()
                    .map(|s| (s.id.as_str(), other.id.as_str()))
                    .collect();
                let one: Vec<(&str, &str)> = all.iter().take(1).copied().collect();
                for by in [all, one] {
                    out.push(match mix(&work, base, &by) {
                        Ok(d) => {
                            json!(["mix", other.id, print(&d), val(&span_of_origin(&d, source))])
                        }
                        Err(e) => json!(["mix", other.id, ["error", e.code.as_str(), e.at]]),
                    });
                }
            }
        }
    }
    out
}

fn files(args: impl Iterator<Item = String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for a in args {
        let p = PathBuf::from(a);
        if p.is_dir() {
            let mut found: Vec<PathBuf> = std::fs::read_dir(&p)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|f| f.extension().is_some_and(|e| e == "muss"))
                .collect();
            found.sort();
            out.extend(found);
        } else {
            out.push(p);
        }
    }
    out
}

fn record(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let out = catch_unwind(AssertUnwindSafe(|| probe(&text)))
        .unwrap_or_else(|_| vec![Value::from("CRASH")]);
    json!({ "file": path.to_string_lossy(), "out": out }).to_string()
}

fn main() {
    std::panic::set_hook(Box::new(|info| eprintln!("panic: {info}")));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let with_api = args.iter().any(|a| a == "@api");
    let paths = files(args.into_iter().filter(|a| a != "@api"));
    // Deep works nest deeply: a large stack, as the TypeScript side runs with one.
    let run = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            use std::io::Write;
            let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
            if with_api {
                let line = json!({ "file": "@api", "out": api() });
                writeln!(stdout, "{line}").unwrap();
            }
            for p in &paths {
                writeln!(stdout, "{}", record(p)).unwrap();
            }
        })
        .unwrap();
    run.join().unwrap();
}

/// Every accidental, numeral and suffix, good and bad; the chord of the good ones in every key.
fn numerals() -> Vec<Value> {
    let mut suffixes: Vec<&str> = CHORD_TYPES.iter().map(|r| r.symbol).collect();
    suffixes.extend([
        "°", "o", "°7", "o7", "ø", "ø7", "+", "x", " 7", "𝄪7", "i", "V",
    ]);
    let romans = [
        "I", "ii", "III", "iv", "V", "vi", "VII", "vii", "Vi", "vI", "IIII", "X", "",
    ];
    let mut all = Vec::new();
    for sign in ["", "b", "♭", "#", "♯", "bb", " "] {
        for roman in romans {
            for suffix in &suffixes {
                let text = format!("{sign}{roman}{suffix}");
                let mut chords: Vec<Value> = Vec::new();
                let read = parse_numeral(&text);
                if let Ok(n) = &read {
                    for step in "ABCDEFG".chars() {
                        for mode in [
                            " major", " minor", "b major", "b minor", "# major", "# minor",
                        ] {
                            let key = parse_key(&format!("{step}{mode}")).unwrap();
                            let degree = root_to_id(scale_degree(key, n.degree).unwrap());
                            let chord = chord_to_id(&chord_of_numeral(key, n).unwrap());
                            chords.push(json!([degree, chord]));
                        }
                    }
                }
                let printed = read.as_ref().ok().and_then(print_numeral);
                let answer = match &read {
                    Ok(n) => val(n),
                    Err(e) => val(e),
                };
                all.push(json!([text, answer, printed, chords]));
            }
        }
    }
    all
}
