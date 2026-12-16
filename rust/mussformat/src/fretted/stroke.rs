//! A stroke of the right hand — the content of a `Music<Stroke>` note. Types only: the format reads
//! strokes in `strum=` patterns, the sound realises them.

/// Which way the hand moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Direction {
    /// `down`: towards the floor, from the thickest string.
    Down,
    /// `up`: from the thinnest string.
    Up,
}

impl Direction {
    /// The word: `down` or `up`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Direction::Down => "down",
            Direction::Up => "up",
        }
    }
}

/// A stroke of the right hand.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum Stroke {
    /// A sweep over the sounding strings. `Down` hits all of them, or only the `strings` thinnest
    /// (`D:4`); `Up` hits the `strings` thinnest, 4 by default.
    Strum {
        /// The direction.
        dir: Direction,
        /// Loudness, 0…1.
        velocity: f64,
        /// How many of the thinnest strings, if written.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        strings: Option<u8>,
    },
    /// The same sweep with the left hand muting: short, dark hits (`x`).
    Mute {
        /// The direction.
        dir: Direction,
        /// Loudness, 0…1.
        velocity: f64,
        /// How many of the thinnest strings, if written.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        strings: Option<u8>,
    },
    /// The hand passes the strings without touching them: no sound, a cell of the grid.
    Miss {
        /// The direction.
        dir: Direction,
    },
    /// The sounding strings fall silent (`.`, a reggae chop): zero-velocity notes on every string.
    Damp,
    /// One string by its role in the shape.
    Pluck {
        /// Which string.
        target: StringTarget,
        /// Loudness, 0…1.
        velocity: f64,
    },
}

/// A string by its role: `Bass` — the lowest sounding string; `AltBass` — the alternate bass;
/// `Treble` rank 1 — the highest, 2 — the next one down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "role", rename_all = "kebab-case")
)]
pub enum StringTarget {
    /// `bass`.
    Bass,
    /// `alt-bass`.
    AltBass,
    /// `treble` by rank from the top, 1…9.
    Treble {
        /// 1 is the highest string.
        rank: u8,
    },
}
