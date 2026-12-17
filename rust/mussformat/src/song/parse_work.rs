//! `parse_work(text)` — from a `muss` text to the model of the work:
//!
//! 1. lexis of the whole text: size, BOM, NFC, line ends;
//! 2. the first line: `muss N` — the major version only;
//! 3. lexis of the other lines, then the reader (syntax, with recovery);
//! 4. when the syntax is clean: the checks of the work (`follows` and the skeleton, tracks, levels,
//!    hashes) and [`check_song`] on every arrangement's projection.
//!
//! Never panics; every issue is data, sorted by line, column, code and arguments.
//!
//! **NFC.** The text is read in Unicode NFC. With the `nfc` feature the crate normalizes with the
//! `unicode-normalization` tables; a host may pass its own normalizer instead
//! ([`WorkParseOptions::normalize`]), which wins. Without both, nobody checks NFC: the text is read
//! as it is and `not-nfc` is never reported.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::check::check_song;
use super::codes::{SongIssue, SongIssueArgs, SongIssueCode, SongSeverity, compare_issues};
use super::family::SongFamily;
use super::lex::{SongSpans, lex_line, locate};
use super::print_work::{PrintOptions, print_arrangement, print_head, start_meter};
use super::project::{arrangement, chain_indices, frame_of};
use super::read::{DEFAULT_FAMILIES, WorkSource, family_in, read_muss};
use super::sha256::sha256;
use super::source::{SourceSpan, issue_at, span_of};
use super::types::{SONG_FORMAT, SongBar, WORK_LIMITS, WorkDoc, WorkEnd};
use crate::js;

/// A work that reads: the model, its warnings, and where things are.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedWork {
    /// The work.
    pub work: WorkDoc,
    /// The warnings, sorted.
    pub warnings: Vec<SongIssue>,
    /// Where things are.
    pub source: WorkSource,
}

/// The work and its warnings, or every issue (sorted).
pub type WorkResult = Result<ParsedWork, Vec<SongIssue>>;

/// A host's NFC normalizer.
pub type Normalizer<'a> = &'a dyn Fn(&str) -> String;

/// Options of [`parse_work`].
#[derive(Clone, Copy)]
pub struct WorkParseOptions<'a> {
    /// Families with a module (default: [`DEFAULT_FAMILIES`], `fretted`); others are read as opaque.
    pub families: &'a [&'a dyn SongFamily],
    /// The host's NFC normalization; when absent, the crate's own (feature `nfc`) or none.
    pub normalize: Option<Normalizer<'a>>,
}

impl Default for WorkParseOptions<'_> {
    fn default() -> Self {
        WorkParseOptions {
            families: DEFAULT_FAMILIES,
            normalize: None,
        }
    }
}

impl<'a> WorkParseOptions<'a> {
    /// The options with these family modules.
    pub fn with_families(families: &'a [&'a dyn SongFamily]) -> Self {
        WorkParseOptions {
            families,
            normalize: None,
        }
    }
}

/// The lines of a text: split at LF or CR LF (a lone CR stays, a control character).
pub(crate) fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        if let Some(l) = line.strip_suffix('\r') {
            *line = l;
        }
    }
    lines
}

/// `^muss[ \t]+([1-9]\d{0,5})[ \t]*$`: the version and its byte offset.
fn header_version(first: &str) -> Option<(usize, &str)> {
    let rest = first.strip_prefix("muss")?;
    let digits_at = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    if digits_at == 0 {
        return None;
    }
    let digits_and_tail = &rest[digits_at..];
    let digits_len = digits_and_tail
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    let digits = &digits_and_tail[..digits_len];
    let tail = &digits_and_tail[digits_len..];
    if !(1..=6).contains(&digits_len)
        || digits.starts_with('0')
        || !tail.bytes().all(|c| c == b' ' || c == b'\t')
    {
        return None;
    }
    Some((4 + digits_at, digits))
}

fn normalize(text: &str, opts: &WorkParseOptions<'_>) -> Option<String> {
    if let Some(f) = opts.normalize {
        return Some(f(text));
    }
    #[cfg(feature = "nfc")]
    {
        use unicode_normalization::UnicodeNormalization;
        if unicode_normalization::is_nfc(text) {
            return Some(String::from(text));
        }
        Some(text.nfc().collect())
    }
    #[cfg(not(feature = "nfc"))]
    {
        None
    }
}

/// The text in Unicode NFC: `é` typed as `e` + U+0301 is the same letter, the same hash. Not in
/// NFC: one warning at the first line that changes, and the text is read in NFC.
fn nfc(text: &str, issues: &mut Vec<SongIssue>, opts: &WorkParseOptions<'_>) -> String {
    let Some(normal) = normalize(text, opts) else {
        return String::from(text);
    };
    if normal == text {
        return normal;
    }
    let lines = split_lines(text);
    if let Some((n, line)) = lines
        .iter()
        .enumerate()
        .find(|(_, l)| normalize(l, opts).is_some_and(|x| x != **l))
    {
        issues.push(issue_at(
            SongIssueCode::NotNfc,
            span_of(n + 1, line, 0, line.len()),
            SongIssueArgs::new(),
            None,
        ));
    }
    normal
}

fn failed(mut issues: Vec<SongIssue>) -> WorkResult {
    issues.sort_by(compare_issues);
    Err(issues)
}

/// Reads a `muss` text.
pub fn parse_work(text: &str, opts: &WorkParseOptions<'_>) -> WorkResult {
    let families = opts.families;
    let bytes = text.len();
    if bytes > WORK_LIMITS.bytes {
        return failed(alloc::vec![issue_at(
            SongIssueCode::TooLarge,
            SourceSpan {
                line: 1,
                col: 1,
                length: 1
            },
            SongIssueArgs::new()
                .with("bytes", bytes)
                .with("limit", WORK_LIMITS.bytes),
            None,
        )]);
    }
    let mut issues: Vec<SongIssue> = Vec::new();
    let body = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let normal = nfc(body, &mut issues, opts);
    let lines = split_lines(&normal);
    let first = lines[0];
    let first_span = span_of(1, first, 0, first.len());
    let Some((at, digits)) = header_version(first) else {
        return failed(alloc::vec![issue_at(
            SongIssueCode::BadHeader,
            first_span,
            SongIssueArgs::new(),
            Some(format!("muss {SONG_FORMAT}")),
        )]);
    };
    let version: u32 = digits.parse().unwrap_or(u32::MAX);
    if version > SONG_FORMAT {
        return failed(alloc::vec![issue_at(
            SongIssueCode::UnsupportedVersion,
            span_of(1, first, at, at + digits.len()),
            SongIssueArgs::new()
                .with("file", version)
                .with("reader", SONG_FORMAT),
            None,
        )]);
    }

    let clean: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            if n == 0 {
                String::from(*line)
            } else {
                lex_line(line, n + 1, &mut issues)
            }
        })
        .collect();
    let read = read_muss(&clean, &mut issues, families);
    let has_error = |issues: &[SongIssue]| issues.iter().any(|i| i.severity == SongSeverity::Error);
    let Some(work) = read.work.filter(|_| !has_error(&issues)) else {
        return failed(issues);
    };
    check_work(&work, &read.source, families, &mut issues);
    issues.sort_by(compare_issues);
    if has_error(&issues) {
        Err(issues)
    } else {
        Ok(ParsedWork {
            work,
            warnings: issues,
            source: read.source,
        })
    }
}

/// Issues of the work checks, each place and code reported once (a section inherited by several
/// arrangements is reported once).
struct Once<'a> {
    issues: &'a mut Vec<SongIssue>,
    seen: Vec<(usize, usize, SongIssueCode, SongIssueArgs)>,
}

impl Once<'_> {
    fn at(&mut self, code: SongIssueCode, span: SourceSpan, args: SongIssueArgs) {
        let key = (span.line, span.col, code, args.clone());
        if self.seen.contains(&key) {
            return;
        }
        self.seen.push(key);
        self.issues.push(issue_at(code, span, args, None));
    }
}

/// The checks across arrangements, then the music of each projection, then the hashes.
fn check_work(
    work: &WorkDoc,
    source: &WorkSource,
    families: &[&dyn SongFamily],
    issues: &mut Vec<SongIssue>,
) {
    let mut io = Once {
        issues,
        seen: Vec::new(),
    };
    let scale = work.meta.level_scale.unwrap_or(5);

    for (ti, t) in work.tracks.iter().enumerate() {
        if !work.arrangements.iter().any(|a| a.track == t.id) {
            if let Some(src) = source.tracks.get(ti) {
                io.at(
                    SongIssueCode::UnusedTrack,
                    src.header,
                    SongIssueArgs::new().with("track", t.id.as_str()),
                );
            }
        }
    }

    for (ai, a) in work.arrangements.iter().enumerate() {
        let Some(src) = source.arrangements.get(ai) else {
            continue;
        };
        if let Some(level) = a.level.filter(|l| *l > scale) {
            if let Some(span) = src.keys.get("level") {
                io.at(
                    SongIssueCode::LevelAboveScale,
                    *span,
                    SongIssueArgs::new()
                        .with("level", level)
                        .with("scale", scale),
                );
            }
        }
        let before = io.issues.len();
        if a.follows.is_some() {
            check_skeleton(work, source, ai, &mut io);
        }
        // A broken skeleton is reported alone: the projection would mix sections that do not fit.
        if io.issues.len() > before {
            continue;
        }

        // The music of the projection; each section is located in the arrangement that wrote it.
        let Some(song) = arrangement(work, &a.id) else {
            continue;
        };
        let chain = chain_indices(work, &a.id);
        let Some(&root) = chain.last() else { continue };
        let track_index = work.tracks.iter().position(|t| t.id == a.track);
        let section_source = |id: &str| {
            let wi = *chain
                .iter()
                .find(|&&x| work.arrangements[x].sections.iter().any(|y| y.id == id))?;
            let si = work.arrangements[wi]
                .sections
                .iter()
                .position(|y| y.id == id)?;
            source.arrangements.get(wi)?.sections.get(si).cloned()
        };
        let Some(sections) = song
            .sections
            .iter()
            .map(|s| section_source(&s.id))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let (Some(root_src), Some(track_src)) = (
            source.arrangements.get(root),
            track_index.and_then(|i| source.tracks.get(i)),
        ) else {
            continue;
        };
        let spans = SongSpans {
            header: source.header,
            meta: source.meta.clone(),
            track: track_src.keys.clone(),
            sections,
            form: root_src.form,
            form_ids: root_src.form_ids.clone(),
        };
        let family = family_in(families, &song.track.family);
        for p in check_song(&song, family) {
            io.at(p.code, locate(&p.at, &spans), p.args);
        }
    }

    let hashes = work_hashes(work, families);
    for (ai, a) in work.arrangements.iter().enumerate() {
        let (Some(hash), Some(actual)) = (&a.hash, hashes.arrangements.get(ai)) else {
            continue;
        };
        if hash.starts_with("sha256-") && hash != actual {
            if let Some(span) = source.arrangements.get(ai).and_then(|s| s.keys.get("hash")) {
                io.at(
                    SongIssueCode::HashMismatch,
                    *span,
                    SongIssueArgs::new()
                        .with("arrangement", a.id.as_str())
                        .with("expected", hash.as_str())
                        .with("actual", actual.as_str()),
                );
            }
        }
    }
    if let Some(file_hash) = work.end.as_ref().and_then(|e| e.hash.as_ref()) {
        if file_hash.starts_with("sha256-") && *file_hash != hashes.file {
            if let Some(span) = source.end.as_ref().and_then(|e| e.keys.get("hash")) {
                io.at(
                    SongIssueCode::HashMismatch,
                    *span,
                    SongIssueArgs::new()
                        .with("expected", file_hash.as_str())
                        .with("actual", hashes.file.as_str()),
                );
            }
        }
    }
}

/// The hashes of a work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkHashes {
    /// Of every arrangement: `sha256-…` of its canonical print without the hash lines.
    pub arrangements: Vec<String>,
    /// Of the file: of the head followed by the arrangement hashes.
    pub file: String,
}

/// The hashes of a work: of every arrangement — SHA-256 of its canonical print without the hash
/// lines — and of the file — of the head followed by the arrangement hashes.
pub fn work_hashes(work: &WorkDoc, families: &[&dyn SongFamily]) -> WorkHashes {
    let opts = PrintOptions {
        hashes: false,
        families,
    };
    let arrangements: Vec<String> = work
        .arrangements
        .iter()
        .map(|a| {
            let text = print_arrangement(work, a, start_meter(work, a), &opts).join("\n");
            format!("sha256-{}", sha256(&text))
        })
        .collect();
    let mut head = print_head(work);
    head.extend(arrangements.iter().cloned());
    WorkHashes {
        file: format!("sha256-{}", sha256(&head.join("\n"))),
        arrangements,
    }
}

/// The work with its hashes written: a generator stamps them, the reader checks them, never by hand.
/// Printed, it reads back to itself.
pub fn with_hashes(work: &WorkDoc, families: &[&dyn SongFamily]) -> WorkDoc {
    let h = work_hashes(work, families);
    let mut out = work.clone();
    for (a, hash) in out.arrangements.iter_mut().zip(h.arrangements) {
        a.hash = Some(hash);
    }
    out.end = Some(WorkEnd { hash: Some(h.file) });
    out
}

/// A follower repeats its leader's skeleton: sections in order, bar counts, bar frames.
fn check_skeleton(work: &WorkDoc, source: &WorkSource, ai: usize, io: &mut Once<'_>) {
    let a = &work.arrangements[ai];
    let Some(src) = source.arrangements.get(ai) else {
        return;
    };
    let Some(lead) = a.follows.as_ref().and_then(|f| arrangement(work, f)) else {
        return;
    };
    let ids: Vec<&str> = lead.sections.iter().map(|s| s.id.as_str()).collect();
    let mut last: isize = -1;
    for (si, s) in a.sections.iter().enumerate() {
        let Some(ssrc) = src.sections.get(si) else {
            continue;
        };
        let k = ids
            .iter()
            .position(|id| *id == s.id)
            .map_or(-1, |k| k as isize);
        let section = || SongIssueArgs::new().with("section", s.id.as_str());
        if k <= last {
            io.at(SongIssueCode::SkeletonSections, ssrc.header, section());
            continue;
        }
        last = k;
        let ls = &lead.sections[k as usize];
        if s.swing.is_some() && s.swing != ls.swing {
            let span = ssrc.attrs.get("swing").copied().unwrap_or(ssrc.header);
            io.at(
                SongIssueCode::SkeletonFrame,
                span,
                section().with("bar", 0u32).with("attr", "swing"),
            );
        }
        if s.bars.len() != ls.bars.len() {
            io.at(
                SongIssueCode::SkeletonBars,
                ssrc.header,
                section()
                    .with("actual", s.bars.len())
                    .with("expected", ls.bars.len()),
            );
            continue;
        }
        for (bi, b) in s.bars.iter().enumerate() {
            let Some(attr) = frame_diff(b, &ls.bars[bi]) else {
                continue;
            };
            let Some(bsrc) = ssrc.bars.get(bi) else {
                continue;
            };
            let span = bsrc.attrs.get(attr).copied().unwrap_or(bsrc.start);
            io.at(
                SongIssueCode::SkeletonFrame,
                span,
                section().with("bar", bi + 1).with("attr", attr),
            );
        }
    }
    let chain = chain_indices(work, &a.id);
    for id in &ids {
        if a.sections.iter().any(|s| s.id == *id) {
            continue;
        }
        let Some(&wi) = chain
            .iter()
            .find(|&&x| work.arrangements[x].sections.iter().any(|s| s.id == *id))
        else {
            continue;
        };
        let writer = &work.arrangements[wi];
        if writer.track != a.track || writer.notation != a.notation {
            io.at(
                SongIssueCode::InheritMismatch,
                src.header,
                SongIssueArgs::new().with("section", *id),
            );
        }
    }
}

/// The first frame attribute where two bars differ, by the name it is written with.
fn frame_diff(a: &SongBar, b: &SongBar) -> Option<&'static str> {
    if frame_of(a) == frame_of(b) {
        return None;
    }
    Some(if a.repeat_start != b.repeat_start {
        "repeat-start"
    } else if a.repeat_end != b.repeat_end {
        "repeat-end"
    } else if a.ending != b.ending {
        "ending"
    } else if a.tempo != b.tempo {
        "tempo"
    } else if a.swing.map(js::number) != b.swing.map(js::number) {
        "swing"
    } else {
        "meter"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_lines_like_the_reference() {
        assert_eq!(split_lines("a\r\nb\nc\r"), ["a", "b", "c\r"]);
        assert_eq!(split_lines("a\r\r\nb"), ["a\r", "b"]);
        assert_eq!(split_lines(""), [""]);
    }

    #[test]
    fn reads_the_header() {
        assert_eq!(header_version("muss 1"), Some((5, "1")));
        assert_eq!(header_version("muss\t 12 \t"), Some((6, "12")));
        for bad in [
            "muss",
            "muss1",
            "muss 01",
            "muss 1.0",
            "MUSS 1",
            "muss 1234567",
            "muss 1 x",
        ] {
            assert_eq!(header_version(bad), None, "{bad}");
        }
    }
}
