//! The conformance corpus of the repository (`../../corpus`): every case a reader must pass — the
//! "reader" level: `valid/` (canonical print, warnings, facts, fixed point) and `invalid/` (every
//! issue line). Also the closed list of codes (`spec/codes.json`) and the sample works
//! (`samples/`). Failures are collected and reported together, by case.

use std::fs;
use std::path::{Path, PathBuf};

use mussformat::{
    CORE_FAMILIES, SONG_ISSUE_CODES, SongIssue, SongIssueCode, WorkParseOptions, WorkPrintOptions,
    arrangement, parse_work, print_work, skeleton_rev, with_hashes, work_hashes,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn corpus() -> PathBuf {
    root().join("corpus")
}

/// Bytes as UTF-8 text; invalid sequences become U+FFFD (as a JavaScript host decodes them).
fn read(path: &Path) -> Option<String> {
    fs::read(path)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn names(dir: &Path, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(suffix).map(str::to_owned))
        .filter(|n| !n.contains('.'))
        .collect();
    names.sort();
    names
}

fn lines(text: &str) -> Vec<String> {
    text.split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn opts() -> WorkParseOptions<'static> {
    WorkParseOptions::with_families(CORE_FAMILIES)
}

fn print_opts() -> WorkPrintOptions<'static> {
    WorkPrintOptions {
        hashes: true,
        families: CORE_FAMILIES,
    }
}

fn issues_of(text: &str) -> Vec<SongIssue> {
    match parse_work(text, &opts()) {
        Ok(p) => p.warnings,
        Err(issues) => issues,
    }
}

fn issue_lines(issues: &[SongIssue]) -> Vec<String> {
    issues.iter().map(SongIssue::line_text).collect()
}

fn diff(expected: &[String], got: &[String]) -> String {
    format!(
        "\n    expected:\n      {}\n    got:\n      {}",
        expected.join("\n      "),
        got.join("\n      ")
    )
}

/// The facts of a valid work: `{ arrangements: [{ id, rev, hash }], hash }`.
fn check_facts(name: &str, text: &str, facts: &str, failures: &mut Vec<String>) {
    let Ok(parsed) = parse_work(text, &opts()) else {
        return;
    };
    let json: serde_json::Value = match serde_json::from_str(facts) {
        Ok(v) => v,
        Err(e) => {
            failures.push(format!("{name}: facts.json does not parse: {e}"));
            return;
        }
    };
    let hashes = work_hashes(&parsed.work, CORE_FAMILIES);
    let expected = json["arrangements"].as_array().cloned().unwrap_or_default();
    if expected.len() != parsed.work.arrangements.len() {
        failures.push(format!(
            "{name}: facts list {} arrangements, the work has {}",
            expected.len(),
            parsed.work.arrangements.len()
        ));
    }
    for (i, (a, e)) in parsed.work.arrangements.iter().zip(&expected).enumerate() {
        let rev = arrangement(&parsed.work, &a.id)
            .map(|s| skeleton_rev(&s))
            .unwrap_or_default();
        let got = (a.id.as_str(), rev.as_str(), hashes.arrangements[i].as_str());
        let want = (
            e["id"].as_str().unwrap_or_default(),
            e["rev"].as_str().unwrap_or_default(),
            e["hash"].as_str().unwrap_or_default(),
        );
        if got != want {
            failures.push(format!(
                "{name}: arrangement {i}: expected {want:?}, got {got:?}"
            ));
        }
    }
    let file = json["hash"].as_str().unwrap_or_default();
    if hashes.file != file {
        failures.push(format!(
            "{name}: file hash: expected {file}, got {}",
            hashes.file
        ));
    }
}

#[test]
fn valid_cases_print_warn_and_hash_as_the_corpus_says() {
    let dir = corpus().join("valid");
    let cases = names(&dir, ".muss");
    assert!(cases.len() >= 9, "the valid cases are there");
    let mut failures: Vec<String> = Vec::new();
    for name in &cases {
        let text = read(&dir.join(format!("{name}.muss"))).unwrap();
        let parsed = match parse_work(&text, &opts()) {
            Ok(p) => p,
            Err(issues) => {
                failures.push(format!(
                    "{name}: does not read:{}",
                    diff(&[], &issue_lines(&issues))
                ));
                continue;
            }
        };
        let Some(expected) = read(&dir.join(format!("{name}.expected.muss"))) else {
            failures.push(format!("{name}: no .expected.muss"));
            continue;
        };
        let printed = print_work(&parsed.work, &print_opts());
        if printed != expected {
            failures.push(format!(
                "{name}: canonical print differs:{}",
                diff(&lines(&expected), &lines(&printed))
            ));
        }
        let warnings = lines(&read(&dir.join(format!("{name}.expected"))).unwrap_or_default());
        let got = issue_lines(&parsed.warnings);
        if got != warnings {
            failures.push(format!("{name}: warnings differ:{}", diff(&warnings, &got)));
        }
        match read(&dir.join(format!("{name}.facts.json"))) {
            Some(facts) => check_facts(name, &text, &facts, &mut failures),
            None => failures.push(format!("{name}: no .facts.json")),
        }
        // W6: the canonical text reads back to the same model and prints itself.
        match parse_work(&expected, &opts()) {
            Ok(again) => {
                if again.work != parsed.work {
                    failures.push(format!(
                        "{name}: the canonical print reads back to another work"
                    ));
                }
                if print_work(&again.work, &print_opts()) != expected {
                    failures.push(format!("{name}: the canonical print is not a fixed point"));
                }
            }
            Err(issues) => failures.push(format!(
                "{name}: the canonical print does not read:{}",
                diff(&[], &issue_lines(&issues))
            )),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} valid cases fail:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// `CODE/CASE` of every invalid file.
fn invalid_cases() -> Vec<(String, String)> {
    let dir = corpus().join("invalid");
    let mut out = Vec::new();
    let mut codes: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .collect();
    codes.sort();
    for code in codes {
        for case in names(&dir.join(&code), ".muss") {
            out.push((code.clone(), case));
        }
    }
    out
}

#[test]
fn invalid_cases_report_every_issue_line() {
    let dir = corpus().join("invalid");
    let cases = invalid_cases();
    assert!(cases.len() > 150, "the invalid cases are there");
    let mut failures: Vec<String> = Vec::new();
    for (code, case) in &cases {
        let base = dir.join(code).join(case);
        let text = read(&base.with_extension("muss")).unwrap();
        let expected = lines(
            &read(&base.with_extension("expected")).unwrap_or_else(|| "<missing .expected>".into()),
        );
        let got = issue_lines(&issues_of(&text));
        if got != expected {
            failures.push(format!("{code}/{case}:{}", diff(&expected, &got)));
        }
        if !got
            .iter()
            .any(|l| l.split(' ').nth(2) == Some(code.as_str()))
        {
            failures.push(format!(
                "{code}/{case}: the code of the directory is not reported"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} invalid cases fail (of {}):\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn every_code_has_a_case_and_every_case_directory_is_a_code() {
    let mut dirs: Vec<String> = invalid_cases().into_iter().map(|(c, _)| c).collect();
    dirs.dedup();
    let mut codes: Vec<String> = SONG_ISSUE_CODES
        .iter()
        .map(|c| c.as_str().to_owned())
        .collect();
    codes.sort();
    assert_eq!(dirs, codes);
}

#[test]
fn every_reported_code_has_its_severity_and_only_its_declared_arguments() {
    let mut texts: Vec<String> = Vec::new();
    for name in names(&corpus().join("valid"), ".muss") {
        texts.push(read(&corpus().join("valid").join(format!("{name}.muss"))).unwrap());
    }
    for (code, case) in invalid_cases() {
        texts.push(
            read(
                &corpus()
                    .join("invalid")
                    .join(code)
                    .join(format!("{case}.muss")),
            )
            .unwrap(),
        );
    }
    for text in &texts {
        for issue in issues_of(text) {
            assert_eq!(
                issue.code.severity(),
                issue.severity,
                "{}",
                issue.line_text()
            );
            for (name, _) in &issue.args.0 {
                assert!(
                    issue.code.args().contains(&name.as_str()),
                    "{}: argument {name}",
                    issue.line_text()
                );
            }
        }
    }
}

#[test]
fn codes_json_is_the_table_of_the_core() {
    let text = read(&root().join("spec/codes.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["format"], 1);
    let codes = json["codes"].as_array().unwrap();
    assert_eq!(codes.len(), SONG_ISSUE_CODES.len());
    for (c, code) in codes.iter().zip(SONG_ISSUE_CODES) {
        assert_eq!(c["code"], code.as_str());
        assert_eq!(c["severity"], code.severity().as_str(), "{code}");
        assert_eq!(c["phase"], code.phase().as_str(), "{code}");
        let args: Vec<&str> = c["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        assert_eq!(args, code.args(), "{code}");
        assert_eq!(c["description"], code.description(), "{code}");
        assert_eq!(c["since"], code.since(), "{code}");
        assert_eq!(SongIssueCode::from_word(code.as_str()), Some(code));
    }
}

#[test]
fn sample_works_read_and_are_their_canonical_print_with_hashes() {
    let dir = root().join("samples");
    let samples = names(&dir, ".muss");
    assert!(samples.len() >= 7, "the samples are there");
    let mut failures: Vec<String> = Vec::new();
    for name in &samples {
        let text = read(&dir.join(format!("{name}.muss"))).unwrap();
        match parse_work(&text, &opts()) {
            Ok(p) => {
                let warnings: Vec<String> = p
                    .warnings
                    .iter()
                    .filter(|w| w.code != SongIssueCode::OpaqueFamily)
                    .map(SongIssue::line_text)
                    .collect();
                if !warnings.is_empty() {
                    failures.push(format!("{name}: warnings:{}", diff(&[], &warnings)));
                }
                let printed = print_work(&with_hashes(&p.work, CORE_FAMILIES), &print_opts());
                if printed != text {
                    failures.push(format!(
                        "{name}: not its canonical print:{}",
                        diff(&lines(&text), &lines(&printed))
                    ));
                }
            }
            Err(issues) => failures.push(format!(
                "{name}: does not read:{}",
                diff(&[], &issue_lines(&issues))
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_algebra_corpus_is_there() {
    assert!(!names(&corpus().join("algebra"), ".span.json").is_empty());
}
