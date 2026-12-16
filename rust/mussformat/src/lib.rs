//! The `muss` music format: read, check and print a work, its hashes and skeleton `rev`, the song
//! algebra and the notes in ticks.
//!
//! A port of the TypeScript reference reader; both pass the conformance corpus of the repository.
//!
//! The music model and the theory it needs: pitches, keys, chords in INTL, meters, tempo, ticks,
//! music as an algebra and strum patterns. The step of a strum pattern is [`PatternStep`], apart
//! from a pitch's [`Step`].
#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod fretted;
mod js;
pub mod music;
pub mod patterns;
pub mod theory;
pub mod time;

// NFC normalization arrives with the reader; until then the optional dependency is only declared.
#[cfg(feature = "nfc")]
use unicode_normalization as _;

/// The version of the format this crate reads: the header line `muss 1`.
pub const FORMAT: u32 = 1;

pub use theory::pitch::{
    Alter, Pitch, PitchClass, STEPS, Step, chroma, midi, pitch_class_of, same_pitch_class,
    same_sounding, same_written, sharp_spelling,
};

pub use theory::interval::{
    Interval, IntervalError, TransposeError, UNISON, add_intervals, between, interval, negate,
    respell, same_interval, transpose_pitch, transpose_pitch_class,
};

pub use theory::key::{Key, Mode, interval_in_key, key_signature, same_key};

pub use theory::chord_types::{
    CHORD_TYPES, ChordTypeId, ChordTypeRow, Level, UnknownChordType, chord_type, is_chord_type_id,
};

pub use theory::chord::{
    Chord, chord_intervals, chord_tones, is_spellable, same_chord, transpose_chord,
};

pub use theory::dialects::{Dialect, DialectPrint, INTL, LETTERS};

pub use theory::symbol::{
    ParseError, ParseErrorCode, ParseResult, PrintOptions, Typography, parse_chord, print_chord,
    print_note, quality_symbol,
};

pub use theory::chord_id::{chord_from_id, chord_to_id, root_to_id};

pub use time::ticks::{EIGHTH, HALF, PPQ, QUARTER, SIXTEENTH, Ticks, WHOLE, dotted, tuplet};

pub use time::tempo::{
    Swing, TempoError, TempoMap, TempoPoint, check_tempo_map, scale_tempo, seconds_at, swing_tick,
    tempo_at, tempo_map, ticks_at,
};

pub use time::meter::{
    BarPosition, COMMON_TIME, Meter, MeterChange, MeterError, MeterMap, MeterPoint, Pulse, bar_at,
    bar_start, bar_ticks, check_meter, constant_meter, is_meter, meter_at, meter_map, pulse,
    same_meter,
};

pub use music::music::{
    Control, Music, MusicError, duration, map_music, mark, note, par, repeat, rest, seq, transpose,
};

pub use music::perform::{
    MusicEvent, PerformError, PerformOptions, Performance, Section, Transposer, perform,
};

pub use patterns::notation::{
    Atom, BarGrid, Pattern, PatternError, PatternErrorCode, PatternIssue, PatternResult,
    Step as PatternStep, StepBody, VELOCITY, Velocities, parse_pattern, print_pattern,
};

pub use patterns::pendulum::{
    HandStroke, PENDULUM_UNITS, aligned_unit, hand_direction, pendulum_unit,
};

pub use fretted::stroke::{Direction, StringTarget, Stroke};
