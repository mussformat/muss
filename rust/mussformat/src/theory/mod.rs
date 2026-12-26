//! The theory the format needs: spelled pitches, intervals, keys, chord types, chord symbols in a
//! dialect and chord ids.

pub mod chord;
pub mod chord_id;
pub mod chord_types;
pub mod dialects;
pub mod interval;
pub mod key;
pub mod numeral;
pub mod pitch;
pub mod symbol;

#[cfg(test)]
mod symbol_spec;
