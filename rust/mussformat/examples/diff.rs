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
    let paths = files(std::env::args().skip(1));
    // Deep works nest deeply: a large stack, as the TypeScript side runs with one.
    let run = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            use std::io::Write;
            let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
            for p in &paths {
                writeln!(stdout, "{}", record(p)).unwrap();
            }
        })
        .unwrap();
    run.join().unwrap();
}
