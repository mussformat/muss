//! The model of a Standard MIDI File: what [`read_smf`](super::read_smf) gives and
//! [`write_smf`](super::write_smf) takes.

use alloc::vec::Vec;
use core::fmt;

/// A Standard MIDI File.
///
/// A **valid** `Smf` — one [`write_smf`](super::write_smf) writes and
/// [`read_smf`](super::read_smf) reads back equal — has `format` 0 (with exactly one track), 1 or 2;
/// `division` 1…32767; at most 65535 tracks; and valid tracks ([`Track`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Smf {
    /// 0 — one track; 1 — tracks that sound together (the first is the conductor by convention);
    /// 2 — independent sequences.
    pub format: u16,
    /// Ticks per quarter note. SMPTE time division is not read.
    pub division: u16,
    /// The tracks, in file order.
    pub tracks: Vec<Track>,
}

/// A track: its events in order and the tick of its end (the End of Track meta event, which is not
/// an event of the model).
///
/// Valid: ticks never decrease; no two successive ticks (and the last tick and `end`) are more than
/// 0x0FFF_FFFF apart; `end` is at or after the last tick; every event is valid ([`EventKind`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Track {
    /// The events, in file order (ticks never decrease).
    pub events: Vec<Event>,
    /// The tick of End of Track. A track read without one ends at its last event.
    pub end: u64,
}

/// An event at an absolute tick from the start of its track.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Event {
    /// Absolute ticks.
    pub tick: u64,
    /// What happens.
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub kind: EventKind,
}

/// The type bytes of meta events.
pub mod meta {
    /// Free text.
    pub const TEXT: u8 = 0x01;
    /// Copyright notice.
    pub const COPYRIGHT: u8 = 0x02;
    /// Sequence or track name.
    pub const TRACK_NAME: u8 = 0x03;
    /// Instrument name.
    pub const INSTRUMENT_NAME: u8 = 0x04;
    /// A syllable of a lyric.
    pub const LYRIC: u8 = 0x05;
    /// A marker (a rehearsal letter, a section name).
    pub const MARKER: u8 = 0x06;
    /// A cue point.
    pub const CUE_POINT: u8 = 0x07;
    /// End of Track: [`Track::end`](super::Track::end), never an event.
    pub const END_OF_TRACK: u8 = 0x2F;
    /// Tempo: [`EventKind::Tempo`](super::EventKind::Tempo).
    pub const TEMPO: u8 = 0x51;
    /// Time signature: [`EventKind::TimeSignature`](super::EventKind::TimeSignature).
    pub const TIME_SIGNATURE: u8 = 0x58;
    /// Key signature: [`EventKind::KeySignature`](super::EventKind::KeySignature).
    pub const KEY_SIGNATURE: u8 = 0x59;

    /// Whether a meta type is text: 0x01…0x0F.
    pub const fn is_text(kind: u8) -> bool {
        kind >= 0x01 && kind <= 0x0F
    }

    /// Whether a meta type is one the model types: text, End of Track, tempo, time and key
    /// signature. The others are [`EventKind::Meta`](super::EventKind::Meta).
    pub const fn is_typed(kind: u8) -> bool {
        is_text(kind)
            || kind == END_OF_TRACK
            || kind == TEMPO
            || kind == TIME_SIGNATURE
            || kind == KEY_SIGNATURE
    }
}

/// What an event is. Channels are 0…15, data values 0…127.
///
/// A note-on with velocity 0 is kept as it is written (a note-on) so that bytes read back the same;
/// it ends a note all the same: see [`EventKind::is_note_off`].
///
/// Valid: channels ≤ 15; keys, velocities, controllers, programs, pressures and values ≤ 127; a
/// pitch bend ≤ 16383; a tempo 1…0xFF_FFFF; a key signature −7…7; a text meta type 0x01…0x0F; an
/// other meta type not typed ([`meta::is_typed`]); data at most 0x0FFF_FFFF bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(
        tag = "type",
        rename_all = "kebab-case",
        rename_all_fields = "camelCase"
    )
)]
pub enum EventKind {
    /// `8n key velocity`.
    NoteOff {
        /// The channel.
        channel: u8,
        /// The key, 60 is middle C.
        key: u8,
        /// The release velocity.
        velocity: u8,
    },
    /// `9n key velocity`.
    NoteOn {
        /// The channel.
        channel: u8,
        /// The key, 60 is middle C.
        key: u8,
        /// The velocity; 0 ends the note.
        velocity: u8,
    },
    /// `An key pressure`: polyphonic aftertouch.
    KeyPressure {
        /// The channel.
        channel: u8,
        /// The key.
        key: u8,
        /// The pressure.
        pressure: u8,
    },
    /// `Bn controller value`.
    ControlChange {
        /// The channel.
        channel: u8,
        /// The controller.
        controller: u8,
        /// The value.
        value: u8,
    },
    /// `Cn program`.
    ProgramChange {
        /// The channel.
        channel: u8,
        /// The program, 0…127 (General MIDI numbers from 0: 0 is the acoustic grand piano).
        program: u8,
    },
    /// `Dn pressure`: channel aftertouch.
    ChannelPressure {
        /// The channel.
        channel: u8,
        /// The pressure.
        pressure: u8,
    },
    /// `En lsb msb`: 14 bits, 8192 is the centre.
    PitchBend {
        /// The channel.
        channel: u8,
        /// 0…16383.
        value: u16,
    },
    /// Meta 0x51: microseconds per quarter note.
    Tempo {
        /// 1…0xFF_FFFF; 500000 is 120 quarters a minute.
        micros_per_quarter: u32,
    },
    /// Meta 0x58.
    TimeSignature {
        /// Beats in a bar.
        numerator: u8,
        /// The beat as a power of two: 2 is a quarter.
        denominator_power: u8,
        /// MIDI clocks per metronome click.
        clocks_per_click: u8,
        /// Notated 32nd notes per quarter (8).
        thirty_seconds_per_quarter: u8,
    },
    /// Meta 0x59.
    KeySignature {
        /// Sharps (positive) or flats (negative), −7…7.
        sharps: i8,
        /// A minor key.
        minor: bool,
    },
    /// A text meta event (types 0x01…0x0F: [`meta`]); the bytes as written, usually ASCII or UTF-8.
    Text {
        /// The meta type.
        meta: u8,
        /// The text.
        #[cfg_attr(feature = "serde", serde(with = "text_bytes"))]
        text: Vec<u8>,
    },
    /// Any other meta event, kept as data.
    Meta {
        /// The meta type.
        meta: u8,
        /// The data.
        data: Vec<u8>,
    },
    /// `F0` system exclusive: the bytes after the length (usually ending with `F7`).
    SysEx {
        /// The data.
        data: Vec<u8>,
    },
    /// `F7` escape: bytes sent as they are.
    Escape {
        /// The data.
        data: Vec<u8>,
    },
}

impl EventKind {
    /// The channel of a channel message.
    pub const fn channel(&self) -> Option<u8> {
        match *self {
            EventKind::NoteOff { channel, .. }
            | EventKind::NoteOn { channel, .. }
            | EventKind::KeyPressure { channel, .. }
            | EventKind::ControlChange { channel, .. }
            | EventKind::ProgramChange { channel, .. }
            | EventKind::ChannelPressure { channel, .. }
            | EventKind::PitchBend { channel, .. } => Some(channel),
            _ => None,
        }
    }

    /// Whether it ends a note: a note-off, or a note-on with velocity 0.
    pub const fn is_note_off(&self) -> bool {
        matches!(
            self,
            EventKind::NoteOff { .. } | EventKind::NoteOn { velocity: 0, .. }
        )
    }

    /// Whether it starts a note: a note-on with a velocity above 0.
    pub const fn is_note_on(&self) -> bool {
        matches!(self, EventKind::NoteOn { velocity, .. } if *velocity > 0)
    }
}

/// Why bytes are not a Standard MIDI File this reader takes: a code and the byte offset (from 0)
/// where it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MidiError {
    /// What is wrong.
    pub code: MidiErrorCode,
    /// Where, in bytes from the start.
    pub offset: usize,
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.code.as_str(), self.offset)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for MidiError {}

/// The codes of [`MidiError`]; [`MidiErrorCode::as_str`] is the word the corpus writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MidiErrorCode {
    /// `too-large`: more bytes than [`SmfLimits::bytes`](super::SmfLimits::bytes).
    TooLarge,
    /// `not-smf`: the bytes do not start with an `MThd` chunk.
    NotSmf,
    /// `bad-header`: the `MThd` chunk is shorter than 6 bytes.
    BadHeader,
    /// `bad-format`: a format other than 0, 1, 2.
    BadFormat,
    /// `smpte-division`: time division in SMPTE frames, not ticks per quarter.
    SmpteDivision,
    /// `bad-division`: 0 ticks per quarter.
    BadDivision,
    /// `track-count`: the `MTrk` chunks are not as many as the header says, or format 0 has other
    /// than one.
    TrackCount,
    /// `too-many-tracks`: more tracks than [`SmfLimits::tracks`](super::SmfLimits::tracks).
    TooManyTracks,
    /// `truncated`: a chunk or an event runs past the end of its data.
    Truncated,
    /// `bad-vlq`: a variable-length quantity longer than 4 bytes.
    BadVlq,
    /// `no-running-status`: a data byte where a status byte is due and no running status.
    NoRunningStatus,
    /// `bad-status`: a status byte a file may not hold (0xF1…0xF6, 0xF8…0xFE).
    BadStatus,
    /// `bad-data`: a byte of 0x80 or more inside a channel message.
    BadData,
    /// `bad-meta`: End of Track, tempo, time or key signature of the wrong length or value.
    BadMeta,
    /// `too-many-events`: more events than [`SmfLimits::events`](super::SmfLimits::events).
    TooManyEvents,
}

impl MidiErrorCode {
    /// The word: `truncated`.
    pub const fn as_str(self) -> &'static str {
        match self {
            MidiErrorCode::TooLarge => "too-large",
            MidiErrorCode::NotSmf => "not-smf",
            MidiErrorCode::BadHeader => "bad-header",
            MidiErrorCode::BadFormat => "bad-format",
            MidiErrorCode::SmpteDivision => "smpte-division",
            MidiErrorCode::BadDivision => "bad-division",
            MidiErrorCode::TrackCount => "track-count",
            MidiErrorCode::TooManyTracks => "too-many-tracks",
            MidiErrorCode::Truncated => "truncated",
            MidiErrorCode::BadVlq => "bad-vlq",
            MidiErrorCode::NoRunningStatus => "no-running-status",
            MidiErrorCode::BadStatus => "bad-status",
            MidiErrorCode::BadData => "bad-data",
            MidiErrorCode::BadMeta => "bad-meta",
            MidiErrorCode::TooManyEvents => "too-many-events",
        }
    }
}

/// Every code of [`MidiErrorCode`], in the order of the enum: the closed list of the MIDI reader.
pub const MIDI_ERROR_CODES: [MidiErrorCode; 15] = [
    MidiErrorCode::TooLarge,
    MidiErrorCode::NotSmf,
    MidiErrorCode::BadHeader,
    MidiErrorCode::BadFormat,
    MidiErrorCode::SmpteDivision,
    MidiErrorCode::BadDivision,
    MidiErrorCode::TrackCount,
    MidiErrorCode::TooManyTracks,
    MidiErrorCode::Truncated,
    MidiErrorCode::BadVlq,
    MidiErrorCode::NoRunningStatus,
    MidiErrorCode::BadStatus,
    MidiErrorCode::BadData,
    MidiErrorCode::BadMeta,
    MidiErrorCode::TooManyEvents,
];

impl MidiErrorCode {
    /// What the code means, in English words for a person: `truncated` is "a chunk or an event runs
    /// past the end of its data".
    pub const fn describe(self) -> &'static str {
        match self {
            MidiErrorCode::TooLarge => "the file is larger than the limit",
            MidiErrorCode::NotSmf => "the bytes do not start with an MThd chunk",
            MidiErrorCode::BadHeader => "the MThd chunk is shorter than 6 bytes",
            MidiErrorCode::BadFormat => "the format is not 0, 1 or 2",
            MidiErrorCode::SmpteDivision => {
                "the time division is in SMPTE frames, not ticks per quarter"
            }
            MidiErrorCode::BadDivision => "the time division is 0 ticks per quarter",
            MidiErrorCode::TrackCount => {
                "the MTrk chunks are not as many as the header says, or format 0 has other than one"
            }
            MidiErrorCode::TooManyTracks => "more tracks than the limit",
            MidiErrorCode::Truncated => "a chunk or an event runs past the end of its data",
            MidiErrorCode::BadVlq => "a variable-length quantity is longer than 4 bytes",
            MidiErrorCode::NoRunningStatus => {
                "a data byte where a status byte is due and there is no running status"
            }
            MidiErrorCode::BadStatus => "a status byte a file may not hold (0xF1-0xF6, 0xF8-0xFE)",
            MidiErrorCode::BadData => "a byte of 0x80 or more inside a channel message",
            MidiErrorCode::BadMeta => {
                "End of Track, tempo, time or key signature of the wrong length or value"
            }
            MidiErrorCode::TooManyEvents => "more events than the limit",
        }
    }
}

impl fmt::Display for MidiErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Text bytes in serde: a string when they are UTF-8, else an array of bytes; either reads back.
#[cfg(feature = "serde")]
mod text_bytes {
    use alloc::string::String;
    use alloc::vec::Vec;

    pub fn serialize<S: serde::Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        match core::str::from_utf8(bytes) {
            Ok(text) => s.serialize_str(text),
            Err(_) => s.collect_seq(bytes),
        }
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Either {
            Text(String),
            Bytes(Vec<u8>),
        }
        Ok(match <Either as serde::Deserialize>::deserialize(d)? {
            Either::Text(t) => t.into_bytes(),
            Either::Bytes(b) => b,
        })
    }
}
