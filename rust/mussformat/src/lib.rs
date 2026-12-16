//! The `muss` music format: read, check and print a work, its hashes and skeleton `rev`, the song
//! algebra and the notes in ticks.
//!
//! A port of the TypeScript reference reader; both pass the conformance corpus of the repository.
#![no_std]

extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

/// The version of the format this crate reads: the header line `muss 1`.
pub const FORMAT: u32 = 1;
