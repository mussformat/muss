//! How a chord symbol is WRITTEN: note letters and accidentals.
//!
//! A dialect is a value passed to every parse and print — there is no default, because a silently
//! wrong dialect gives a wrong chord: `B` is B♮ to an English reader and B♭ to a German one. The
//! format writes [`INTL`]; other dialects (H notation, solfège) belong to a reader that shows chords
//! to people, and words ("A minor" in a language) are another axis again.

use super::pitch::{PitchClass, Step};

/// A notation of note names, for reading and printing chord symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dialect<'a> {
    /// A stable name: `intl`, `h`, `solfege`.
    pub id: &'a str,
    /// Note names → step. Accidentals may follow them.
    pub notes: &'a [(&'a str, Step)],
    /// Whole-token spellings that take no further accidentals (`B` = B♭ in the H dialect).
    pub specials: &'a [(&'a str, PitchClass)],
    /// Solfège syllables are read in any case: `LAm`, `Lam`, `lam`.
    pub case_insensitive_notes: bool,
    /// How notes print.
    pub print: DialectPrint<'a>,
}

/// Printing in a dialect: step → name; `flat_names` overrides the name when the step carries flats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DialectPrint<'a> {
    /// The name of each step, indexed by [`Step::index`].
    pub notes: [&'a str; 7],
    /// The name of each step when it carries flats, if different (indexed by [`Step::index`]).
    pub flat_names: [Option<&'a str>; 7],
}

/// Letters name themselves: the reading table of international letters (name → step).
pub const LETTERS: &[(&str, Step)] = &[
    ("C", Step::C),
    ("D", Step::D),
    ("E", Step::E),
    ("F", Step::F),
    ("G", Step::G),
    ("A", Step::A),
    ("B", Step::B),
];

/// Letters name themselves: the printing table of international letters (step → name).
pub const LETTER_NAMES: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

/// International letters: `C … B`, `#`/`♯`, `b`/`♭`. Content, ids and tests use it.
pub const INTL: Dialect<'static> = Dialect {
    id: "intl",
    notes: LETTERS,
    specials: &[],
    case_insensitive_notes: false,
    print: DialectPrint {
        notes: LETTER_NAMES,
        flat_names: [None; 7],
    },
};
