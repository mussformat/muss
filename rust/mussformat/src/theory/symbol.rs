//! Chord symbols: parse and print with an explicit dialect.
//!
//! Parsing is three steps, with no guessing anywhere:
//! 1. the root, read by the dialect (`Cb5` is a C♭ power chord: the root is read greedily);
//! 2. the quality, an EXACT match of one alias after `normalize_quality` (`CM7 ≠ Cm7`, `C2` fails);
//! 3. the bass, after the last `/` that is followed by a complete note (`6/9/E` → `6/9` over E).
//!
//! Offsets and lengths in errors count code points, as every position of the format does (the
//! reference reader counts UTF-16 code units; the two agree on the Basic Multilingual Plane).

use alloc::string::{String, ToString};
use core::fmt;

use super::chord::{Chord, is_spellable};
use super::chord_types::{ChordTypeId, ascii_symbol, normalize_quality, quality_lookup};
use super::dialects::Dialect;
use super::pitch::{Alter, PitchClass};
use crate::js;

/// Why a chord symbol does not read. `Unspellable`: a valid symbol whose tones need a triple
/// accidental (`C♭dim7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum ParseErrorCode {
    /// `empty`: nothing but whitespace.
    Empty,
    /// `unknown-root`: the symbol does not start with a note of the dialect.
    UnknownRoot,
    /// `unknown-quality`: the quality is not an accepted spelling.
    UnknownQuality,
    /// `unspellable`: the chord's tones need a triple accidental.
    Unspellable,
}

impl ParseErrorCode {
    /// The code as the format writes it: `unknown-quality`.
    pub const fn as_str(self) -> &'static str {
        match self {
            ParseErrorCode::Empty => "empty",
            ParseErrorCode::UnknownRoot => "unknown-root",
            ParseErrorCode::UnknownQuality => "unknown-quality",
            ParseErrorCode::Unspellable => "unspellable",
        }
    }
}

impl fmt::Display for ParseErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A parse failure as data; the message is the app's job, not the core's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParseError {
    /// What went wrong.
    pub code: ParseErrorCode,
    /// Offset of the offending part in the trimmed input, in code points.
    pub offset: usize,
    /// Length of the offending part, in code points.
    pub length: usize,
    /// A dialect that would have read the root (`H7` read as `intl` suggests `h`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hint: Option<String>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}+{}", self.code, self.offset, self.length)
    }
}

/// The result of a parse: the value or the error as data.
pub type ParseResult<T> = Result<T, ParseError>;

/// A note read at the start of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteMatch {
    /// The note.
    pub pc: PitchClass,
    /// How much of the text it took, in code points.
    pub length: usize,
}

/// The longest key of a table that starts `text`: its index, its length in UTF-16 code units, and
/// the bytes of `text` it covers (`None` when a case-insensitive match ends inside a surrogate pair
/// of the original text, which JavaScript would slice and then fail to look up).
struct KeyMatch {
    index: usize,
    units: usize,
    bytes: Option<usize>,
}

fn longest_key<'k>(
    keys: impl Iterator<Item = &'k str>,
    text: &str,
    case_insensitive: bool,
) -> Option<KeyMatch> {
    let lowered;
    let haystack = if case_insensitive {
        lowered = text.to_lowercase();
        lowered.as_str()
    } else {
        text
    };
    let mut best: Option<(usize, usize, usize)> = None;
    for (index, key) in keys.enumerate() {
        // An empty key never wins in the reference (`!best` treats it as no match).
        if key.is_empty() || !haystack.starts_with(key) {
            continue;
        }
        let units = js::utf16_len(key);
        if best.is_none_or(|(_, b, _)| units > b) {
            best = Some((index, units, key.len()));
        }
    }
    let (index, units, key_bytes) = best?;
    let bytes = if case_insensitive {
        js::utf16_prefix(text, units)
    } else {
        Some(key_bytes)
    };
    Some(KeyMatch {
        index,
        units,
        bytes,
    })
}

/// Reads a note at the start of `rest`: the note and the bytes it takes.
fn read_note_bytes(rest: &str, dialect: &Dialect<'_>) -> Option<(PitchClass, usize)> {
    let special = longest_key(dialect.specials.iter().map(|(k, _)| *k), rest, false);
    let name = longest_key(
        dialect.notes.iter().map(|(k, _)| *k),
        rest,
        dialect.case_insensitive_notes,
    );
    if let Some(special) = &special {
        if name.as_ref().is_none_or(|n| special.units >= n.units) {
            let (_, pc) = dialect.specials[special.index];
            return Some((pc, special.bytes.unwrap_or(0)));
        }
    }
    let name = name?;
    let name_bytes = name.bytes?;
    let step = if dialect.case_insensitive_notes {
        let lowered = rest[..name_bytes].to_lowercase();
        dialect.notes.iter().find(|(k, _)| *k == lowered)?.1
    } else {
        dialect.notes[name.index].1
    };
    // Up to two accidentals of ONE kind: `C##`, `Ebb`; `C#b` stops after `#`.
    let after = &rest[name_bytes..];
    let sharps = |c: char| c == '#' || c == '♯';
    let flats = |c: char| c == 'b' || c == '♭';
    let first = after.chars().next();
    let (sign, of_kind): (i64, &dyn Fn(char) -> bool) = match first {
        Some(c) if sharps(c) => (1, &sharps),
        Some(c) if flats(c) => (-1, &flats),
        _ => (0, &|_| false),
    };
    let mut count = 0;
    let mut bytes = name_bytes;
    for c in after.chars().take(2) {
        if !of_kind(c) {
            break;
        }
        count += 1;
        bytes += c.len_utf8();
    }
    let alter = Alter::from_value(sign * count).unwrap_or(Alter::Natural);
    Some((PitchClass::new(step, alter), bytes))
}

/// Reads a note at code point `from` of `text`: the longest special or note name, then up to two
/// accidentals.
pub fn read_note(text: &str, from: usize, dialect: &Dialect<'_>) -> Option<NoteMatch> {
    let start = text.char_indices().nth(from).map_or(text.len(), |(i, _)| i);
    let rest = &text[start..];
    read_note_bytes(rest, dialect).map(|(pc, bytes)| NoteMatch {
        pc,
        length: js::chars_len(&rest[..bytes]),
    })
}

/// Reads a whole string as one note, or nothing.
fn read_whole_note(text: &str, dialect: &Dialect<'_>) -> Option<PitchClass> {
    match read_note_bytes(text, dialect) {
        Some((pc, bytes)) if bytes == text.len() => Some(pc),
        _ => None,
    }
}

/// Reads a chord symbol in a dialect: `C#m7/G#`, `Bb7`, `C6/9/E`. Whitespace around it is trimmed.
pub fn parse_chord(input: &str, dialect: &Dialect<'_>) -> ParseResult<Chord> {
    parse_chord_exact(js::trim(input), dialect)
}

/// [`parse_chord`] without the trim: the text must be the symbol exactly, as in a chord mark, so
/// whitespace around it is an error and the error's offset counts from the start of `text`.
pub(crate) fn parse_chord_exact(text: &str, dialect: &Dialect<'_>) -> ParseResult<Chord> {
    if text.is_empty() {
        return Err(fail(ParseErrorCode::Empty, 0, 0, None));
    }
    let Some((root, root_bytes)) = read_note_bytes(text, dialect) else {
        return Err(fail(
            ParseErrorCode::UnknownRoot,
            0,
            1,
            root_hint(text, dialect),
        ));
    };
    let mut quality = &text[root_bytes..];
    let mut bass = None;
    // Each `/` from the right; the first one followed by a whole note is the bass.
    for (slash, c) in quality.char_indices().rev() {
        if c != '/' {
            continue;
        }
        if let Some(note) = read_whole_note(&quality[slash + 1..], dialect) {
            bass = Some(note);
            quality = &quality[..slash];
            break;
        }
    }
    let Some(kind) = quality_lookup(&normalize_quality(quality)) else {
        return Err(fail(
            ParseErrorCode::UnknownQuality,
            js::chars_len(&text[..root_bytes]),
            js::chars_len(quality),
            None,
        ));
    };
    let chord = Chord { root, kind, bass };
    if !is_spellable(&chord) {
        return Err(fail(
            ParseErrorCode::Unspellable,
            0,
            js::chars_len(text),
            None,
        ));
    }
    Ok(chord)
}

/// Which other dialect would read the root: the hint the error message can offer.
fn root_hint(text: &str, dialect: &Dialect<'_>) -> Option<String> {
    if dialect.id != "h" && text.starts_with('H') {
        return Some("h".to_string());
    }
    let solfege = ["do", "re", "mi", "fa", "sol", "la", "si"];
    let starts = |syllable: &str| {
        text.as_bytes()
            .get(..syllable.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(syllable.as_bytes()))
    };
    if dialect.id != "solfege" && solfege.iter().any(|s| starts(s)) {
        return Some("solfege".to_string());
    }
    None
}

fn fail(code: ParseErrorCode, offset: usize, length: usize, hint: Option<String>) -> ParseError {
    ParseError {
        code,
        offset,
        length,
        hint,
    }
}

/// How accidentals print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Typography {
    /// `F♯m7♭5`.
    #[default]
    Unicode,
    /// `F#m7b5`, for fonts without ♯/♭.
    Ascii,
}

/// Options of the printers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PrintOptions {
    /// `Unicode` prints `F♯m7♭5`; `Ascii` prints `F#m7b5`.
    pub typography: Typography,
}

/// Prints a note in a dialect: `F♯`, `B♭♭`.
pub fn print_note(pc: PitchClass, dialect: &Dialect<'_>, options: PrintOptions) -> String {
    let ascii = options.typography == Typography::Ascii;
    let index = pc.step.index();
    let alter = pc.alter.value();
    let name = if alter < 0 {
        dialect.print.flat_names[index].unwrap_or(dialect.print.notes[index])
    } else {
        dialect.print.notes[index]
    };
    let sign = match (alter > 0, ascii) {
        (true, true) => "#",
        (true, false) => "♯",
        (false, true) => "b",
        (false, false) => "♭",
    };
    let mut out = String::from(name);
    for _ in 0..alter.unsigned_abs() {
        out.push_str(sign);
    }
    out
}

/// Prints a chord in a dialect: root, symbol and `/bass`.
pub fn print_chord(chord: &Chord, dialect: &Dialect<'_>, options: PrintOptions) -> String {
    let mut out = print_note(chord.root, dialect, options);
    out.push_str(&quality_symbol(chord.kind, options));
    if let Some(bass) = chord.bass {
        out.push('/');
        out.push_str(&print_note(bass, dialect, options));
    }
    out
}

/// The canonical symbol of a type in a typography: `m7♭5` or `m7b5`.
pub fn quality_symbol(kind: ChordTypeId, options: PrintOptions) -> String {
    let symbol = kind.row().symbol;
    match options.typography {
        Typography::Ascii => ascii_symbol(symbol),
        Typography::Unicode => symbol.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::dialects::INTL;

    #[test]
    fn parse_chord_trims_and_parse_chord_exact_does_not() {
        assert_eq!(
            parse_chord("\u{a0}Am\u{3000}", &INTL),
            parse_chord_exact("Am", &INTL)
        );
        assert!(parse_chord_exact("Am", &INTL).is_ok());
        let code_at =
            |r: ParseResult<Chord>| r.map(|_| ()).map_err(|e| (e.code, e.offset, e.length));
        assert_eq!(
            code_at(parse_chord("\u{a0}Cx", &INTL)),
            Err((ParseErrorCode::UnknownQuality, 1, 1))
        );
        assert_eq!(
            code_at(parse_chord_exact("\u{a0}Cx", &INTL)),
            Err((ParseErrorCode::UnknownRoot, 0, 1))
        );
        assert_eq!(
            code_at(parse_chord_exact("C\u{feff}", &INTL)),
            Err((ParseErrorCode::UnknownQuality, 1, 1))
        );
    }
}
