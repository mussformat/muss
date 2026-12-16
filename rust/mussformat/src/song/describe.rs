//! English words for song issues — for a command line, tests and a dev console; outside the
//! contract (the corpus compares place, code, severity and arguments). The words and the argument
//! names are those of `spec/codes.json`.

use alloc::format;
use alloc::string::String;

use super::codes::SongIssue;

/// `12:5: error bad-bar-length: the voice does not fill the bar (actual=4320 expected=3840)`, then
/// ` — did you mean `…`?` with a hint.
pub fn describe_issue(issue: &SongIssue) -> String {
    let args = issue.args.text();
    let mut out = format!(
        "{}:{}: {} {}: {}",
        issue.line,
        issue.col,
        issue.severity.as_str(),
        issue.code.as_str(),
        issue.code.description()
    );
    if !args.is_empty() {
        out.push_str(&format!(" ({args})"));
    }
    if let Some(hint) = &issue.hint {
        out.push_str(&format!(" — did you mean `{hint}`?"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::codes::{SongIssueArgs, SongIssueCode, SongSeverity};

    #[test]
    fn prints_the_place_the_code_the_words_sorted_arguments_and_the_hint() {
        let issue = SongIssue {
            severity: SongSeverity::Error,
            code: SongIssueCode::BadBarLength,
            line: 12,
            col: 5,
            length: 3,
            args: SongIssueArgs::new()
                .with("expected", 3840i64)
                .with("actual", 4320i64),
            hint: None,
        };
        assert_eq!(
            describe_issue(&issue),
            "12:5: error bad-bar-length: the voice does not fill the bar (actual=4320 expected=3840)"
        );
        let issue = SongIssue {
            severity: SongSeverity::Warning,
            code: SongIssueCode::UnknownEffect,
            line: 1,
            col: 2,
            length: 1,
            args: SongIssueArgs::new(),
            hint: Some("h".into()),
        };
        assert_eq!(
            describe_issue(&issue),
            "1:2: warning unknown-effect: unknown effect (kept) — did you mean `h`?"
        );
    }
}
