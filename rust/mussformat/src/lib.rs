//! The `muss` music format: read, check and print a work, its hashes and skeleton `rev`, the song
//! algebra and the notes in ticks.
//!
//! A port of the TypeScript reference reader; both pass the conformance corpus of the repository.
//!
//! The reader of a work: [`parse_work`] reads a text into a [`WorkDoc`] (or every issue, as data),
//! [`print_work`] prints its canonical text, [`arrangement`] projects one arrangement to a
//! [`SongDoc`], [`work_hashes`] and [`skeleton_rev`] give the facts every reader agrees on.
//!
//! The notes in ticks: [`to_music`] (tab and chart), [`keyboard_music`]. With the `algebra` feature
//! (default), the song algebra: [`slice()`], [`concat()`], [`concat_all`], [`repeat_song`],
//! [`empty_song`], [`mix`], [`origin_of`], [`span_of_origin`] over [`Span`]s of played bars.
//!
//! With the `midi` feature (default), Standard MIDI Files: [`read_smf`], [`write_smf`] and the export
//! of a song, [`song_to_smf`] (module [`midi`](mod@midi)).
//!
//! For producers of `muss` (converters, editors): [`spell_ticks`] and [`check_tuplet_runs`],
//! [`key_from_signature`], [`bar_attributes`] (the inverse of [`bar_contexts`]), [`atom_music`] (the
//! atoms of any family in ticks) and the non-normative instrument registry, [`instrument`]. With
//! `midi`: [`smf_notes`] and the General MIDI drum map, [`gm_drum`].
//!
//! The music model and the theory it needs: pitches, keys, chords in INTL, meters, tempo, ticks,
//! music as an algebra and strum patterns. The step of a strum pattern is [`PatternStep`], apart
//! from a pitch's [`Step`].
#![no_std]
#![cfg_attr(doctest, doc = include_str!("../README.md"))]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod fretted;
pub mod instruments;
mod js;
#[cfg(feature = "midi")]
pub mod midi;
pub mod music;
pub mod patterns;
pub mod song;
pub mod theory;
pub mod time;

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

pub use theory::key::{
    Key, Mode, interval_in_key, key_from_signature, key_signature, same_key, spell_midi,
};

pub use song::values::{parse_key, parse_meter, parse_pitch, print_key, print_meter, print_pitch};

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

pub use theory::numeral::{
    Numeral, NumeralError, NumeralErrorCode, chord_of_numeral, has_numeral, parse_numeral,
    print_numeral, scale_degree,
};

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

pub use song::types::{
    Arrangement, ChordMark, CommentMap, DYNAMICS, Dynamic, Extra, HAIRPINS, Hairpin, KeyChange,
    KeyNote, LyricLine, LyricsLayer, OpaqueNote, SECTION_ROLES, SONG_FORMAT, SONG_LIMITS,
    SectionOrigin, SongBar, SongBeat, SongComments, SongDoc, SongExtraBlock, SongLevel, SongLimits,
    SongMeta, SongNotation, SongRef, SongReview, SongSection, SongStatus, SongTrack,
    TAB_EFFECT_ORDER, TabEffect, TabNote, WORK_LIMITS, WorkDoc, WorkEnd, WorkLimits, WorkMeta,
    WorkNote, WorkSignature,
};

pub use song::codes::{
    ArgValue, SONG_ISSUE_CODES, SongIssue, SongIssueArgs, SongIssueCode, SongPhase, SongResult,
    SongSeverity, by_code_point, compare_issues,
};

pub use song::durations::{
    DurationSpelling, IncompleteTuplet, NOTE_VALUES, SPELL_LIMIT, SpellGrid, TUPLETS,
    allowed_durations, check_tuplet_runs, duration_spelling, print_duration, spell_ticks,
    spelling_ticks, tuplet_time,
};

pub use song::check::{FormPlace, SongPath, SongProblem, check_song};

pub use song::describe::describe_issue;

pub use song::timeline::{
    BarAttributes, BarContext, PlayStep, PlayedBar, RepeatGroup, SectionSpan, SongTimeline,
    TimelineError, bar_attributes, bar_contexts, played_bar_at, repeat_groups, section_start,
    song_timeline, to_doc_tick, to_perf_ticks, unroll,
};

pub use song::to_music::{ChordRef, NoteRef, SongChord, SongMusic, SongNote, to_music};

pub use song::form_music::{form_music, voice_of};

pub use song::atom_music::{AtomNote, atom_music};

#[cfg(feature = "midi")]
pub use midi::{
    Event as MidiEvent, EventKind as MidiEventKind, GM_DRUMS, GmDrum, MIDI_ERROR_CODES, MidiError,
    MidiErrorCode, MidiExportError, MidiExportOptions, SMF_LIMITS, Smf, SmfLimits, SmfNote,
    Track as MidiTrack, default_program, exports_to_midi, gm_drum, gm_drum_key, read_smf,
    read_smf_with, smf_json, smf_notes, song_to_smf, songs_to_smf, write_smf,
};

#[cfg(feature = "algebra")]
pub use song::span::{
    Span, SpanError, Spot, span_of_bars, span_of_entries, spot_at, spot_index, whole,
};

#[cfg(feature = "algebra")]
pub use song::algebra::{
    ConcatError, ConcatResult, SliceError, concat, concat_all, empty as empty_song,
    repeat as repeat_song, same_track, slice,
};

#[cfg(feature = "algebra")]
pub use song::origin::{OriginSpan, SongPlace, origin_of, span_of_origin};

#[cfg(feature = "algebra")]
pub use song::mix::{MixError, MixErrorCode, MixResult, mix};

pub use song::parse_work::{
    Normalizer, ParsedWork, WorkHashes, WorkParseOptions, WorkResult, parse_work, with_hashes,
    work_hashes,
};

pub use song::print_work::{PrintOptions as WorkPrintOptions, print_work};

pub use song::project::{arrangement, chain_of, embed, skeleton_rev};

pub use song::read::{DEFAULT_FAMILIES, FamilyRegistry, WorkSource};

pub use song::family::{NoteStrength, OpaqueFamily, SongFamily, sort_beat_notes};

pub use song::families::core::CORE_FAMILIES;

pub use song::families::fretted::FRETTED;

pub use song::families::fretted_pitch::pitch_of;

pub use song::families::fretted_music::{ChartBar, ChartMusic, chart_bars, chart_music, tab_music};

pub use song::families::keyboard::{KEYBOARD, key_pitch_of, keyboard_range};

pub use song::families::keyboard_music::{KeyMusicNote, keyboard_music};

pub use song::extension::{
    ExtensionData, ExtensionFault, decode_base64, extension_data, extension_fault,
};

pub use song::sha256::sha256;

pub use instruments::{Instrument, Tuning, instrument, instruments};
