//! Places in the text and issues at them.

use alloc::string::String;

use super::codes::{SongIssue, SongIssueArgs, SongIssueCode};

/// A place in the text: line from 1, column and length in code points (length ≥ 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SourceSpan {
    /// From 1.
    pub line: usize,
    /// From 1, in code points.
    pub col: usize,
    /// ≥ 1, in code points.
    pub length: usize,
}

/// The span of the bytes `start..end` of `text` on line `line`: byte offsets in, code points out.
/// Total: an offset inside a character or past the end counts what lies before it; the length is at
/// least 1.
pub fn span_of(line: usize, text: &str, start: usize, end: usize) -> SourceSpan {
    let mut col = 0;
    let mut length = 0;
    for (i, _) in text.char_indices() {
        if i < start {
            col += 1;
        } else if i < end {
            length += 1;
        } else {
            break;
        }
    }
    SourceSpan {
        line,
        col: col + 1,
        length: length.max(1),
    }
}

/// An issue of `code` at `at`.
pub fn issue_at(
    code: SongIssueCode,
    at: SourceSpan,
    args: SongIssueArgs,
    hint: Option<String>,
) -> SongIssue {
    SongIssue {
        severity: code.severity(),
        code,
        line: at.line,
        col: at.col,
        length: at.length,
        args,
        hint,
    }
}

/// A recoverable failure inside one line: the reader reports it and goes on with the next line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineFail {
    /// What is reported.
    pub issue: SongIssue,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_count_code_points() {
        let t = "a\u{1F3B8}b\tc";
        assert_eq!(
            span_of(1, t, 0, 1),
            SourceSpan {
                line: 1,
                col: 1,
                length: 1
            }
        );
        assert_eq!(
            span_of(1, t, 5, 6),
            SourceSpan {
                line: 1,
                col: 3,
                length: 1
            }
        );
        assert_eq!(
            span_of(1, t, 1, 6),
            SourceSpan {
                line: 1,
                col: 2,
                length: 2
            }
        );
        // Past the end, or empty: length 1.
        assert_eq!(
            span_of(2, t, 8, 9),
            SourceSpan {
                line: 2,
                col: 6,
                length: 1
            }
        );
        assert_eq!(
            span_of(2, t, 3, 3),
            SourceSpan {
                line: 2,
                col: 3,
                length: 1
            }
        );
        // Inside a character: what lies before it.
        assert_eq!(
            span_of(1, t, 1, 2),
            SourceSpan {
                line: 1,
                col: 2,
                length: 1
            }
        );
    }
}
