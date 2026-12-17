//! The `muss` command line tool: check a work, print its canonical text, give its hashes.
//!
//! ```text
//! muss check [--json] FILE...
//! muss fmt [--json] [--write | --check] FILE...
//! muss hash [--json] FILE
//! ```
//!
//! `-` reads the standard input. A file that cannot be read, or is not UTF-8, is reported on the
//! standard error and the other files are still done. Exit status, the worst over the files: 0 on
//! success, 1 when a work has errors (or `fmt --check` finds a text that is not canonical), 2 on a
//! usage or input/output error.

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::process::ExitCode;

use mussformat::{
    ArgValue, CORE_FAMILIES, ParsedWork, SongIssue, WorkParseOptions, WorkPrintOptions,
    arrangement, parse_work, print_work, skeleton_rev, work_hashes,
};

const HELP: &str = "\
muss — check, format and hash works in the muss music format

Usage:
  muss check [--json] FILE...            report the issues of each work
  muss fmt [--json] [--write | --check] FILE...
                                         print the canonical text of each work
  muss hash [--json] FILE                give the arrangement revs and hashes and the file hash
  muss --help | --version

FILE `-` is the standard input. A file must be UTF-8: one that is not, or that cannot be read
or written, is reported on the standard error (`muss: FILE: ...`; with --json also as
{\"file\", \"ok\": false, \"error\"}) and the other files are still done.

check   One line per issue: FILE:LINE:COL:LEN SEVERITY CODE [ARG=VALUE ...] (columns and
        lengths in Unicode code points). Exits 1 when a work has an error.
fmt     Prints the canonical text to the standard output. --write rewrites each file in place
        (only when it changes); --check prints the files that are not canonical and exits 1 if
        any. A work with errors is not printed: its issues go to the standard error, exit 1.
hash    One line per arrangement, `ID REV HASH`, then `file HASH`; --json prints the facts as
        the corpus `*.facts.json` writes them.

--json  Machine output (one JSON document on the standard output).

Exit status, the worst over the files: 0 success, 1 errors or not canonical, 2 usage or
input/output error.
";

/// What went wrong outside the works themselves: the exit status 2.
struct Fail(String);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(Fail(message)) => {
            eprintln!("muss: {message}");
            ExitCode::from(2)
        }
    }
}

struct Options {
    json: bool,
    write: bool,
    check: bool,
    files: Vec<String>,
}

fn options(args: &[String], allowed: &[&str]) -> Result<Options, Fail> {
    let mut o = Options {
        json: false,
        write: false,
        check: false,
        files: Vec::new(),
    };
    let mut rest = false;
    for a in args {
        if rest || a == "-" || !a.starts_with('-') {
            o.files.push(a.clone());
            continue;
        }
        if !allowed.contains(&a.as_str()) {
            if a == "--" {
                rest = true;
                continue;
            }
            return Err(Fail(format!("unknown option {a} (see muss --help)")));
        }
        match a.as_str() {
            "--json" => o.json = true,
            "--write" => o.write = true,
            "--check" => o.check = true,
            _ => unreachable!(),
        }
    }
    if o.files.is_empty() {
        return Err(Fail("no file given (see muss --help)".into()));
    }
    if o.files.iter().filter(|f| *f == "-").count() > 1 {
        return Err(Fail("the standard input `-` is given twice".into()));
    }
    Ok(o)
}

fn run(args: &[String]) -> Result<u8, Fail> {
    let Some(command) = args.first() else {
        eprint!("{HELP}");
        return Ok(2);
    };
    let rest = &args[1..];
    // After `--` every argument is a file, `--help` too.
    let options_part = rest.split(|a| a == "--").next().unwrap_or_default();
    match command.as_str() {
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            Ok(0)
        }
        "--version" | "-V" => {
            println!(
                "muss {} (format muss {})",
                env!("CARGO_PKG_VERSION"),
                mussformat::FORMAT
            );
            Ok(0)
        }
        "check" | "fmt" | "hash" if options_part.iter().any(|a| a == "--help" || a == "-h") => {
            print!("{HELP}");
            Ok(0)
        }
        "check" => check(&options(rest, &["--json"])?),
        "fmt" => {
            let o = options(rest, &["--json", "--write", "--check"])?;
            if o.write && o.check {
                return Err(Fail("--write and --check exclude each other".into()));
            }
            if o.write && o.files.iter().any(|f| f == "-") {
                return Err(Fail("--write cannot rewrite the standard input".into()));
            }
            fmt(&o)
        }
        "hash" => {
            let o = options(rest, &["--json"])?;
            if o.files.len() != 1 {
                return Err(Fail("hash takes one file".into()));
            }
            hash(&o)
        }
        other => Err(Fail(format!("unknown command {other} (see muss --help)"))),
    }
}

/// The text of a file, or of the standard input for `-`. A text that is not UTF-8 is refused, never
/// decoded lossily: the error names the first byte (from 0) that is not.
fn read(file: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    let done = if file == "-" {
        std::io::stdin().read_to_end(&mut bytes).map(|_| ())
    } else {
        std::fs::File::open(file).and_then(|mut f| f.read_to_end(&mut bytes).map(|_| ()))
    };
    done.map_err(|e| e.to_string())?;
    String::from_utf8(bytes)
        .map_err(|e| format!("not UTF-8 at byte {}", e.utf8_error().valid_up_to()))
}

/// Reports a file that could not be read or written: the exit status 2.
fn file_error(file: &str, message: &str, json: bool, docs: &mut Vec<String>) -> u8 {
    eprintln!("muss: {file}: {message}");
    if json {
        docs.push(format!(
            "{{\"file\":{},\"ok\":false,\"error\":{}}}",
            json_str(file),
            json_str(message)
        ));
    }
    2
}

fn parse(text: &str) -> Result<ParsedWork, Vec<SongIssue>> {
    parse_work(text, &WorkParseOptions::with_families(CORE_FAMILIES))
}

fn print_opts() -> WorkPrintOptions<'static> {
    WorkPrintOptions {
        hashes: true,
        families: CORE_FAMILIES,
    }
}

fn out(text: &str) -> Result<(), Fail> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|e| Fail(format!("standard output: {e}")))
}

/// Prints the JSON document of the files, one per run.
fn out_json(docs: &[String]) -> Result<(), Fail> {
    out(&format!("[{}]\n", docs.join(",")))
}

fn check(o: &Options) -> Result<u8, Fail> {
    let mut code = 0;
    let mut docs = Vec::new();
    for file in &o.files {
        let source = match read(file) {
            Ok(source) => source,
            Err(message) => {
                code = code.max(file_error(file, &message, o.json, &mut docs));
                continue;
            }
        };
        let (ok, issues) = match parse(&source) {
            Ok(p) => (true, p.warnings),
            Err(issues) => (false, issues),
        };
        if !ok {
            code = code.max(1);
        }
        if o.json {
            docs.push(format!(
                "{{\"file\":{},\"ok\":{ok},\"issues\":{}}}",
                json_str(file),
                json_issues(&issues)
            ));
        } else {
            let mut text = String::new();
            for i in &issues {
                let _ = writeln!(text, "{file}:{}", i.line_text());
            }
            out(&text)?;
        }
    }
    if o.json {
        out_json(&docs)?;
    }
    Ok(code)
}

fn issue_report(file: &str, issues: &[SongIssue]) {
    for i in issues {
        eprintln!("{file}:{}", i.line_text());
    }
}

fn fmt(o: &Options) -> Result<u8, Fail> {
    let mut code = 0;
    let mut docs = Vec::new();
    for file in &o.files {
        let source = match read(file) {
            Ok(source) => source,
            Err(message) => {
                code = code.max(file_error(file, &message, o.json, &mut docs));
                continue;
            }
        };
        let printed = match parse(&source) {
            Ok(p) => print_work(&p.work, &print_opts()),
            Err(issues) => {
                code = code.max(1);
                if o.json {
                    docs.push(format!(
                        "{{\"file\":{},\"ok\":false,\"issues\":{}}}",
                        json_str(file),
                        json_issues(&issues)
                    ));
                } else {
                    issue_report(file, &issues);
                }
                continue;
            }
        };
        let canonical = printed == source;
        if o.write && !canonical {
            if let Err(e) = std::fs::write(file, &printed) {
                code = code.max(file_error(file, &e.to_string(), o.json, &mut docs));
                continue;
            }
        }
        if o.check && !canonical {
            code = code.max(1);
        }
        if o.json {
            let mut doc = format!(
                "{{\"file\":{},\"ok\":true,\"canonical\":{canonical}",
                json_str(file)
            );
            if o.write {
                let _ = write!(doc, ",\"written\":{}", !canonical);
            } else if !o.check {
                let _ = write!(doc, ",\"text\":{}", json_str(&printed));
            }
            doc.push('}');
            docs.push(doc);
        } else if o.check || o.write {
            if !canonical {
                out(&format!("{file}\n"))?;
            }
        } else {
            out(&printed)?;
        }
    }
    if o.json {
        out_json(&docs)?;
    }
    Ok(code)
}

fn hash(o: &Options) -> Result<u8, Fail> {
    let file = &o.files[0];
    let source = match read(file) {
        Ok(source) => source,
        Err(message) => {
            eprintln!("muss: {file}: {message}");
            return Ok(2);
        }
    };
    let parsed = match parse(&source) {
        Ok(p) => p,
        Err(issues) => {
            if o.json {
                out(&format!(
                    "{{\"file\":{},\"ok\":false,\"issues\":{}}}\n",
                    json_str(file),
                    json_issues(&issues)
                ))?;
            } else {
                issue_report(file, &issues);
            }
            return Ok(1);
        }
    };
    let work = &parsed.work;
    let hashes = work_hashes(work, CORE_FAMILIES);
    let rows: Vec<(&str, String, &str)> = work
        .arrangements
        .iter()
        .zip(&hashes.arrangements)
        .map(|(a, h)| {
            let rev = arrangement(work, &a.id)
                .map(|s| skeleton_rev(&s))
                .unwrap_or_default();
            (a.id.as_str(), rev, h.as_str())
        })
        .collect();
    let mut text = String::new();
    if o.json {
        // As the corpus writes `*.facts.json`: two spaces, one key per line.
        text.push_str("{\n  \"arrangements\": [");
        for (k, (id, rev, h)) in rows.iter().enumerate() {
            text.push_str(if k == 0 { "\n" } else { ",\n" });
            let _ = write!(
                text,
                "    {{\n      \"id\": {},\n      \"rev\": {},\n      \"hash\": {}\n    }}",
                json_str(id),
                json_str(rev),
                json_str(h)
            );
        }
        text.push_str(if rows.is_empty() { "],\n" } else { "\n  ],\n" });
        let _ = writeln!(text, "  \"hash\": {}\n}}", json_str(&hashes.file));
    } else {
        for (id, rev, h) in &rows {
            let _ = writeln!(text, "{id} {rev} {h}");
        }
        let _ = writeln!(text, "file {}", hashes.file);
    }
    out(&text)?;
    Ok(0)
}

/// A JSON string literal.
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Issues as JSON: `[{ line, col, length, severity, code, args }]`, arguments sorted by name.
fn json_issues(issues: &[SongIssue]) -> String {
    let rows: Vec<String> = issues
        .iter()
        .map(|i| {
            let mut args: Vec<&(String, ArgValue)> = i.args.0.iter().collect();
            args.sort_by(|a, b| a.0.cmp(&b.0));
            let args: Vec<String> = args
                .iter()
                .map(|(k, v)| {
                    let v = match v {
                        ArgValue::Int(n) => n.to_string(),
                        ArgValue::Text(s) => json_str(s),
                    };
                    format!("{}:{v}", json_str(k))
                })
                .collect();
            format!(
                "{{\"line\":{},\"col\":{},\"length\":{},\"severity\":{},\"code\":{},\"args\":{{{}}}}}",
                i.line,
                i.col,
                i.length,
                json_str(i.severity.as_str()),
                json_str(i.code.as_str()),
                args.join(",")
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}
