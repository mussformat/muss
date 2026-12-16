//! Every family module of the core: what the corpus — the contract of the format — is read with,
//! and what a product with all instruments registers.

use super::fretted::FRETTED;
use super::keyboard::KEYBOARD;
use crate::song::family::SongFamily;

/// `fretted` and `keyboard`. [`DEFAULT_FAMILIES`](crate::DEFAULT_FAMILIES) registers `fretted` only,
/// so a guitar-only product keeps `keyboard` out of its reading.
pub static CORE_FAMILIES: &[&dyn SongFamily] = &[&FRETTED, &KEYBOARD];
