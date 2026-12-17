//! Durations a song may write: note values 1…64, up to two dots, tuplets 3, 5, 6, 7, 9 — only those
//! that are whole ticks at PPQ 960. The model keeps ticks; the text spells each tick value one
//! canonical way (`:8/6` and `:8/3` are the same 320 ticks and print `:8/3`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::time::ticks::{Ticks, WHOLE};

/// The note values.
pub const NOTE_VALUES: [u32; 7] = [1, 2, 4, 8, 16, 32, 64];

/// Tuplets: `n` notes in the time of `m`, as `(n, m)`.
pub const TUPLETS: [(u32, u32); 5] = [(3, 2), (5, 4), (6, 4), (7, 4), (9, 8)];

/// The `m` of tuplet `n` (`n` notes in the time of `m`), if `n` is a tuplet.
pub fn tuplet_time(n: u32) -> Option<u32> {
    TUPLETS.iter().find(|(k, _)| *k == n).map(|(_, m)| *m)
}

/// A spelling of a duration: `:8.` is `{ value: 8, dots: 1 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DurationSpelling {
    /// The note value, 1…64.
    pub value: u32,
    /// 0, 1 or 2.
    pub dots: u32,
    /// The tuplet `n`, if any.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tuplet: Option<u32>,
}

/// Ticks of a spelling, or `None` when they are not whole (or the tuplet is unknown, or the value
/// or the dots are not of the format).
pub fn spelling_ticks(s: DurationSpelling) -> Option<Ticks> {
    if s.value == 0 {
        return None;
    }
    // WHOLE / value · (dots) · (m / n), as one fraction.
    let (mut num, mut den): (i128, i128) = (i128::from(WHOLE), i128::from(s.value));
    match s.dots {
        0 => {}
        1 => {
            num *= 3;
            den *= 2;
        }
        2 => {
            num *= 7;
            den *= 4;
        }
        // The reference leaves more dots unread: the plain value.
        _ => {}
    }
    if let Some(n) = s.tuplet {
        let m = tuplet_time(n)?;
        num *= i128::from(m);
        den *= i128::from(n);
    }
    if num % den != 0 {
        return None;
    }
    Ticks::try_from(num / den).ok()
}

/// The canonical spellings: tuplets none, 3, 5, 6, 7, 9; within each dots 0, 1, 2; within each the
/// values ascending — the first spelling of a tick value is its spelling.
fn spellings() -> Vec<(Ticks, DurationSpelling)> {
    let mut out: Vec<(Ticks, DurationSpelling)> = Vec::new();
    for tuplet in [None, Some(3), Some(5), Some(6), Some(7), Some(9)] {
        for dots in 0..3 {
            for value in NOTE_VALUES {
                let s = DurationSpelling {
                    value,
                    dots,
                    tuplet,
                };
                if let Some(t) = spelling_ticks(s) {
                    if !out.iter().any(|(x, _)| *x == t) {
                        out.push((t, s));
                    }
                }
            }
        }
    }
    out
}

/// Every tick value a beat may last, ascending.
pub fn allowed_durations() -> Vec<Ticks> {
    let mut out: Vec<Ticks> = spellings().into_iter().map(|(t, _)| t).collect();
    out.sort_unstable();
    out
}

/// The canonical spelling of `ticks`, if it has one.
pub fn duration_spelling(ticks: Ticks) -> Option<DurationSpelling> {
    spellings()
        .into_iter()
        .find(|(t, _)| *t == ticks)
        .map(|(_, s)| s)
}

/// `:8`, `:4.`, `:8/3`; `None` for a value that has no spelling (outside the model's invariants).
pub fn print_duration(ticks: Ticks) -> Option<String> {
    let s = duration_spelling(ticks)?;
    let dots = ".".repeat(s.dots as usize);
    Some(match s.tuplet {
        Some(n) => format!(":{}{dots}/{n}", s.value),
        None => format!(":{}{dots}", s.value),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_every_allowed_tick_value_one_canonical_way() {
        let all = allowed_durations();
        assert!(!all.is_empty());
        for t in all {
            let s = duration_spelling(t).unwrap();
            assert_eq!(spelling_ticks(s), Some(t));
            let text = print_duration(t).unwrap();
            assert!(text.starts_with(':'));
        }
        assert_eq!(print_duration(320).as_deref(), Some(":8/3"));
        assert_eq!(print_duration(1440).as_deref(), Some(":4."));
        assert_eq!(print_duration(192).as_deref(), Some(":16/5"));
        assert_eq!(print_duration(840).as_deref(), Some(":8.."));
    }

    #[test]
    fn refuses_values_that_are_not_whole_ticks_and_unknown_tuplets() {
        let s = |value, dots, tuplet| DurationSpelling {
            value,
            dots,
            tuplet,
        };
        assert_eq!(spelling_ticks(s(16, 0, Some(7))), None);
        assert_eq!(spelling_ticks(s(8, 0, Some(4))), None);
        assert_eq!(duration_spelling(100), None);
        assert_eq!(print_duration(100), None);
    }
}
