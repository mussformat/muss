// The table of `spec/instruments.json`, written by `tools/registry/gen.mjs` (a test holds the two
// equal: `instruments_json_is_the_table`). Do not edit by hand.

/// Every instrument of the registry, in the order of `spec/instruments.json`.
static INSTRUMENTS: &[Instrument] = &[
    Instrument {
        id: "guitar-6-std",
        family: "fretted",
        name: "Six-string guitar",
        strings: Some(6),
        frets: Some(24),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard",
                pitches: &[
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "drop-d",
                name: "Drop D",
                pitches: &[
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "eb-std",
                name: "E flat standard (half step down)",
                pitches: &[
                    Pitch { step: Step::E, alter: Alter::Flat, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Flat, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Flat, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Flat, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Flat, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Flat, octave: 4 },
                ],
            },
            Tuning {
                id: "d-std",
                name: "D standard (whole step down)",
                pitches: &[
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::F, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "drop-c",
                name: "Drop C",
                pitches: &[
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::F, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "open-g",
                name: "Open G",
                pitches: &[
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "dadgad",
                name: "DADGAD",
                pitches: &[
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 4 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "guitar-7-std",
        family: "fretted",
        name: "Seven-string guitar",
        strings: Some(7),
        frets: Some(24),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard",
                pitches: &[
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "drop-a",
                name: "Drop A",
                pitches: &[
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "guitar-12-std",
        family: "fretted",
        name: "Twelve-string guitar",
        strings: Some(12),
        frets: Some(20),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard, in courses (octave string first in the four lower ones)",
                pitches: &[
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "bass-4-std",
        family: "fretted",
        name: "Four-string bass",
        strings: Some(4),
        frets: Some(24),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard",
                pitches: &[
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                ],
            },
            Tuning {
                id: "drop-d",
                name: "Drop D",
                pitches: &[
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "bass-5-std",
        family: "fretted",
        name: "Five-string bass",
        strings: Some(5),
        frets: Some(24),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard",
                pitches: &[
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 0 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "bass-6-std",
        family: "fretted",
        name: "Six-string bass",
        strings: Some(6),
        frets: Some(24),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard",
                pitches: &[
                    Pitch { step: Step::B, alter: Alter::Natural, octave: 0 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 1 },
                    Pitch { step: Step::D, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 2 },
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 3 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "ukulele-std",
        family: "fretted",
        name: "Ukulele",
        strings: Some(4),
        frets: Some(18),
        tunings: &[
            Tuning {
                id: "standard",
                name: "Standard, re-entrant (high G)",
                pitches: &[
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 4 },
                ],
            },
            Tuning {
                id: "low-g",
                name: "Low G",
                pitches: &[
                    Pitch { step: Step::G, alter: Alter::Natural, octave: 3 },
                    Pitch { step: Step::C, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::E, alter: Alter::Natural, octave: 4 },
                    Pitch { step: Step::A, alter: Alter::Natural, octave: 4 },
                ],
            },
        ],
        range: None,
    },
    Instrument {
        id: "piano-88",
        family: "keyboard",
        name: "Piano, 88 keys",
        strings: None,
        frets: None,
        tunings: &[
        ],
        range: Some([
            Pitch { step: Step::A, alter: Alter::Natural, octave: 0 },
            Pitch { step: Step::C, alter: Alter::Natural, octave: 8 },
        ]),
    },
    Instrument {
        id: "piano-61",
        family: "keyboard",
        name: "Keyboard, 61 keys",
        strings: None,
        frets: None,
        tunings: &[
        ],
        range: Some([
            Pitch { step: Step::C, alter: Alter::Natural, octave: 2 },
            Pitch { step: Step::C, alter: Alter::Natural, octave: 7 },
        ]),
    },
];
