//! The words of a bar: lines `"` under a bar line, each one a layer (`lyrics` block of the head) and
//! a sounding of the bar (`"2` — the second time it sounds). Tokens are kept as written: a syllable
//! (`Qui-`, `some=`, `a~b`, `\_`), `_` (melisma), `*` (a note without a syllable), `/` and `//` (end
//! of a verse line, of a stanza). `:N` at the start of a token is reserved.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};
use super::read_lines::{end_of, indent_of, is_blank};
use super::source::{issue_at, span_of};
use super::types::LyricLine;

fn is_stanza(text: &str) -> bool {
    let b = text.as_bytes();
    matches!(b.len(), 1 | 2)
        && (b'1'..=b'9').contains(&b[0])
        && b[1..].iter().all(u8::is_ascii_digit)
}

/// `[a-z][a-z0-9]*(?:-[a-z0-9]+)*`.
fn is_layer_id(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_lowercase()
        && !text.ends_with('-')
        && !text.contains("--")
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// `"`, `"2`, `"ru-latn`, `"ru-latn.1`: the layer and the stanza of a tag, or `None` when it is not
/// one.
fn read_tag(tag: &str) -> Option<(Option<&str>, Option<&str>)> {
    if tag.is_empty() {
        return Some((None, None));
    }
    if tag.as_bytes()[0].is_ascii_digit() {
        return is_stanza(tag).then_some((None, Some(tag)));
    }
    let (layer, stanza) = match tag.split_once('.') {
        Some((l, s)) => (l, Some(s)),
        None => (tag, None),
    };
    (is_layer_id(layer) && stanza.is_none_or(is_stanza)).then_some((Some(layer), stanza))
}

/// Reads a lyric line; `None` (and an issue) when it is broken. `layers`: the ids, in order.
pub fn read_lyric_line(
    raw: &str,
    line: usize,
    layers: &[String],
    issues: &mut Vec<SongIssue>,
) -> Option<LyricLine> {
    let b = raw.as_bytes();
    let start = indent_of(raw);
    let end = end_of(raw);
    let mut i = start + 1;
    while i < end && !is_blank(b.get(i)) {
        i += 1;
    }
    let Some((tag_layer, stanza)) = raw.get(start + 1..i).and_then(read_tag) else {
        issues.push(issue_at(
            SongIssueCode::BadLyricTag,
            span_of(line, raw, start, i),
            SongIssueArgs::new(),
            Some("\"2".into()),
        ));
        return None;
    };
    let layer = match tag_layer.or(layers.first().map(String::as_str)) {
        Some(l) if layers.iter().any(|x| x == l) => String::from(l),
        _ => {
            issues.push(issue_at(
                SongIssueCode::UnknownLyrics,
                span_of(line, raw, start, i),
                SongIssueArgs::new().with("layer", tag_layer.unwrap_or("\"")),
                Some("lyrics".into()),
            ));
            return None;
        }
    };
    let mut tokens: Vec<String> = Vec::new();
    while i < end {
        while is_blank(b.get(i)) {
            i += 1;
        }
        let at = i;
        while i < end && !is_blank(b.get(i)) {
            i += 1;
        }
        let token = &raw[at..i];
        if !good_token(token) {
            issues.push(issue_at(
                SongIssueCode::BadLyricToken,
                span_of(line, raw, at, i),
                SongIssueArgs::new().with("token", token),
                None,
            ));
            return None;
        }
        tokens.push(token.into());
    }
    Some(LyricLine {
        layer,
        stanza: stanza.and_then(|s| s.parse().ok()),
        tokens,
    })
}

/// A syllable, or one of `_ * / //`; `:N` is reserved, a lone `-`/`=` is no syllable, an escape
/// needs a character after it.
fn good_token(token: &str) -> bool {
    if ["_", "*", "/", "//"].contains(&token) {
        return true;
    }
    let b = token.as_bytes();
    if (b.first() == Some(&b':') && b.get(1).is_some_and(u8::is_ascii_digit))
        || token == "-"
        || token == "="
    {
        return false;
    }
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            i += 1;
            if i == b.len() {
                return false;
            }
        }
        i += 1;
    }
    true
}

/// `"` + tag + tokens; the default layer (the first one) is written without its id.
pub fn print_lyric_line(l: &LyricLine, default_layer: Option<&str>) -> String {
    let layer = if Some(l.layer.as_str()) == default_layer {
        ""
    } else {
        l.layer.as_str()
    };
    let tag = match l.stanza {
        None => String::from(layer),
        Some(s) if layer.is_empty() => format!("{s}"),
        Some(s) => format!("{layer}.{s}"),
    };
    let mut out = format!("\"{tag}");
    for t in &l.tokens {
        out.push(' ');
        out.push_str(t);
    }
    out
}

/// The canonical order: layers as declared, a line without a stanza first, then by stanza.
pub fn compare_lyric_lines(layers: &[String], a: &LyricLine, b: &LyricLine) -> Ordering {
    let index = |l: &LyricLine| -> i64 {
        layers
            .iter()
            .position(|x| *x == l.layer)
            .map_or(-1, |p| p as i64)
    };
    index(a)
        .cmp(&index(b))
        .then(a.stanza.unwrap_or(0).cmp(&b.stanza.unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn layers() -> Vec<String> {
        vec!["en".into(), "ru-latn".into()]
    }

    #[test]
    fn reads_tags_and_tokens() {
        let mut issues = Vec::new();
        let l = read_lyric_line(
            "  \"ru-latn.2 Qui- some= _ * / // \\_",
            4,
            &layers(),
            &mut issues,
        )
        .unwrap();
        assert_eq!(l.layer, "ru-latn");
        assert_eq!(l.stanza, Some(2));
        assert_eq!(l.tokens.len(), 7);
        let d = read_lyric_line("\"12 la", 4, &layers(), &mut issues).unwrap();
        assert_eq!((d.layer.as_str(), d.stanza), ("en", Some(12)));
        assert!(issues.is_empty());
        assert_eq!(
            print_lyric_line(&l, Some("en")),
            "\"ru-latn.2 Qui- some= _ * / // \\_"
        );
        assert_eq!(print_lyric_line(&d, Some("en")), "\"12 la");
    }

    #[test]
    fn refuses_broken_lines() {
        for (text, code) in [
            ("\"0 la", SongIssueCode::BadLyricTag),
            ("\"100 la", SongIssueCode::BadLyricTag),
            ("\"en.0 la", SongIssueCode::BadLyricTag),
            ("\"En la", SongIssueCode::BadLyricTag),
            ("\"fr la", SongIssueCode::UnknownLyrics),
            ("\" :4", SongIssueCode::BadLyricToken),
            ("\" -", SongIssueCode::BadLyricToken),
            ("\" a\\", SongIssueCode::BadLyricToken),
        ] {
            let mut issues = Vec::new();
            assert!(
                read_lyric_line(text, 1, &layers(), &mut issues).is_none(),
                "{text}"
            );
            assert_eq!(issues[0].code, code, "{text}");
        }
        let mut issues = Vec::new();
        assert!(read_lyric_line("\" la", 1, &[], &mut issues).is_none());
        assert_eq!(issues[0].line_text(), "1:1:1 error unknown-lyrics layer=\"");
    }
}
