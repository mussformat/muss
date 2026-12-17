//! The lexis of a `muss` text and the way back from the model to it: line length and control
//! characters, the size in UTF-8 bytes, and the place in the text a model path came from.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::check::{FormPlace, SongPath};
use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};
use super::read::SectionSource;
use super::source::{SourceSpan, issue_at, span_of};
use super::types::SONG_LIMITS;

/// Where one song (an arrangement's projection) is written: what [`locate`] maps a path to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SongSpans {
    /// The header line.
    pub header: SourceSpan,
    /// The keys of `meta`.
    pub meta: BTreeMap<String, SourceSpan>,
    /// The keys of the track.
    pub track: BTreeMap<String, SourceSpan>,
    /// Each section, where it is written.
    pub sections: Vec<SectionSource>,
    /// The form line.
    pub form: SourceSpan,
    /// Each entry of the form.
    pub form_ids: Vec<SourceSpan>,
}

/// A control character of the format: C0 but the TAB, DEL, C1, and the bidi embeddings, overrides
/// and isolates (Trojan Source).
pub fn is_control(c: char) -> bool {
    matches!(c,
        '\u{0000}'..='\u{0008}'
            | '\u{000A}'..='\u{001F}'
            | '\u{007F}'..='\u{009F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}')
}

/// Line length and control characters: the line is reported and neutralized, never dropped
/// silently. A line over the limit reads as empty; a control character as a SPACE.
pub fn lex_line(line: &str, n: usize, issues: &mut Vec<SongIssue>) -> String {
    let length = line.chars().count();
    if length > SONG_LIMITS.line_length {
        issues.push(issue_at(
            SongIssueCode::LineTooLong,
            SourceSpan {
                line: n,
                col: 1,
                length: 1,
            },
            SongIssueArgs::new()
                .with("length", length)
                .with("limit", SONG_LIMITS.line_length),
            None,
        ));
        return String::new();
    }
    if !line.chars().any(is_control) {
        return String::from(line);
    }
    let mut out = String::with_capacity(line.len());
    for (at, c) in line.char_indices() {
        if is_control(c) {
            let code = format!("U+{:04X}", u32::from(c));
            issues.push(issue_at(
                SongIssueCode::ControlChar,
                span_of(n, line, at, at + 1),
                SongIssueArgs::new().with("code", code),
                None,
            ));
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// The size of `text` in UTF-8 bytes.
pub fn utf8_length(text: &str) -> usize {
    text.len()
}

/// A model path → the place in the text it came from (the header when the path leads nowhere).
pub fn locate(at: &SongPath, src: &SongSpans) -> SourceSpan {
    let fallback = src.header;
    if let Some(form) = at.form {
        return match form {
            FormPlace::Line => src.form,
            FormPlace::Entry(k) => src.form_ids.get(k).copied().unwrap_or(src.form),
        };
    }
    if let Some(track) = &at.track {
        return src.track.get(track).copied().unwrap_or(fallback);
    }
    let Some(section) = at.section.and_then(|s| src.sections.get(s)) else {
        return fallback;
    };
    let Some(bar_index) = at.bar else {
        return at
            .attr
            .as_ref()
            .and_then(|a| section.attrs.get(a))
            .copied()
            .unwrap_or(section.header);
    };
    let Some(bar) = section.bars.get(bar_index) else {
        return section.header;
    };
    if let Some(beat) = at.beat {
        if let Some(span) = at
            .voice
            .and_then(|v| bar.beats.get(v))
            .and_then(|v| v.get(beat))
        {
            return *span;
        }
        return bar.start;
    }
    at.attr
        .as_ref()
        .and_then(|a| bar.attrs.get(a))
        .copied()
        .unwrap_or(bar.start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutralizes_control_characters() {
        let mut issues = Vec::new();
        let out = lex_line("a\u{7}b\u{202E}c\r", 3, &mut issues);
        assert_eq!(out, "a b c ");
        let lines: Vec<String> = issues.iter().map(SongIssue::line_text).collect();
        assert_eq!(
            lines,
            [
                "3:2:1 error control-char code=U+0007",
                "3:4:1 error control-char code=U+202E",
                "3:6:1 error control-char code=U+000D"
            ]
        );
    }

    #[test]
    fn refuses_long_lines() {
        let mut issues = Vec::new();
        assert_eq!(lex_line(&"é".repeat(2001), 2, &mut issues), "");
        assert_eq!(
            issues[0].line_text(),
            "2:1:1 error line-too-long length=2001 limit=2000"
        );
        assert_eq!(
            lex_line(&"é".repeat(2000), 2, &mut Vec::new()),
            "é".repeat(2000)
        );
    }
}
