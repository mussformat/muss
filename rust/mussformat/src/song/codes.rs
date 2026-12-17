//! The closed list of song issue codes — the same list as `spec/codes.json` and the corpus (a test
//! holds them together) — and the issue as data. `Syntax` issues come from reading the text line by
//! line with recovery; `Semantic` ones from [`check_song`](crate::check_song) on the model, and only
//! when the syntax is clean.

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

include!("codes_table.rs");

/// How bad an issue is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SongSeverity {
    /// The text is refused.
    Error,
    /// The text is read.
    Warning,
}

impl SongSeverity {
    /// `error` or `warning`.
    pub const fn as_str(self) -> &'static str {
        match self {
            SongSeverity::Error => "error",
            SongSeverity::Warning => "warning",
        }
    }
}

/// Which phase of reading reports a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SongPhase {
    /// Reading the text.
    Syntax,
    /// Checking the model.
    Semantic,
}

impl SongPhase {
    /// `syntax` or `semantic`.
    pub const fn as_str(self) -> &'static str {
        match self {
            SongPhase::Syntax => "syntax",
            SongPhase::Semantic => "semantic",
        }
    }
}

impl SongIssueCode {
    /// The code of a word, if it is one of the list.
    pub fn from_word(word: &str) -> Option<SongIssueCode> {
        SONG_ISSUE_CODES
            .iter()
            .copied()
            .find(|c| c.as_str() == word)
    }
}

impl fmt::Display for SongIssueCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The severity of a code.
pub const fn severity_of(code: SongIssueCode) -> SongSeverity {
    code.severity()
}

/// The value of an issue argument: a number or a word — never prose and never text with blanks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum ArgValue {
    /// A number (decimal).
    Int(i64),
    /// A word, a code, an identifier.
    Text(String),
}

impl fmt::Display for ArgValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgValue::Int(n) => write!(f, "{n}"),
            ArgValue::Text(s) => f.write_str(s),
        }
    }
}

impl From<i64> for ArgValue {
    fn from(n: i64) -> ArgValue {
        ArgValue::Int(n)
    }
}

impl From<u32> for ArgValue {
    fn from(n: u32) -> ArgValue {
        ArgValue::Int(i64::from(n))
    }
}

impl From<usize> for ArgValue {
    fn from(n: usize) -> ArgValue {
        ArgValue::Int(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<&str> for ArgValue {
    fn from(s: &str) -> ArgValue {
        ArgValue::Text(String::from(s))
    }
}

impl From<String> for ArgValue {
    fn from(s: String) -> ArgValue {
        ArgValue::Text(s)
    }
}

impl From<&String> for ArgValue {
    fn from(s: &String) -> ArgValue {
        ArgValue::Text(s.clone())
    }
}

/// The arguments of an issue, by name, in the order they were given.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct SongIssueArgs(pub Vec<(String, ArgValue)>);

impl SongIssueArgs {
    /// No arguments.
    pub const fn new() -> SongIssueArgs {
        SongIssueArgs(Vec::new())
    }

    /// Adds an argument.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<ArgValue>) -> SongIssueArgs {
        self.0.push((String::from(name), value.into()));
        self
    }

    /// The value of `name`.
    pub fn get(&self, name: &str) -> Option<&ArgValue> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `k=v k=v`, names sorted: the arguments as the corpus writes them.
    pub fn text(&self) -> String {
        let mut pairs: Vec<&(String, ArgValue)> = self.0.iter().collect();
        pairs.sort_by(|a, b| by_code_point(&a.0, &b.0));
        let mut out = String::new();
        for (k, (name, value)) in pairs.into_iter().enumerate() {
            if k > 0 {
                out.push(' ');
            }
            out.push_str(name);
            out.push('=');
            out.push_str(&alloc::format!("{value}"));
        }
        out
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for SongIssueArgs {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for SongIssueArgs {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<SongIssueArgs, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = SongIssueArgs;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a map of arguments")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<SongIssueArgs, A::Error> {
                let mut out = Vec::new();
                while let Some((k, v)) = access.next_entry::<String, ArgValue>()? {
                    out.push((k, v));
                }
                Ok(SongIssueArgs(out))
            }
        }
        d.deserialize_map(Visit)
    }
}

/// A diagnostic as data. `line` and `col` count from 1; `col` and `length` count Unicode code
/// points (a TAB is one column), so every implementation reports the same place.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongIssue {
    /// Always the code's severity.
    pub severity: SongSeverity,
    /// The code.
    pub code: SongIssueCode,
    /// From 1.
    pub line: usize,
    /// From 1, in code points.
    pub col: usize,
    /// ≥ 1, in code points.
    pub length: usize,
    /// The arguments.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "SongIssueArgs::is_empty")
    )]
    pub args: SongIssueArgs,
    /// What the author probably meant: `h`, `:8`, `4/4`. Outside the contract.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hint: Option<String>,
}

impl SongIssue {
    /// The corpus line: `LINE:COL:LEN severity code k=v …`, arguments sorted by name.
    pub fn line_text(&self) -> String {
        let args = self.args.text();
        let mut out = alloc::format!(
            "{}:{}:{} {} {}",
            self.line,
            self.col,
            self.length,
            self.severity.as_str(),
            self.code.as_str()
        );
        if !args.is_empty() {
            out.push(' ');
            out.push_str(&args);
        }
        out
    }
}

/// `k=v k=v`, keys sorted: the arguments as the corpus writes them.
pub fn args_text(args: &SongIssueArgs) -> String {
    args.text()
}

/// Strings in code point order, as UTF-8 bytes compare — not UTF-16 units: a reader in any language
/// sorts the same way. (Rust's `str` order is exactly this.)
pub fn by_code_point(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}

/// Sort order of every issue list: line, column, code, then the arguments (a total order).
pub fn compare_issues(a: &SongIssue, b: &SongIssue) -> Ordering {
    a.line
        .cmp(&b.line)
        .then(a.col.cmp(&b.col))
        .then_with(|| by_code_point(a.code.as_str(), b.code.as_str()))
        .then_with(|| by_code_point(&a.args.text(), &b.args.text()))
}

/// Results of reading a song: the document and its warnings, or every issue.
pub type SongResult<T> = Result<(T, Vec<SongIssue>), Vec<SongIssue>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_by_code_point_not_utf16() {
        let mut v = alloc::vec!["\u{1F3B8}", "\u{FFFD}"];
        v.sort_by(|a, b| by_code_point(a, b));
        assert_eq!(v, ["\u{FFFD}", "\u{1F3B8}"]);
        assert_eq!(by_code_point("ab", "ab"), Ordering::Equal);
        assert_eq!(by_code_point("a", "ab"), Ordering::Less);
        assert_eq!(by_code_point("b", "ab"), Ordering::Greater);
        assert_eq!(by_code_point("abc", "ab"), Ordering::Greater);
    }

    #[test]
    fn issues_on_one_place_order_by_their_arguments_in_code_points() {
        let at = |token: &str| SongIssue {
            severity: SongSeverity::Error,
            code: SongIssueCode::BadLyricToken,
            line: 1,
            col: 1,
            length: 1,
            args: SongIssueArgs::new().with("token", token),
            hint: None,
        };
        let (a, b) = (at("\u{FFFD}"), at("\u{1F3B8}"));
        let mut v = alloc::vec![b.clone(), a.clone()];
        v.sort_by(compare_issues);
        assert_eq!(v, [a, b]);
    }

    #[test]
    fn the_table_is_closed_and_ordered() {
        assert_eq!(SONG_ISSUE_CODES.len(), 151);
        for c in SONG_ISSUE_CODES {
            assert_eq!(SongIssueCode::from_word(c.as_str()), Some(c));
            assert!(!c.description().is_empty());
        }
        assert_eq!(SongIssueCode::BadNote.severity(), SongSeverity::Error);
        assert_eq!(
            SongIssueCode::UnknownEffect.severity(),
            SongSeverity::Warning
        );
        assert_eq!(SongIssueCode::BadBarLength.phase(), SongPhase::Semantic);
    }
}
