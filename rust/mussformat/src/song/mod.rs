//! The song: the model of a `muss` work, its reader, checks, printer, hashes, timeline and notes in
//! ticks; with the `algebra` feature, the song algebra (spans, slice, concat, repeat, mix, origins).

#[cfg(feature = "algebra")]
pub mod algebra;
pub mod atom_music;
pub mod bar;
pub mod check;
pub mod codes;
pub mod describe;
pub mod durations;
pub mod extension;
pub mod families;
pub mod family;
pub mod form_music;
pub mod lex;
pub mod lyrics;
#[cfg(feature = "algebra")]
pub mod mix;
#[cfg(feature = "algebra")]
pub mod origin;
pub mod parse_work;
pub mod print;
pub mod print_work;
pub mod project;
pub mod read;
pub mod read_lines;
pub mod sha256;
pub mod source;
#[cfg(feature = "algebra")]
pub mod span;
pub mod timeline;
pub mod to_music;
pub mod types;
pub mod values;
