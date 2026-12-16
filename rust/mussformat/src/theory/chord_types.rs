//! The closed table of chord types, v1.
//!
//! Data, not code: one row per type. A disputed spelling is a parse error, not a guess. Intervals and
//! most aliases are seeded from `@tonaljs/chord-type` 5.4.3 (MIT, © danigb); aliases that clash with
//! the dialects are left out on purpose: `h`/`h7` (B in the H dialect), `^`, `2` (`C2` is ambiguous),
//! `m/ma7` (slash inside a quality).

use core::fmt;
use core::str::FromStr;

use alloc::string::String;

/// A chord type: a key of the closed table. Its text form ([`ChordTypeId::as_str`]) is what chord
/// ids and URLs carry: `[a-z0-9]+`, unique ignoring case.
///
/// The variants are in table order ([`CHORD_TYPES`]): numeric-like ids such as `5`, `69` first, as
/// JavaScript orders the keys of the reference table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(into = "&'static str", try_from = "String")
)]
pub enum ChordTypeId {
    /// `5`: 5 (1P 5P).
    Five,
    /// Id `6`, printed `6`: 1P 3M 5P 6M.
    Six,
    /// Id `7`, printed `7`: 1P 3M 5P 7m.
    Seven,
    /// Id `9`, printed `9`: 1P 3M 5P 7m 9M.
    Nine,
    /// Id `11`, printed `11`: 1P 3M 5P 7m 9M 11P.
    Eleven,
    /// Id `13`, printed `13`: 1P 3M 5P 7m 9M 13M.
    Thirteen,
    /// Id `69`, printed `6/9`: 1P 3M 5P 6M 9M.
    SixNine,
    /// Id `maj`, printed as the bare root: 1P 3M 5P.
    Maj,
    /// Id `m`, printed `m`: 1P 3m 5P.
    Min,
    /// Id `dim`, printed `dim`: 1P 3m 5d.
    Dim,
    /// Id `aug`, printed `aug`: 1P 3M 5A.
    Aug,
    /// Id `sus2`, printed `sus2`: 1P 2M 5P.
    Sus2,
    /// Id `sus4`, printed `sus4`: 1P 4P 5P.
    Sus4,
    /// Id `m6`, printed `m6`: 1P 3m 5P 6M.
    Min6,
    /// Id `maj7`, printed `maj7`: 1P 3M 5P 7M.
    Maj7,
    /// Id `m7`, printed `m7`: 1P 3m 5P 7m.
    Min7,
    /// Id `m7b5`, printed `m7♭5`: 1P 3m 5d 7m.
    Min7Flat5,
    /// Id `dim7`, printed `dim7`: 1P 3m 5d 7d.
    Dim7,
    /// Id `7sus4`, printed `7sus4`: 1P 4P 5P 7m.
    SevenSus4,
    /// Id `add9`, printed `add9`: 1P 3M 5P 9M.
    Add9,
    /// Id `mmaj7`, printed `m(maj7)`: 1P 3m 5P 7M.
    MinMaj7,
    /// Id `madd9`, printed `m(add9)`: 1P 3m 5P 9M.
    MinAdd9,
    /// Id `m9`, printed `m9`: 1P 3m 5P 7m 9M.
    Min9,
    /// Id `maj9`, printed `maj9`: 1P 3M 5P 7M 9M.
    Maj9,
    /// Id `m69`, printed `m6/9`: 1P 3m 5P 6M 9M.
    Min6Add9,
    /// Id `7b5`, printed `7♭5`: 1P 3M 5d 7m.
    SevenFlat5,
    /// Id `7sharp5`, printed `7♯5`: 1P 3M 5A 7m.
    SevenSharp5,
    /// Id `7b9`, printed `7♭9`: 1P 3M 5P 7m 9m.
    SevenFlat9,
    /// Id `7sharp9`, printed `7♯9`: 1P 3M 5P 7m 9A.
    SevenSharp9,
    /// Id `9b5`, printed `9♭5`: 1P 3M 5d 7m 9M.
    NineFlat5,
    /// Id `9sharp5`, printed `9♯5`: 1P 3M 5A 7m 9M.
    NineSharp5,
    /// Id `9sharp11`, printed `9♯11`: 1P 3M 5P 7m 9M 11A.
    NineSharp11,
    /// Id `7sharp11`, printed `7♯11`: 1P 3M 5P 7m 11A.
    SevenSharp11,
    /// Id `m11`, printed `m11`: 1P 3m 5P 7m 9M 11P.
    Min11,
    /// Id `maj11`, printed `maj11`: 1P 3M 5P 7M 9M 11P.
    Maj11,
    /// Id `maj13`, printed `maj13`: 1P 3M 5P 7M 9M 13M.
    Maj13,
    /// Id `maj7b5`, printed `maj7♭5`: 1P 3M 5d 7M.
    Maj7Flat5,
    /// Id `maj7sharp5`, printed `maj7♯5`: 1P 3M 5A 7M.
    Maj7Sharp5,
    /// Id `mmaj7b5`, printed `m(maj7)♭5`: 1P 3m 5d 7M.
    MinMaj7Flat5,
    /// Id `mmaj9`, printed `m(maj9)`: 1P 3m 5P 7M 9M.
    MinMaj9,
    /// Id `mmaj11`, printed `m(maj11)`: 1P 3m 5P 7M 9M 11P.
    MinMaj11,
}

/// Whether a type is named in every locale table (`A`) or by the fallback "root + symbol" (`B`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    /// Named in every locale table.
    A,
    /// Named by the fallback "root + symbol".
    B,
}

/// One row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChordTypeRow {
    /// Stable key.
    pub id: ChordTypeId,
    /// Canonical print in Unicode (`m7♭5`); ASCII print replaces ♭/♯ with b/#.
    pub symbol: &'static str,
    /// The intervals from the root, space-separated (`1P 3m 5P`).
    pub intervals: &'static str,
    /// Further accepted inputs (the canonical symbol and its ASCII form are implied).
    pub aliases: &'static [&'static str],
    /// The naming level.
    pub level: Level,
}

const fn row(
    id: ChordTypeId,
    symbol: &'static str,
    intervals: &'static str,
    aliases: &'static [&'static str],
    level: Level,
) -> ChordTypeRow {
    ChordTypeRow {
        id,
        symbol,
        intervals,
        aliases,
        level,
    }
}

use ChordTypeId::*;
use Level::{A, B};

/// The rows in table order; row `k` has the `k`-th variant of [`ChordTypeId`] as its id.
pub const CHORD_TYPES: [ChordTypeRow; 41] = [
    row(Five, "5", "1P 5P", &[], A),
    row(Six, "6", "1P 3M 5P 6M", &["M6"], A),
    row(Seven, "7", "1P 3M 5P 7m", &["dom7"], A),
    row(Nine, "9", "1P 3M 5P 7m 9M", &[], A),
    row(Eleven, "11", "1P 3M 5P 7m 9M 11P", &[], B),
    row(Thirteen, "13", "1P 3M 5P 7m 9M 13M", &[], B),
    row(SixNine, "6/9", "1P 3M 5P 6M 9M", &["69", "6add9"], B),
    row(Maj, "", "1P 3M 5P", &["M", "maj", "Maj"], A),
    row(Min, "m", "1P 3m 5P", &["min", "mi", "-"], A),
    row(Dim, "dim", "1P 3m 5d", &["°", "o"], A),
    row(Aug, "aug", "1P 3M 5A", &["+", "+5"], A),
    row(Sus2, "sus2", "1P 2M 5P", &[], A),
    row(Sus4, "sus4", "1P 4P 5P", &["sus"], A),
    row(Min6, "m6", "1P 3m 5P 6M", &["min6", "-6"], A),
    row(
        Maj7,
        "maj7",
        "1P 3M 5P 7M",
        &["M7", "Maj7", "ma7", "Δ", "Δ7"],
        A,
    ),
    row(Min7, "m7", "1P 3m 5P 7m", &["min7", "mi7", "-7"], A),
    row(
        Min7Flat5,
        "m7♭5",
        "1P 3m 5d 7m",
        &["ø", "ø7", "m7-5", "-7b5", "min7b5"],
        A,
    ),
    row(Dim7, "dim7", "1P 3m 5d 7d", &["°7", "o7"], A),
    row(SevenSus4, "7sus4", "1P 4P 5P 7m", &["7sus"], A),
    row(Add9, "add9", "1P 3M 5P 9M", &[], A),
    row(
        MinMaj7,
        "m(maj7)",
        "1P 3m 5P 7M",
        &["mMaj7", "mM7", "-maj7", "minmaj7"],
        B,
    ),
    row(MinAdd9, "m(add9)", "1P 3m 5P 9M", &[], B),
    row(Min9, "m9", "1P 3m 5P 7m 9M", &["-9"], B),
    row(Maj9, "maj9", "1P 3M 5P 7M 9M", &["M9", "Δ9"], B),
    row(Min6Add9, "m6/9", "1P 3m 5P 6M 9M", &["m69", "-69"], B),
    row(SevenFlat5, "7♭5", "1P 3M 5d 7m", &["7-5"], B),
    row(
        SevenSharp5,
        "7♯5",
        "1P 3M 5A 7m",
        &["aug7", "+7", "7+5", "7+"],
        B,
    ),
    row(SevenFlat9, "7♭9", "1P 3M 5P 7m 9m", &["7-9"], B),
    row(SevenSharp9, "7♯9", "1P 3M 5P 7m 9A", &["7+9"], B),
    row(NineFlat5, "9♭5", "1P 3M 5d 7m 9M", &["9-5"], B),
    row(
        NineSharp5,
        "9♯5",
        "1P 3M 5A 7m 9M",
        &["aug9", "9+5", "+9"],
        B,
    ),
    row(NineSharp11, "9♯11", "1P 3M 5P 7m 9M 11A", &[], B),
    row(SevenSharp11, "7♯11", "1P 3M 5P 7m 11A", &[], B),
    row(Min11, "m11", "1P 3m 5P 7m 9M 11P", &["-11"], B),
    row(Maj11, "maj11", "1P 3M 5P 7M 9M 11P", &[], B),
    row(Maj13, "maj13", "1P 3M 5P 7M 9M 13M", &[], B),
    row(Maj7Flat5, "maj7♭5", "1P 3M 5d 7M", &[], B),
    row(Maj7Sharp5, "maj7♯5", "1P 3M 5A 7M", &["+maj7", "maj7+5"], B),
    row(MinMaj7Flat5, "m(maj7)♭5", "1P 3m 5d 7M", &[], B),
    row(MinMaj9, "m(maj9)", "1P 3m 5P 7M 9M", &[], B),
    row(MinMaj11, "m(maj11)", "1P 3m 5P 7M 9M 11P", &[], B),
];

impl ChordTypeId {
    /// The id as text: `"maj"`, `"m7b5"`, `"7sharp9"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Five => "5",
            Six => "6",
            Seven => "7",
            Nine => "9",
            Eleven => "11",
            Thirteen => "13",
            SixNine => "69",
            Maj => "maj",
            Min => "m",
            Dim => "dim",
            Aug => "aug",
            Sus2 => "sus2",
            Sus4 => "sus4",
            Min6 => "m6",
            Maj7 => "maj7",
            Min7 => "m7",
            Min7Flat5 => "m7b5",
            Dim7 => "dim7",
            SevenSus4 => "7sus4",
            Add9 => "add9",
            MinMaj7 => "mmaj7",
            MinAdd9 => "madd9",
            Min9 => "m9",
            Maj9 => "maj9",
            Min6Add9 => "m69",
            SevenFlat5 => "7b5",
            SevenSharp5 => "7sharp5",
            SevenFlat9 => "7b9",
            SevenSharp9 => "7sharp9",
            NineFlat5 => "9b5",
            NineSharp5 => "9sharp5",
            NineSharp11 => "9sharp11",
            SevenSharp11 => "7sharp11",
            Min11 => "m11",
            Maj11 => "maj11",
            Maj13 => "maj13",
            Maj7Flat5 => "maj7b5",
            Maj7Sharp5 => "maj7sharp5",
            MinMaj7Flat5 => "mmaj7b5",
            MinMaj9 => "mmaj9",
            MinMaj11 => "mmaj11",
        }
    }

    /// The type of an id, exactly as written (`isChordTypeId`).
    pub fn from_id(id: &str) -> Option<ChordTypeId> {
        CHORD_TYPES
            .iter()
            .find(|row| row.id.as_str() == id)
            .map(|row| row.id)
    }

    /// The row of the type.
    pub const fn row(self) -> &'static ChordTypeRow {
        &CHORD_TYPES[self as usize]
    }
}

impl fmt::Display for ChordTypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An id that is not in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnknownChordType;

impl fmt::Display for UnknownChordType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown chord type id")
    }
}

impl FromStr for ChordTypeId {
    type Err = UnknownChordType;
    fn from_str(s: &str) -> Result<ChordTypeId, UnknownChordType> {
        ChordTypeId::from_id(s).ok_or(UnknownChordType)
    }
}

impl From<ChordTypeId> for &'static str {
    fn from(id: ChordTypeId) -> &'static str {
        id.as_str()
    }
}

impl TryFrom<String> for ChordTypeId {
    type Error = UnknownChordType;
    fn try_from(s: String) -> Result<ChordTypeId, UnknownChordType> {
        s.parse()
    }
}

/// Whether `value` is the id of a type in the table.
pub fn is_chord_type_id(value: &str) -> bool {
    ChordTypeId::from_id(value).is_some()
}

/// The row of a type.
pub const fn chord_type(id: ChordTypeId) -> &'static ChordTypeRow {
    id.row()
}

/// ASCII form of a symbol: `m7♭5 → m7b5`, `7♯9 → 7#9`.
pub fn ascii_symbol(symbol: &str) -> String {
    symbol.replace('♭', "b").replace('♯', "#")
}

/// The characters of `text` after [`normalize_quality`], without allocating.
fn normalized(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter_map(|c| match c {
        '♭' => Some('b'),
        '♯' => Some('#'),
        '(' | ')' => None,
        c => Some(c),
    })
}

/// Normalization applied to the quality part of an input before the exact lookup: Unicode
/// accidentals → ASCII, parentheses dropped (`7(b9)` = `7b9`, `m(maj7)` = `mmaj7`). Nothing else:
/// `M7` and `m7` stay distinct, and no prefix matching is done.
pub fn normalize_quality(text: &str) -> String {
    normalized(text).collect()
}

/// The type whose symbol or alias normalizes to `key`, itself already normalized (`QUALITY_LOOKUP`).
pub fn quality_lookup(key: &str) -> Option<ChordTypeId> {
    CHORD_TYPES.iter().find_map(|row| {
        core::iter::once(&row.symbol)
            .chain(row.aliases)
            .any(|spelling| normalized(spelling).eq(key.chars()))
            .then_some(row.id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeSet;
    use alloc::vec::Vec;

    #[test]
    fn has_41_types_with_ids_unique_ignoring_case() {
        assert_eq!(CHORD_TYPES.len(), 41);
        let lower: BTreeSet<String> = CHORD_TYPES
            .iter()
            .map(|row| row.id.as_str().to_ascii_lowercase())
            .collect();
        assert_eq!(lower.len(), 41);
        for (k, row) in CHORD_TYPES.iter().enumerate() {
            assert_eq!(row.id as usize, k, "{} is out of table order", row.id);
            let id = row.id.as_str();
            assert!(
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            );
            assert_eq!(id.parse(), Ok(row.id));
        }
        assert!(is_chord_type_id("m7b5"));
        assert!(!is_chord_type_id("M7"));
    }

    #[test]
    fn every_spelling_reads_back_as_its_own_type() {
        let mut seen: Vec<(String, ChordTypeId)> = Vec::new();
        for row in &CHORD_TYPES {
            for spelling in core::iter::once(&row.symbol).chain(row.aliases) {
                let key = normalize_quality(spelling);
                assert_eq!(
                    quality_lookup(&key),
                    Some(row.id),
                    "{}: {spelling:?}",
                    row.id
                );
                if let Some((_, other)) = seen.iter().find(|(k, _)| *k == key) {
                    assert_eq!(*other, row.id, "{spelling:?} claimed twice");
                }
                seen.push((key, row.id));
            }
        }
    }

    #[test]
    fn no_alias_starts_like_a_note() {
        for row in &CHORD_TYPES {
            for spelling in core::iter::once(&row.symbol).chain(row.aliases) {
                let key = normalize_quality(spelling);
                let first = key.chars().next();
                assert!(
                    !matches!(first, Some('A'..='H' | '#' | 'b' | '♯' | '♭')),
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn ascii_and_normalized_forms() {
        assert_eq!(ascii_symbol("m7♭5"), "m7b5");
        assert_eq!(ascii_symbol("7♯9"), "7#9");
        assert_eq!(normalize_quality("m(maj7)♭5"), "mmaj7b5");
        assert_eq!(normalize_quality("7(♯9)"), "7#9");
        assert_eq!(quality_lookup("M7"), Some(ChordTypeId::Maj7));
        assert_eq!(quality_lookup("m7"), Some(ChordTypeId::Min7));
        assert_eq!(quality_lookup("2"), None);
    }

    /// The table equals the TypeScript reference row for row, in JavaScript key order (integer-like
    /// keys first, ascending; then the others in insertion order). Skipped outside the repository.
    #[cfg(feature = "std")]
    #[test]
    fn equals_the_typescript_table() {
        extern crate std;
        use alloc::string::ToString;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ts/src/theory/chord-types.ts");
        let Ok(source) = std::fs::read_to_string(path) else {
            return;
        };
        let body = &source[source.find("const TABLE").unwrap()..];
        let body = &body[..body.find("/** The rows in table order").unwrap()];
        // Rows: `key: { symbol: '…', intervals: '…', aliases: […], level: 'A' }`, maybe over lines.
        let mut rows: Vec<(String, String, String, Vec<String>, String)> = Vec::new();
        let flat: String = body
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ");
        let quoted = |s: &str| -> Vec<String> {
            s.split('\'')
                .skip(1)
                .step_by(2)
                .map(ToString::to_string)
                .collect()
        };
        for chunk in flat.split('}').filter(|c| c.contains("symbol:")) {
            let open = chunk.rfind('{').unwrap();
            let key = chunk[..open].trim().trim_end_matches(':').trim();
            let key = key
                .rsplit([' ', '{', ','])
                .next()
                .unwrap()
                .trim_matches('\'');
            let fields = &chunk[open + 1..];
            let get = |name: &str| {
                let at = fields.find(name).unwrap() + name.len();
                &fields[at..]
            };
            let symbol = quoted(get("symbol:"))[0].clone();
            let intervals = quoted(get("intervals:"))[0].clone();
            let aliases_text = get("aliases:");
            let aliases = quoted(&aliases_text[..aliases_text.find(']').unwrap()]);
            let level = quoted(get("level:"))[0].clone();
            rows.push((key.to_string(), symbol, intervals, aliases, level));
        }
        assert_eq!(rows.len(), 41);
        let integer =
            |k: &str| k == "0" || (!k.starts_with('0') && k.bytes().all(|b| b.is_ascii_digit()));
        let mut ordered: Vec<_> = rows.iter().filter(|r| integer(&r.0)).cloned().collect();
        ordered.sort_by_key(|r| r.0.parse::<u64>().unwrap());
        ordered.extend(rows.iter().filter(|r| !integer(&r.0)).cloned());
        for (ours, theirs) in CHORD_TYPES.iter().zip(&ordered) {
            assert_eq!(ours.id.as_str(), theirs.0);
            assert_eq!(ours.symbol, theirs.1, "{}", theirs.0);
            assert_eq!(ours.intervals, theirs.2, "{}", theirs.0);
            assert_eq!(ours.aliases, theirs.3.as_slice(), "{}", theirs.0);
            let level = match ours.level {
                Level::A => "A",
                Level::B => "B",
            };
            assert_eq!(level, theirs.4, "{}", theirs.0);
        }
    }
}
