//! MIDI, outside the format: a Standard MIDI File reader and writer and the export of a song to
//! MIDI (feature `midi`, default).
//!
//! - [`read_smf`] reads the bytes of a Standard MIDI File (format 0, 1 or 2, ticks per quarter) into
//!   a small model, [`Smf`]: tracks of events at absolute ticks. Errors are data ([`MidiError`]: a
//!   code and a byte offset); the reader never panics and never allocates by a size it was told
//!   rather than one it has read ([`SmfLimits`]).
//! - [`write_smf`] writes the model back: canonical bytes, no running status, so the same model
//!   always gives the same bytes and `read_smf(&write_smf(x)) == Ok(x)` for every valid `x`.
//! - [`smf_json`] prints the model as JSON (the corpus and `muss smf --json`).
//!
//! The import of MIDI into `muss` (quantization, voices, fretting) is not here: it is built on
//! [`read_smf`] elsewhere.

mod json;
mod read;
mod smf;
mod write;

pub use json::smf_json;
pub use read::{SMF_LIMITS, SmfLimits, read_smf, read_smf_with};
pub use smf::{Event, EventKind, MidiError, MidiErrorCode, Smf, Track, meta};
pub use write::write_smf;
