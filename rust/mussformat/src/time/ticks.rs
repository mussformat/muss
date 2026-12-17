//! Musical time in integer ticks. PPQ 960 = 2⁶·3·5: triplets and quintuplets of every common value
//! are whole numbers. Seconds come later, from the tempo map.

/// A count of ticks.
pub type Ticks = i64;

/// Ticks per quarter note.
pub const PPQ: Ticks = 960;
/// A whole note.
pub const WHOLE: Ticks = 4 * PPQ;
/// A half note.
pub const HALF: Ticks = 2 * PPQ;
/// A quarter note.
pub const QUARTER: Ticks = PPQ;
/// An eighth note.
pub const EIGHTH: Ticks = PPQ / 2;
/// A sixteenth note.
pub const SIXTEENTH: Ticks = PPQ / 4;

/// `n` notes in the time of `in_time_of` such notes: `tuplet(EIGHTH, 3, 2)` is an eighth triplet.
/// `None` when the result is not a whole number of ticks.
pub const fn tuplet(value: Ticks, n: i64, in_time_of: i64) -> Option<Ticks> {
    let Some(total) = value.checked_mul(in_time_of) else {
        return None;
    };
    match total.checked_rem(n) {
        Some(0) => total.checked_div(n),
        _ => None,
    }
}

/// A dotted value: one and a half. `None` when it is not a whole number of ticks.
pub const fn dotted(value: Ticks) -> Option<Ticks> {
    tuplet(value, 2, 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triplets_and_quintuplets_are_whole() {
        assert_eq!(PPQ, 960);
        assert_eq!(tuplet(EIGHTH, 3, 2), Some(320));
        assert_eq!(tuplet(QUARTER, 5, 4), Some(768));
        assert_eq!(tuplet(WHOLE, 6, 4), Some(2560));
        assert_eq!(dotted(QUARTER), Some(1440));
        assert_eq!(tuplet(7, 3, 2), None);
        assert_eq!(tuplet(7, 0, 2), None);
        assert_eq!(tuplet(i64::MAX, 3, 2), None);
        assert_eq!(tuplet(i64::MIN, -1, 1), None);
    }
}
