//! MIDI, outside the format: a Standard MIDI File reader and writer and the export of a song to
//! MIDI (feature `midi`, default).
//!
//! - [`read_smf`] reads the bytes of a Standard MIDI File (format 0, 1 or 2, ticks per quarter) into
//!   a small model, [`Smf`]: tracks of events at absolute ticks. Errors are data ([`MidiError`]: a
//!   code and a byte offset); the reader never panics and never allocates by a size it was told
//!   rather than one it has read ([`SmfLimits`]).
//! - [`write_smf`] writes the model back: canonical bytes, no running status, so the same model
//!   always gives the same bytes and `read_smf(&write_smf(x)) == Ok(x)` for every valid `x`.
//! - [`song_to_smf`] (and [`songs_to_smf`] for arrangements that sound together) plays a song into
//!   a format 1 file: a conductor track (tempo, meter, key, section markers) and a track of notes,
//!   repeats and voltas unrolled in play order. What maps to what is in the specification, section
//!   "MIDI (outside the format)".
//! - [`smf_json`] prints the model as JSON (the corpus and `muss smf --json`).
//! - [`smf_notes`] pairs note-ons with their note-offs: the notes of a file, in ticks.
//! - [`gm_drum`] names a General MIDI percussion key (`spec/gm-drums.json`, non-normative).
//!
//! The import of MIDI into `muss` (quantization, voices, fretting) is not here: it is built on
//! [`read_smf`] elsewhere.

mod export;
mod gm_drums;
mod json;
mod notes;
mod read;
mod smf;
mod write;

pub use export::{
    MidiExportError, MidiExportOptions, default_program, exports_to_midi, song_to_smf, songs_to_smf,
};
pub use gm_drums::{GM_DRUMS, GmDrum, gm_drum, gm_drum_key};
pub use json::smf_json;
pub use notes::{SmfNote, smf_notes};
pub use read::{SMF_LIMITS, SmfLimits, read_smf, read_smf_with};
pub use smf::{Event, EventKind, MIDI_ERROR_CODES, MidiError, MidiErrorCode, Smf, Track, meta};
pub use write::write_smf;
