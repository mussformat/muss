//! Line-level pieces shared by the readers: key lines, section headers, the form line, trailing
//! comments. Each reports its issues and never fails. Offsets are bytes of the line.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};
use super::source::{SourceSpan, issue_at, span_of};
use super::types::{SECTION_ROLES, SONG_LIMITS, SectionOrigin, SongRef};
use super::values::{RefStyle, is_name, is_slug, parse_decimal, parse_origin, parse_song_ref};

/// Section attributes that need a value.
pub const KNOWN_SECTION_ATTRS: [&str; 4] = ["role", "strum", "swing", "origin"];
/// Bar attributes that are not allowed on a section line.
pub const BAR_ONLY: [&str; 3] = ["meter", "tempo", "ending"];

/// SPACE or TAB.
pub(crate) fn is_blank(c: Option<&u8>) -> bool {
    matches!(c, Some(b' ' | b'\t'))
}

/// Offset of the first non-blank byte (or the length).
pub fn indent_of(text: &str) -> usize {
    text.bytes()
        .take_while(|&c| c == b' ' || c == b'\t')
        .count()
}

/// End of the text without trailing blanks.
pub fn end_of(text: &str) -> usize {
    text.trim_end_matches([' ', '\t']).len()
}

/// A line `key: value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyLine {
    /// The key.
    pub key: String,
    /// The value up to the end of the line, blanks trimmed; may be empty here.
    pub value: String,
    /// The line, from 1.
    pub line: usize,
    /// Where the key is.
    pub key_span: SourceSpan,
    /// Where the value is.
    pub value_span: SourceSpan,
    /// Byte offset of the value in the raw line.
    pub value_at: usize,
    /// The raw line.
    pub raw: String,
}

/// `key: value` (`^[ \t]*[a-z][a-z0-9-]*[ \t]*:`), or `None`.
pub fn key_line(raw: &str, line: usize) -> Option<KeyLine> {
    let b = raw.as_bytes();
    let key_at = indent_of(raw);
    if !b.get(key_at).is_some_and(u8::is_ascii_lowercase) {
        return None;
    }
    let mut k = key_at + 1;
    while b
        .get(k)
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
    {
        k += 1;
    }
    let key = &raw[key_at..k];
    while is_blank(b.get(k)) {
        k += 1;
    }
    if b.get(k) != Some(&b':') {
        return None;
    }
    let mut value_at = k + 1;
    while is_blank(b.get(value_at)) {
        value_at += 1;
    }
    let end = value_at.max(end_of(raw));
    Some(KeyLine {
        key: key.into(),
        value: raw[value_at..end].into(),
        line,
        key_span: span_of(line, raw, key_at, key_at + key.len()),
        value_span: span_of(line, raw, value_at, end),
        value_at,
        raw: raw.into(),
    })
}

/// A bar line as read, with the lyric lines under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawBar {
    /// The line, from 1.
    pub line: usize,
    /// The text.
    pub text: String,
    /// The lyric lines `"` under the bar: line and text.
    pub lyrics: Vec<(usize, String)>,
}

/// A section header as read, and its bars.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawSection {
    /// The line, from 1.
    pub line: usize,
    /// The span of the word `section`.
    pub header: SourceSpan,
    /// The id (empty when the header is broken).
    pub id: String,
    /// The quoted name.
    pub name: Option<String>,
    /// `role=`.
    pub role: Option<String>,
    /// `ring`.
    pub ring: bool,
    /// `strum=`.
    pub strum: Option<String>,
    /// `swing=`.
    pub swing: Option<f64>,
    /// `origin=`.
    pub origin: Option<SectionOrigin>,
    /// Unknown attributes.
    pub extra: BTreeMap<String, String>,
    /// Where each attribute is.
    pub attrs: BTreeMap<String, SourceSpan>,
    /// The bar lines.
    pub bars: Vec<RawBar>,
}

/// `v` when it is in `min…max`.
pub fn in_range(v: Option<u32>, min: u32, max: u32) -> Option<u32> {
    v.filter(|v| (min..=max).contains(v))
}

/// Pieces of `text` split by runs of blanks (`text.split(/[ \t]+/)`).
pub(crate) fn split_blanks(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        match rest.find([' ', '\t']) {
            Some(k) => {
                out.push(&rest[..k]);
                rest = rest[k..].trim_start_matches([' ', '\t']);
                if rest.is_empty() {
                    out.push("");
                    return out;
                }
            }
            None => {
                out.push(rest);
                return out;
            }
        }
    }
}

/// References separated by blanks, all well formed.
pub fn parse_refs(text: &str, style: RefStyle) -> Option<Vec<SongRef>> {
    split_blanks(text)
        .into_iter()
        .map(|r| parse_song_ref(r, style))
        .collect()
}

struct Header<'a> {
    raw: &'a str,
    line: usize,
    end: usize,
    i: usize,
    issues: &'a mut Vec<SongIssue>,
}

impl Header<'_> {
    fn at(
        &mut self,
        code: SongIssueCode,
        s: usize,
        e: usize,
        args: SongIssueArgs,
        hint: Option<&str>,
    ) {
        let issue = issue_at(
            code,
            span_of(self.line, self.raw, s, e),
            args,
            hint.map(String::from),
        );
        self.issues.push(issue);
    }

    fn byte(&self) -> Option<&u8> {
        self.raw.as_bytes().get(self.i)
    }

    fn token(&mut self) -> &str {
        let s = self.i;
        while self.i < self.end && !is_blank(self.byte()) {
            self.i += 1;
        }
        &self.raw[s..self.i]
    }

    fn blanks(&mut self) {
        while is_blank(self.byte()) {
            self.i += 1;
        }
    }
}

/// `section ID ["Name"] {attr}` — attr is `key=value` or a bare flag. `from..end`: the bytes after
/// the word, before a trailing comment.
pub fn section_header(
    raw: &str,
    line: usize,
    word_span: SourceSpan,
    from: usize,
    end: usize,
    issues: &mut Vec<SongIssue>,
    refs: RefStyle,
) -> RawSection {
    let mut h = Header {
        raw,
        line,
        end,
        i: from,
        issues,
    };
    let empty = RawSection {
        line,
        header: word_span,
        ..RawSection::default()
    };
    let bad = |h: &mut Header<'_>, s: usize| {
        h.at(
            SongIssueCode::BadSectionHeader,
            s,
            (s + 1).max(end),
            SongIssueArgs::new(),
            Some("section verse \"Verse\""),
        );
        empty.clone()
    };
    let id_at = h.i;
    let id = String::from(h.token());
    if id.is_empty() {
        return bad(&mut h, id_at);
    }
    if !is_slug(&id) {
        let e = h.i;
        h.at(SongIssueCode::BadId, id_at, e, SongIssueArgs::new(), None);
    }
    h.blanks();
    let mut name = None;
    if h.byte() == Some(&b'"') {
        let open = h.i;
        let mut text = String::new();
        h.i += 1;
        loop {
            let Some(mut c) = raw.get(h.i..).and_then(|r| r.chars().next()) else {
                return bad(&mut h, open);
            };
            if c == '"' {
                break;
            }
            if c == '\\' {
                h.i += 1;
                match raw.get(h.i..).and_then(|r| r.chars().next()) {
                    Some(next) => c = next,
                    None => return bad(&mut h, open),
                }
            }
            text.push(c);
            h.i += c.len_utf8();
        }
        h.i += 1;
        if h.i < end && !is_blank(h.byte()) {
            let i = h.i;
            return bad(&mut h, i);
        }
        if text.is_empty() {
            let i = h.i;
            h.at(
                SongIssueCode::EmptyValue,
                open,
                i,
                SongIssueArgs::new().with("key", "name"),
                None,
            );
        }
        name = Some(text);
        h.blanks();
    }
    let mut out = RawSection {
        line,
        header: word_span,
        id,
        name,
        ..RawSection::default()
    };
    while h.i < end {
        let s = h.i;
        let tok = String::from(h.token());
        h.blanks();
        let (key, value) = match tok.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (tok.as_str(), None),
        };
        let vs = s + key.len() + 1;
        let te = s + tok.len();
        if !is_name(key) {
            return bad(&mut h, s);
        }
        let args = || SongIssueArgs::new().with("key", key);
        if out.attrs.contains_key(key) {
            h.at(
                SongIssueCode::DuplicateAttribute,
                s,
                s + key.len(),
                args(),
                None,
            );
            continue;
        }
        out.attrs.insert(key.into(), span_of(line, raw, s, te));
        if value == Some("") || (value.is_none() && KNOWN_SECTION_ATTRS.contains(&key)) {
            h.at(SongIssueCode::EmptyValue, s, te, args(), None);
            continue;
        }
        if BAR_ONLY.contains(&key) {
            h.at(
                SongIssueCode::MisplacedAttribute,
                s,
                s + key.len(),
                args(),
                None,
            );
            continue;
        }
        match (key, value) {
            ("role", Some(v)) => {
                if !SECTION_ROLES.contains(&v) {
                    h.at(
                        SongIssueCode::UnknownRole,
                        vs,
                        te,
                        SongIssueArgs::new().with("role", v),
                        None,
                    );
                }
                out.role = Some(v.into());
            }
            ("ring", _) => {
                if value.is_some() {
                    h.at(
                        SongIssueCode::BadSectionHeader,
                        s,
                        te,
                        SongIssueArgs::new(),
                        Some("ring"),
                    );
                }
                out.ring = true;
            }
            ("strum", Some(v)) => out.strum = Some(v.into()),
            ("swing", Some(v)) => {
                out.swing = parse_decimal(v);
                if !out.swing.is_some_and(|x| (0.5..=0.75).contains(&x)) {
                    h.at(
                        SongIssueCode::BadSwing,
                        vs,
                        te,
                        SongIssueArgs::new(),
                        Some("0.67"),
                    );
                }
            }
            ("origin", Some(v)) => {
                out.origin = parse_origin(v, refs);
                if out.origin.is_none() {
                    h.at(SongIssueCode::BadOrigin, vs, te, SongIssueArgs::new(), None);
                }
            }
            _ => {
                // An extension is kept silently.
                if !key.starts_with("x-") {
                    h.at(
                        SongIssueCode::UnknownAttribute,
                        s,
                        s + key.len(),
                        args(),
                        None,
                    );
                }
                out.extra
                    .insert(key.into(), value.unwrap_or_default().into());
            }
        }
    }
    out
}

/// A form entry: its id and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormEntry {
    /// The section id.
    pub id: String,
    /// Where it is.
    pub span: SourceSpan,
}

/// `form a b c [# comment]` — one line; `from..end`: the bytes after the word.
pub fn form_ids(
    raw: &str,
    line: usize,
    from: usize,
    end: usize,
    word_span: SourceSpan,
    out: &mut Vec<FormEntry>,
    issues: &mut Vec<SongIssue>,
) {
    let b = raw.as_bytes();
    let mut k = from;
    loop {
        while is_blank(b.get(k)) {
            k += 1;
        }
        if k >= b.len() || k >= end {
            break;
        }
        let s = k;
        while k < b.len() && !is_blank(b.get(k)) {
            k += 1;
        }
        let token = &raw[s..k];
        if token.starts_with('#') {
            break;
        }
        let span = span_of(line, raw, s, k);
        if !is_slug(token) {
            issues.push(issue_at(
                SongIssueCode::BadId,
                span,
                SongIssueArgs::new(),
                None,
            ));
        }
        out.push(FormEntry {
            id: token.into(),
            span,
        });
    }
    if out.is_empty() {
        issues.push(issue_at(
            SongIssueCode::EmptyForm,
            word_span,
            SongIssueArgs::new(),
            None,
        ));
    } else if out.len() > SONG_LIMITS.form_entries {
        issues.push(issue_at(
            SongIssueCode::FormTooLong,
            word_span,
            SongIssueArgs::new()
                .with("entries", out.len())
                .with("limit", SONG_LIMITS.form_entries),
            None,
        ));
    }
}

/// The trailing comment of a line: from a `#` after a blank to `end`, outside quotes —
/// `section a "Verse # 1" # comment`. `#` right after a character is text (`F#`, `origin=…#2`).
/// A bar and the form line have no quoted text (`quotes: false`).
pub fn trailing_comment(raw: &str, from: usize, end: usize, quotes: bool) -> Option<&str> {
    let b = raw.as_bytes();
    let end = end.min(b.len());
    let mut quoted = false;
    let mut k = from;
    while k < end {
        let c = b.get(k).copied();
        if quoted && c == Some(b'\\') {
            k += 1;
        } else if quotes && c == Some(b'"') {
            quoted = !quoted;
        } else if !quoted && c == Some(b'#') && k > from && is_blank(b.get(k - 1)) {
            return raw.get(k..end);
        }
        k += 1;
    }
    None
}

/// The end of a line's content before its trailing comment, blanks trimmed.
pub fn cut(raw: &str, end: usize, comment: Option<&str>) -> usize {
    let Some(comment) = comment else {
        return end;
    };
    let b = raw.as_bytes();
    let mut k = end.saturating_sub(comment.len());
    while k > 0 && is_blank(b.get(k - 1)) {
        k -= 1;
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_lines() {
        let kv = key_line("  tempo :  100  ", 3).unwrap();
        assert_eq!((kv.key.as_str(), kv.value.as_str()), ("tempo", "100"));
        assert_eq!(
            kv.key_span,
            SourceSpan {
                line: 3,
                col: 3,
                length: 5
            }
        );
        assert_eq!(
            kv.value_span,
            SourceSpan {
                line: 3,
                col: 12,
                length: 3
            }
        );
        assert_eq!(key_line("  key:", 1).unwrap().value, "");
        assert!(key_line("Key: v", 1).is_none());
        assert!(key_line("key v", 1).is_none());
    }

    #[test]
    fn trailing_comments() {
        let raw = "section a \"Verse # 1\" # comment";
        assert_eq!(trailing_comment(raw, 8, raw.len(), true), Some("# comment"));
        assert_eq!(
            trailing_comment(raw, 8, raw.len(), false),
            Some("# 1\" # comment")
        );
        assert_eq!(trailing_comment("| :4 F#4", 0, 8, false), None);
        let end = cut(raw, raw.len(), Some("# comment"));
        assert_eq!(&raw[..end], "section a \"Verse # 1\"");
    }

    #[test]
    fn splits_on_blank_runs() {
        assert_eq!(split_blanks("a  b\tc"), ["a", "b", "c"]);
        assert_eq!(split_blanks("a"), ["a"]);
        assert_eq!(split_blanks(""), [""]);
    }

    #[test]
    fn section_headers() {
        let mut issues = Vec::new();
        let raw = "section v \"A \\\"b\\\"\" role=verse ring swing=0.6 x-k=1 odd";
        let s = section_header(
            raw,
            1,
            SourceSpan::default(),
            8,
            raw.len(),
            &mut issues,
            RefStyle::Arrangement,
        );
        assert_eq!(s.name.as_deref(), Some("A \"b\""));
        assert_eq!(s.role.as_deref(), Some("verse"));
        assert!(s.ring);
        assert_eq!(s.swing, Some(0.6));
        assert_eq!(s.extra.get("odd").map(String::as_str), Some(""));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, SongIssueCode::UnknownAttribute);
    }
}
