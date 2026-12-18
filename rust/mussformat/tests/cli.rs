//! The `muss` binary on the corpus: `check` gives the corpus lines, `fmt` the canonical prints,
//! `hash --json` the `*.facts.json` files byte for byte, `midi` the files of `corpus/midi/export`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn valid(name: &str) -> PathBuf {
    root().join("corpus/valid").join(name)
}

fn muss(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_muss"))
        .args(args)
        .output()
        .unwrap()
}

fn muss_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_muss"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// The names of the cases of a directory with this suffix, sorted.
fn cases(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(suffix))
                .is_some_and(|n| !n.contains('.'))
        })
        .collect();
    out.sort();
    out
}

#[test]
fn check_prints_the_corpus_lines_of_every_invalid_case_and_exits_1_on_errors() {
    let invalid = root().join("corpus/invalid");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&invalid)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    let mut failures = Vec::new();
    let mut count = 0;
    for dir in dirs {
        for case in cases(&dir, ".muss") {
            count += 1;
            let o = muss(&["check", path(&case)]);
            let expected: String = fs::read_to_string(case.with_extension("expected"))
                .unwrap()
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| format!("{}:{l}\n", path(&case)))
                .collect();
            let status = i32::from(expected.contains(" error "));
            if stdout(&o) != expected || o.status.code() != Some(status) {
                failures.push(format!("{}:\n{}", path(&case), stdout(&o)));
            }
        }
    }
    assert!(count > 150);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn check_prints_the_warnings_of_valid_cases_and_exits_0() {
    for case in cases(&root().join("corpus/valid"), ".muss") {
        let o = muss(&["check", path(&case)]);
        let expected: String = fs::read_to_string(case.with_extension("expected"))
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| format!("{}:{l}\n", path(&case)))
            .collect();
        assert_eq!(stdout(&o), expected, "{}", path(&case));
        assert_eq!(o.status.code(), Some(0), "{}", path(&case));
    }
}

#[test]
fn check_takes_many_files_and_fails_if_one_has_an_error() {
    let good = valid("effects.muss");
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let o = muss(&["check", path(&good), path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        stdout(&o),
        format!("{}:19:9:10 error bad-hash\n", path(&bad))
    );
}

#[test]
fn check_json_gives_the_issues_as_data() {
    let o = muss_stdin(
        &["check", "--json", "-"],
        &fs::read(valid("chart-no-chord-and-slots.muss")).unwrap(),
    );
    assert_eq!(o.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(
        json,
        serde_json::json!([{
            "file": "-",
            "ok": true,
            "issues": [{
                "line": 28, "col": 13, "length": 9, "severity": "warning",
                "code": "against-pendulum", "args": { "expected": "down", "offset": 2 }
            }]
        }])
    );
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let o = muss(&["check", "--json", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json[0]["ok"], false);
    assert_eq!(json[0]["issues"][0]["code"], "bad-hash");
}

#[test]
fn fmt_prints_the_canonical_text_of_every_valid_case() {
    for case in cases(&root().join("corpus/valid"), ".muss") {
        let o = muss(&["fmt", path(&case)]);
        let expected = fs::read_to_string(case.with_extension("expected.muss")).unwrap();
        assert_eq!(stdout(&o), expected, "{}", path(&case));
        assert_eq!(o.status.code(), Some(0));
    }
}

#[test]
fn fmt_check_tells_canonical_texts_from_others() {
    let canonical = valid("effects.expected.muss");
    let o = muss(&["fmt", "--check", path(&canonical)]);
    assert_eq!((o.status.code(), stdout(&o)), (Some(0), String::new()));
    let other = valid("comments-everywhere.muss");
    let o = muss(&["fmt", "--check", path(&canonical), path(&other)]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o), format!("{}\n", path(&other)));
    let o = muss(&["fmt", "--check", "--json", path(&other)]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json[0]["canonical"], false);
}

#[test]
fn fmt_write_rewrites_the_file_in_place() {
    let dir = std::env::temp_dir().join(format!("muss-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("work.muss");
    fs::copy(valid("crlf-bom-comments.muss"), &file).unwrap();
    let o = muss(&["fmt", "--write", path(&file)]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(stdout(&o), format!("{}\n", path(&file)));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        fs::read_to_string(valid("crlf-bom-comments.expected.muss")).unwrap()
    );
    let o = muss(&["fmt", "--write", "--json", path(&file)]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json[0]["written"], false);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fmt_of_a_work_with_errors_reports_them_and_prints_nothing() {
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let o = muss(&["fmt", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o), "");
    assert_eq!(
        stderr(&o),
        format!("{}:19:9:10 error bad-hash\n", path(&bad))
    );
}

#[test]
fn fmt_reads_the_standard_input_and_gives_json() {
    let o = muss_stdin(
        &["fmt", "--json", "-"],
        &fs::read(valid("effects.muss")).unwrap(),
    );
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(
        json[0]["text"],
        fs::read_to_string(valid("effects.expected.muss")).unwrap()
    );
}

#[test]
fn hash_json_is_the_facts_file_of_every_valid_case() {
    for case in cases(&root().join("corpus/valid"), ".muss") {
        let o = muss(&["hash", "--json", path(&case)]);
        let facts = fs::read_to_string(case.with_extension("facts.json")).unwrap();
        assert_eq!(stdout(&o), facts, "{}", path(&case));
    }
}

#[test]
fn hash_prints_one_line_per_arrangement_then_the_file() {
    let o = muss(&["hash", path(&valid("effects.muss"))]);
    assert_eq!(
        stdout(&o),
        "tab 5b5992a905f95c63 sha256-9e5078f358ef56f41686fd2c78601db56cd4773f44ad9472356f0252cb0cd10b\n\
         file sha256-24ae712a07f0eac778b84242446d8c0d0c182e50c195c35c0e54f6b5fbe1f0f1\n"
    );
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let o = muss(&["hash", "--json", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn samples_are_canonical() {
    let samples = cases(&root().join("samples"), ".muss");
    let mut args = vec!["fmt", "--check"];
    args.extend(samples.iter().map(|p| path(p)));
    let o = muss(&args);
    assert_eq!((o.status.code(), stdout(&o)), (Some(0), String::new()));
}

#[test]
fn usage_errors_exit_2() {
    for args in [
        &[][..],
        &["frob"][..],
        &["check"][..],
        &["check", "--frob", "x"][..],
        &["hash", "a", "b"][..],
        &["fmt", "--write", "--check", "x"][..],
        &["fmt", "--write", "-"][..],
        &["check", "/no/such/file.muss"][..],
    ] {
        assert_eq!(muss(args).status.code(), Some(2), "{args:?}");
    }
    // Without arguments the usage goes to the standard error, as for every usage error.
    let o = muss(&[]);
    assert_eq!(
        (stdout(&o), stderr(&o).contains("muss check")),
        (String::new(), true)
    );
    // After `--`, `--help` is a file name.
    let o = muss(&["check", "--", "--help"]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(stdout(&o), "");
    assert!(stderr(&o).starts_with("muss: --help: "), "{}", stderr(&o));
    let o = muss(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("muss check"));
    let o = muss(&["fmt", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    let o = muss(&["--version"]);
    assert_eq!(
        stdout(&o),
        format!("muss {} (format muss 1)\n", env!("CARGO_PKG_VERSION"))
    );
}

/// A scratch directory of its own for a test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("muss-cli-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_that_cannot_be_read_is_reported_and_the_others_are_done() {
    let good = valid("effects.muss");
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let missing = root().join("corpus/no-such-file.muss");
    let o = muss(&["check", path(&good), path(&bad), path(&missing)]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(
        stdout(&o),
        format!("{}:19:9:10 error bad-hash\n", path(&bad))
    );
    assert!(
        stderr(&o).starts_with(&format!("muss: {}: ", path(&missing))),
        "{}",
        stderr(&o)
    );
    let o = muss(&["check", "--json", path(&missing), path(&bad)]);
    assert_eq!(o.status.code(), Some(2));
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(json[0]["ok"], false);
    assert!(json[0]["error"].is_string());
    assert_eq!(json[1]["issues"][0]["code"], "bad-hash");
}

#[test]
fn fmt_write_goes_on_after_a_missing_file_and_lists_what_it_rewrote() {
    let dir = scratch("write-gone");
    let a = dir.join("a.muss");
    let gone = dir.join("gone.muss");
    fs::copy(valid("crlf-bom-comments.muss"), &a).unwrap();
    let o = muss(&["fmt", "--write", path(&a), path(&gone)]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(stdout(&o), format!("{}\n", path(&a)));
    assert!(stderr(&o).starts_with(&format!("muss: {}: ", path(&gone))));
    assert_eq!(
        fs::read_to_string(&a).unwrap(),
        fs::read_to_string(valid("crlf-bom-comments.expected.muss")).unwrap()
    );
    assert!(!gone.exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_text_that_is_not_utf8_is_refused_by_every_command() {
    let dir = scratch("not-utf8");
    let file = dir.join("latin1.muss");
    let mut bytes = fs::read(valid("effects.expected.muss")).unwrap();
    let at = bytes.iter().position(|&b| b == b'\n').unwrap() + 1;
    bytes.insert(at, 0xE9); // `é` in Latin-1
    fs::write(&file, &bytes).unwrap();
    let message = format!("muss: {}: not UTF-8 at byte {at}\n", path(&file));
    for args in [
        &["check"][..],
        &["fmt"][..],
        &["fmt", "--check"][..],
        &["fmt", "--write"][..],
        &["hash"][..],
    ] {
        let mut args = args.to_vec();
        args.push(path(&file));
        let o = muss(&args);
        assert_eq!(
            (o.status.code(), stdout(&o), stderr(&o)),
            (Some(2), String::new(), message.clone()),
            "{args:?}"
        );
    }
    assert_eq!(fs::read(&file).unwrap(), bytes, "fmt --write left it alone");
    let o = muss_stdin(&["check", "-"], &bytes);
    assert_eq!(
        (o.status.code(), stderr(&o)),
        (Some(2), format!("muss: -: not UTF-8 at byte {at}\n"))
    );
    fs::remove_dir_all(&dir).unwrap();
}

fn midi_case(name: &str) -> PathBuf {
    root().join("corpus/midi").join(name)
}

fn bytes_out(o: &Output) -> Vec<u8> {
    o.stdout.clone()
}

#[test]
fn midi_writes_the_export_of_the_corpus() {
    let dir = scratch("midi");
    let work = root().join("samples/ode-to-joy.muss");
    let out = dir.join("ode.mid");
    // The first arrangement by default.
    let o = muss(&["midi", "-o", path(&out), path(&work)]);
    assert_eq!((o.status.code(), stdout(&o)), (Some(0), String::new()));
    let expected = fs::read(midi_case("export/ode-to-joy.melody.mid")).unwrap();
    assert_eq!(fs::read(&out).unwrap(), expected);
    // `-o -` is the standard output; `--arrangement` picks one.
    let o = muss(&["midi", "--arrangement", "strum", "-o", "-", path(&work)]);
    assert_eq!(
        bytes_out(&o),
        fs::read(midi_case("export/ode-to-joy.strum.mid")).unwrap()
    );
    // --json is the model of the same file, as `muss smf --json` reads it.
    let json = muss(&["midi", "--json", "--arrangement", "strum", path(&work)]);
    let read = muss(&[
        "smf",
        "--json",
        path(&midi_case("export/ode-to-joy.strum.mid")),
    ]);
    assert_eq!(json.status.code(), Some(0));
    assert_eq!(stdout(&json), stdout(&read));
    // Two arrangements: the conductor and a track each.
    let o = muss(&[
        "midi",
        "--arrangement",
        "melody",
        "--arrangement",
        "bass",
        "-o",
        path(&out),
        path(&work),
    ]);
    assert_eq!(o.status.code(), Some(0));
    let o = muss(&["smf", path(&out)]);
    assert_eq!(
        stdout(&o).lines().next(),
        Some("format 1, 960 ticks per quarter, 3 tracks")
    );
    // From the standard input.
    let o = muss_stdin(&["midi", "--json", "-"], &fs::read(&work).unwrap());
    assert_eq!(o.status.code(), Some(0));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn midi_refuses_a_work_with_errors_and_bad_usage() {
    let work = root().join("samples/ode-to-joy.muss");
    let bad = root().join("corpus/invalid/bad-hash/short.muss");
    let o = muss(&["midi", "--json", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o), "");
    assert_eq!(
        stderr(&o),
        format!("{}:19:9:10 error bad-hash\n", path(&bad))
    );
    let w = path(&work);
    for args in [
        &["midi", w][..],
        &["midi", "--json", "-o", "x.mid", w][..],
        &["midi", "--json"][..],
        &["midi", "--json", w, w][..],
        &["midi", "--json", "--frob", w][..],
        &["midi", "--json", w, "--arrangement"][..],
        &["midi", "-o", "--json", w][..],
        &["midi", "--output", "--arrangement", "melody", w][..],
        &["midi", "--json", "--arrangement", "--frob", w][..],
        &["midi", "--json", "--arrangement", "-", w][..],
        &["midi", "--json", "--arrangement", "nope", w][..],
        &["midi", "--json", "/no/such/file.muss"][..],
        &["midi", "-o", "/no/such/dir/x.mid", w][..],
        &["smf"][..],
        &["smf", "a.mid", "b.mid"][..],
        &["smf", "/no/such/file.mid"][..],
    ] {
        let o = muss(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(stderr(&o).starts_with("muss: "), "{args:?}");
    }
    let o = muss(&["midi", "-o", "--json", w]);
    assert_eq!(stderr(&o), "muss: -o needs a value (see muss --help)\n");
    let o = muss(&["midi", "--json", "--arrangement", "nope", w]);
    assert_eq!(stderr(&o), format!("muss: {w}: no arrangement nope\n"));
    let o = muss(&["midi", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("muss midi"));
    // After `--` every argument is the file.
    let o = muss(&["midi", "--json", "--", w]);
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn smf_reads_a_file_or_tells_why_not() {
    let good = midi_case("read/unknown-chunk.mid");
    let o = muss(&["smf", path(&good)]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        stdout(&o),
        "format 1, 96 ticks per quarter, 2 tracks\ntrack 0: 2 events, 0 notes, ends at tick 0\ntrack 1: 3 events, 1 notes, ends at tick 96\n"
    );
    let o = muss(&["smf", "--json", path(&good)]);
    assert_eq!(
        stdout(&o),
        fs::read_to_string(midi_case("read/unknown-chunk.json")).unwrap()
    );
    let bad = midi_case("invalid/realtime-byte.mid");
    let o = muss(&["smf", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(stdout(&o), "");
    assert_eq!(
        stderr(&o),
        format!("muss: {}: bad-status at byte 23\n", path(&bad))
    );
    let o = muss(&["smf", "--json", path(&bad)]);
    assert_eq!(o.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "file": path(&bad), "ok": false, "code": "bad-status", "offset": 23 })
    );
    let o = muss_stdin(&["smf", "-"], &fs::read(&good).unwrap());
    assert_eq!(o.status.code(), Some(0));
}
