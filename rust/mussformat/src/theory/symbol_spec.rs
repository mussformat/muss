//! The chord symbol tests of the reference (`symbol.spec.ts`): golden symbols, failures as data,
//! chord ids, the type table, properties and dialects other than INTL.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use proptest::prelude::*;

use super::chord::{Chord, chord_tones, is_spellable, same_chord, transpose_chord};
use super::chord_id::{chord_from_id, chord_to_id};
use super::chord_types::{CHORD_TYPES, ChordTypeId};
use super::dialects::{Dialect, DialectPrint, INTL, LETTER_NAMES, LETTERS};
use super::interval::negate;
use super::interval::tests::interval_arb;
use super::pitch::Step::{self, *};
use super::pitch::tests::pc;
use super::pitch::{Alter, PitchClass, STEPS, chroma};
use super::symbol::{
    NoteMatch, ParseError, ParseErrorCode, PrintOptions, Typography, parse_chord, print_chord,
    read_note,
};

fn ok(text: &str, dialect: &Dialect<'_>) -> Chord {
    match parse_chord(text, dialect) {
        Ok(chord) => chord,
        Err(e) => panic!("expected a chord from {text:?}, got {e:?}"),
    }
}

const UNICODE: PrintOptions = PrintOptions {
    typography: Typography::Unicode,
};
const ASCII: PrintOptions = PrintOptions {
    typography: Typography::Ascii,
};

/// Golden table: input → id, canonical print in INTL.
const GOLDEN: &[(&str, &str, &str)] = &[
    ("C", "C", "C"),
    ("Am", "A-m", "Am"),
    ("Amin", "A-m", "Am"),
    ("A-", "A-m", "Am"),
    ("Ami", "A-m", "Am"),
    ("C#m7/G", "Csharp-m7_G", "C♯m7/G"),
    ("C#m7/G#", "Csharp-m7_Gsharp", "C♯m7/G♯"),
    ("Db", "Db", "D♭"),
    ("C#", "Csharp", "C♯"),
    ("Bb7", "Bb-7", "B♭7"),
    ("B♭7", "Bb-7", "B♭7"),
    ("Cb", "Cb", "C♭"),
    ("E#", "Esharp", "E♯"),
    ("F##", "Fsharpsharp", "F♯♯"),
    ("Ebb", "Ebb", "E♭♭"),
    ("Cb5", "Cb-5", "C♭5"),
    ("C6/9", "C-69", "C6/9"),
    ("C69", "C-69", "C6/9"),
    ("Cm6/9", "C-m69", "Cm6/9"),
    ("C6/9/E", "C-69_E", "C6/9/E"),
    ("Cadd9", "C-add9", "Cadd9"),
    ("C(add9)", "C-add9", "Cadd9"),
    ("Cm(add9)", "C-madd9", "Cm(add9)"),
    ("Cmadd9", "C-madd9", "Cm(add9)"),
    ("C7b9", "C-7b9", "C7♭9"),
    ("C7(b9)", "C-7b9", "C7♭9"),
    ("C7-9", "C-7b9", "C7♭9"),
    ("C7#9", "C-7sharp9", "C7♯9"),
    ("C7(#9)", "C-7sharp9", "C7♯9"),
    ("C7#11", "C-7sharp11", "C7♯11"),
    ("C9#11", "C-9sharp11", "C9♯11"),
    ("Csus2", "C-sus2", "Csus2"),
    ("Csus", "C-sus4", "Csus4"),
    ("Csus4", "C-sus4", "Csus4"),
    ("C7sus4", "C-7sus4", "C7sus4"),
    ("C7sus", "C-7sus4", "C7sus4"),
    ("Cmaj7", "C-maj7", "Cmaj7"),
    ("CM7", "C-maj7", "Cmaj7"),
    ("CΔ", "C-maj7", "Cmaj7"),
    ("CMaj7", "C-maj7", "Cmaj7"),
    ("Cm7", "C-m7", "Cm7"),
    ("C-7", "C-m7", "Cm7"),
    ("Cmin7", "C-m7", "Cm7"),
    ("CmMaj7", "C-mmaj7", "Cm(maj7)"),
    ("Cm(maj7)", "C-mmaj7", "Cm(maj7)"),
    ("CmM7", "C-mmaj7", "Cm(maj7)"),
    ("Cø", "C-m7b5", "Cm7♭5"),
    ("Cm7b5", "C-m7b5", "Cm7♭5"),
    ("Cm7-5", "C-m7b5", "Cm7♭5"),
    ("C°7", "C-dim7", "Cdim7"),
    ("Co7", "C-dim7", "Cdim7"),
    ("Cdim7", "C-dim7", "Cdim7"),
    ("C+", "C-aug", "Caug"),
    ("Caug", "C-aug", "Caug"),
    ("C7#5", "C-7sharp5", "C7♯5"),
    ("C+7", "C-7sharp5", "C7♯5"),
    ("Caug7", "C-7sharp5", "C7♯5"),
    ("C/E", "C_E", "C/E"),
    ("D/F#", "D_Fsharp", "D/F♯"),
    ("Ab/Eb", "Ab_Eb", "A♭/E♭"),
    ("Am/G", "A-m_G", "Am/G"),
    ("C5", "C-5", "C5"),
    ("  Em  ", "E-m", "Em"),
];

#[test]
fn golden_symbols() {
    for (input, id, canonical) in GOLDEN {
        let chord = ok(input, &INTL);
        assert_eq!(chord_to_id(&chord), *id, "{input}");
        assert_eq!(print_chord(&chord, &INTL, UNICODE), *canonical, "{input}");
        assert_eq!(chord_from_id(id), Some(chord), "{id}");
    }
}

#[test]
fn ascii_typography() {
    let chord = ok("F#m7b5/C#", &INTL);
    assert_eq!(print_chord(&chord, &INTL, ASCII), "F#m7b5/C#");
    assert_eq!(
        print_chord(&chord, &INTL, PrintOptions::default()),
        "F♯m7♭5/C♯"
    );
}

#[test]
fn failures_are_data() {
    use ParseErrorCode::*;
    let failures: &[(&str, ParseErrorCode, usize, usize, Option<&str>)] = &[
        ("", Empty, 0, 0, None),
        ("   ", Empty, 0, 0, None),
        ("H7", UnknownRoot, 0, 1, Some("h")),
        ("Lam", UnknownRoot, 0, 1, Some("solfege")),
        ("X", UnknownRoot, 0, 1, None),
        ("C(b5)", UnknownQuality, 1, 4, None),
        ("C/9", UnknownQuality, 1, 2, None),
        ("Cm7/", UnknownQuality, 1, 3, None),
        ("C-5", UnknownQuality, 1, 2, None),
        ("C2", UnknownQuality, 1, 1, None),
        ("Csus#4", UnknownQuality, 1, 5, None),
        ("Ch7", UnknownQuality, 1, 2, None),
        ("C maj7", UnknownQuality, 1, 5, None),
        ("Calt", UnknownQuality, 1, 3, None),
        ("Cbdim7", Unspellable, 0, 6, None),
        ("Fbdim7", Unspellable, 0, 6, None),
        ("Fbbdim", Unspellable, 0, 6, None),
        // Beyond the reference spec: JavaScript whitespace and code-point lengths.
        ("\u{FEFF}C2\u{3000}", UnknownQuality, 1, 1, None),
        ("\u{0085}C", UnknownRoot, 0, 1, None),
        ("C\u{1D12A}", UnknownQuality, 1, 1, None),
        ("SOLm", UnknownRoot, 0, 1, Some("solfege")),
        ("ſi", UnknownRoot, 0, 1, None),
    ];
    for (input, code, offset, length, hint) in failures {
        assert_eq!(
            parse_chord(input, &INTL),
            Err(ParseError {
                code: *code,
                offset: *offset,
                length: *length,
                hint: hint.map(ToString::to_string),
            }),
            "{input:?}"
        );
    }
}

#[test]
fn written_equality() {
    let c = |text: &str| ok(text, &INTL);
    assert!(same_chord(&c("C"), &c("C")));
    assert!(!same_chord(&c("C"), &c("Cm")));
    assert!(!same_chord(&c("C#"), &c("Db")));
    assert!(same_chord(&c("C/E"), &c("C/E")));
    assert!(!same_chord(&c("C/E"), &c("C/Fb")));
    assert!(!same_chord(&c("C/E"), &c("C")));
    assert!(!same_chord(&c("C"), &c("C/E")));
}

#[test]
fn major_seventh_and_minor_seventh_differ() {
    assert_eq!(ok("CM7", &INTL).kind, ChordTypeId::Maj7);
    assert_eq!(ok("Cm7", &INTL).kind, ChordTypeId::Min7);
}

#[test]
fn strict_id_decoder() {
    assert_eq!(chord_from_id("Cb-dim7"), None);
    for bad in [
        "C-M7", "cs-m7", "C-maj", "C-", "Cs-m7", "H-m", "C_", "C-m7_", "C--m", "C-xyz", "",
        "Csharpb", "Cbsharp", "C_G-m", "C-m7_Gb_", "C-m7 ", "Ç",
    ] {
        assert_eq!(chord_from_id(bad), None, "{bad}");
    }
    assert_eq!(
        chord_from_id("Csharpsharp-m_Bbb"),
        Some(Chord {
            root: pc(C, 2),
            kind: ChordTypeId::Min,
            bass: Some(pc(B, -2)),
        })
    );
}

#[test]
fn ids_stay_unique_after_lowercasing() {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for row in &CHORD_TYPES {
        for step in STEPS {
            for alter in -2..=2 {
                let id = chord_to_id(&Chord::new(pc(step, alter), row.id));
                let key = id.to_lowercase();
                if let Some(other) = seen.get(&key) {
                    assert_eq!(other, &id, "{id} collides with {other}");
                }
                seen.insert(key, id);
            }
        }
    }
}

#[test]
fn spelled_tones() {
    assert_eq!(
        chord_tones(&ok("C#m7", &INTL)),
        Ok([pc(C, 1), pc(E, 0), pc(G, 1), pc(B, 0)].to_vec())
    );
    assert_eq!(
        chord_tones(&ok("Ebdim7", &INTL)),
        Ok([pc(E, -1), pc(G, -1), pc(B, -2), pc(D, -2)].to_vec())
    );
}

pub(crate) fn pitch_class_arb(simple: bool) -> impl Strategy<Value = PitchClass> {
    let alters = if simple { -1i64..=1 } else { -2i64..=2 };
    (proptest::sample::select(STEPS.to_vec()), alters)
        .prop_map(|(step, alter)| PitchClass::new(step, Alter::from_value(alter).unwrap()))
}

pub(crate) fn type_arb() -> impl Strategy<Value = ChordTypeId> {
    proptest::sample::select(CHORD_TYPES.iter().map(|row| row.id).collect::<Vec<_>>())
}

/// Spellable chords; chords whose tones need a triple accidental are outside the model.
pub(crate) fn chord_arb(simple: bool) -> impl Strategy<Value = Chord> {
    (
        pitch_class_arb(simple),
        type_arb(),
        proptest::option::of(pitch_class_arb(simple)),
    )
        .prop_map(|(root, kind, bass)| Chord { root, kind, bass })
        .prop_filter("spellable", is_spellable)
}

proptest! {
    #[test]
    fn ids_round_trip(chord in chord_arb(false)) {
        let back = chord_from_id(&chord_to_id(&chord));
        prop_assert!(back.is_some_and(|b| same_chord(&b, &chord)));
    }

    #[test]
    fn parse_of_print_is_the_chord(
        chord in chord_arb(false),
        typography in prop_oneof![Just(Typography::Unicode), Just(Typography::Ascii)],
    ) {
        let text = print_chord(&chord, &INTL, PrintOptions { typography });
        let back = parse_chord(&text, &INTL);
        prop_assert_eq!(back, Ok(chord), "{}", text);
    }

    #[test]
    fn transposition_is_equivariant_and_undoes_itself(chord in chord_arb(true), iv in interval_arb()) {
        // A result that would need a triple accidental (C♭dim7 has B♭♭♭) is an error.
        let moved = transpose_chord(&chord, &iv);
        prop_assume!(moved.is_ok());
        let moved = moved.unwrap();
        let tones: Vec<u8> = chord_tones(&moved).unwrap().into_iter().map(chroma).collect();
        let expected: Vec<u8> = chord_tones(&chord)
            .unwrap()
            .into_iter()
            .map(|tone| ((i64::from(chroma(tone)) + iv.semitones) % 12) as u8)
            .collect();
        prop_assert_eq!(tones, expected);
        prop_assert!(same_chord(&transpose_chord(&moved, &negate(iv)).unwrap(), &chord));
    }

    #[test]
    fn every_type_parses_from_its_symbol(kind in type_arb()) {
        let chord = Chord::new(pc(G, 0), kind);
        prop_assert_eq!(ok(&print_chord(&chord, &INTL, UNICODE), &INTL).kind, kind);
    }
}

/// A made-up dialect: `H` is B natural, the whole token `B` is B flat (it takes no accidentals).
const LETTER_H: Dialect<'static> = Dialect {
    id: "letter-h",
    notes: &[
        ("C", C),
        ("D", D),
        ("E", E),
        ("F", F),
        ("G", G),
        ("A", A),
        ("H", B),
    ],
    specials: &[("B", PitchClass::new(B, Alter::Flat))],
    case_insensitive_notes: false,
    print: DialectPrint {
        notes: ["C", "D", "E", "F", "G", "A", "H"],
        flat_names: [None; 7],
    },
};

/// A made-up dialect read in any case, with a longer name that shares a prefix with a shorter one.
const WORDS: Dialect<'static> = Dialect {
    id: "words",
    notes: &[
        ("c", C),
        ("d", D),
        ("e", E),
        ("f", F),
        ("g", G),
        ("a", A),
        ("b", B),
        ("bee", B),
    ],
    specials: &[],
    case_insensitive_notes: true,
    print: DialectPrint {
        notes: LETTER_NAMES,
        flat_names: [None; 7],
    },
};

fn note(step: Step, alter: i8, length: usize) -> Option<NoteMatch> {
    Some(NoteMatch {
        pc: pc(step, alter),
        length,
    })
}

#[test]
fn a_special_is_a_whole_token() {
    assert_eq!(read_note("B7", 0, &LETTER_H), note(B, -1, 1));
    assert_eq!(read_note("H#", 0, &LETTER_H), note(B, 1, 2));
    assert_eq!(ok("Bm", &LETTER_H), Chord::new(pc(B, -1), ChordTypeId::Min));
    assert_eq!(ok("Hm", &LETTER_H), Chord::new(pc(B, 0), ChordTypeId::Min));
    assert_eq!(
        ok("C/B", &LETTER_H),
        Chord {
            root: pc(C, 0),
            kind: ChordTypeId::Maj,
            bass: Some(pc(B, -1)),
        }
    );
    assert_eq!(
        print_chord(&ok("Hm/B", &LETTER_H), &LETTER_H, UNICODE),
        "Hm/H♭"
    );
}

#[test]
fn names_in_any_case_and_the_longest_wins() {
    assert_eq!(read_note("BEEm", 0, &WORDS), note(B, 0, 3));
    assert_eq!(read_note("Beeb", 0, &WORDS), note(B, -1, 4));
    assert_eq!(read_note("gm", 0, &WORDS), note(G, 0, 1));
    assert_eq!(read_note("x", 0, &WORDS), None);
    assert_eq!(ok("Beem7", &WORDS), Chord::new(pc(B, 0), ChordTypeId::Min7));
    assert_eq!(ok("A#", &WORDS), Chord::new(pc(A, 1), ChordTypeId::Maj));
}

#[test]
fn a_special_and_a_name_the_longer_wins() {
    let mut notes: Vec<(&str, Step)> = LETTERS.to_vec();
    notes.push(("Bee", B));
    let specials = [("Be", PitchClass::new(B, Alter::Flat))];
    let prefixes = Dialect {
        id: "prefixes",
        notes: &notes,
        specials: &specials,
        ..INTL
    };
    assert_eq!(read_note("Be7", 0, &prefixes), note(B, -1, 2));
    assert_eq!(read_note("Bee7", 0, &prefixes), note(B, 0, 3));
    assert_eq!(read_note("B7", 0, &prefixes), note(B, 0, 1));
    assert_eq!(read_note("xB", 1, &prefixes), note(B, 0, 1));
}

/// A flat name replaces the letter; the accidentals still follow it, as in the reference.
#[test]
fn flat_names_print_for_flats() {
    let flat_names = Dialect {
        id: "flat-names",
        print: DialectPrint {
            notes: LETTER_NAMES,
            flat_names: [None, None, Some("Es"), None, None, Some("As"), None],
        },
        ..INTL
    };
    assert_eq!(
        print_chord(&ok("Ebm/Ab", &INTL), &flat_names, UNICODE),
        "Es♭m/As♭"
    );
    assert_eq!(print_chord(&ok("E/A#", &INTL), &flat_names, ASCII), "E/A#");
}
