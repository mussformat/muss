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

/// Where a length starts, for [`spell_ticks`]: `at` ticks after a grid line (a bar line), and the
/// grid's period `unit` in ticks (a beat, a bar; `0`: no grid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SpellGrid {
    /// Ticks from the bar line (or any grid line) to the start of the length, `≥ 0`.
    pub at: Ticks,
    /// The period of the grid, `≥ 0`; `0` — no grid.
    pub unit: Ticks,
}

/// The longest stretch [`spell_ticks`] cuts into pieces (64 whole notes): a longer one between two
/// grid lines is not spelled.
pub const SPELL_LIMIT: Ticks = 64 * WHOLE;

/// The plain lattice: every plain duration (no tuplet) is a multiple of a sixty-fourth.
const PLAIN_UNIT: Ticks = WHOLE / 64;

/// Every allowed duration, ascending, and whether its canonical spelling is a tuplet.
fn allowed_table() -> Vec<(Ticks, bool)> {
    let mut out: Vec<(Ticks, bool)> = spellings()
        .into_iter()
        .map(|(t, s)| (t, s.tuplet.is_some()))
        .collect();
    out.sort_unstable();
    out
}

fn gcd(a: Ticks, b: Ticks) -> Ticks {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The fewest pieces of `table` that add up to `len`; among those the fewest tuplet pieces; among
/// those the greatest sequence, longest first. `None` when no pieces add up to `len`.
fn fewest(len: Ticks, table: &[(Ticks, bool)]) -> Option<Vec<Ticks>> {
    let g = table.iter().fold(0, |g, (t, _)| gcd(*t, g));
    if g == 0 || len % g != 0 || len > SPELL_LIMIT {
        return None;
    }
    let n = usize::try_from(len / g).ok()?;
    let units: Vec<(usize, bool)> = table
        .iter()
        .filter_map(|(t, q)| Some((usize::try_from(t / g).ok()?, *q)))
        .collect();
    // (pieces, tuplet pieces) of the best cut of every length up to `n` units.
    let mut best: Vec<Option<(u32, u32)>> = alloc::vec![None; n + 1];
    best[0] = Some((0, 0));
    for x in 1..=n {
        for &(u, q) in &units {
            if u > x {
                break;
            }
            if let Some((p, k)) = best[x - u] {
                let cand = (p + 1, k + u32::from(q));
                if best[x].is_none_or(|b| cand < b) {
                    best[x] = Some(cand);
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut x = n;
    while x > 0 {
        let want = best[x]?;
        let &(u, _) = units.iter().rev().find(|&&(u, q)| {
            u <= x && best[x - u].is_some_and(|(p, k)| (p + 1, k + u32::from(q)) == want)
        })?;
        out.push(Ticks::try_from(u).ok()? * g);
        x -= u;
    }
    Some(out)
}

/// The tied durations that spell `length` ticks starting at `grid.at` (ticks from a bar line), in
/// time order: every piece is an allowed duration (§5.6, [`allowed_durations`]) and they add up to
/// `length`. `None` when there is none, when an argument is negative, or when a stretch between two
/// grid lines that needs cutting is longer than [`SPELL_LIMIT`].
///
/// The rule, exactly:
///
/// 1. `length` 0 is no pieces; an allowed `length` is one piece, wherever it starts.
/// 2. Otherwise the length is cut at the grid lines it crosses — the multiples of `grid.unit` after
///    `grid.at` and before `grid.at + length` (none when `unit` is 0) — and every stretch is spelled
///    on its own, in time order: an allowed stretch is one piece; any other is cut into the fewest
///    pieces, then the fewest tuplet pieces, then the greatest sequence (longest first). A stretch
///    that starts and ends on the plain lattice (multiples of 60 ticks, a sixty-fourth) is cut into
///    plain durations only, so no tuplet appears where none was.
///
/// The pieces of one stretch are longest first. Tuplet pieces are not checked against each other or
/// their neighbours: [`check_tuplet_runs`] does that for a whole voice.
pub fn spell_ticks(length: Ticks, grid: SpellGrid) -> Option<Vec<Ticks>> {
    if length < 0 || grid.at < 0 || grid.unit < 0 {
        return None;
    }
    if length == 0 {
        return Some(Vec::new());
    }
    let table = allowed_table();
    if table.iter().any(|(t, _)| *t == length) {
        return Some(alloc::vec![length]);
    }
    let end = grid.at.checked_add(length)?;
    let mut out = Vec::new();
    let mut at = grid.at;
    while at < end {
        let next = if grid.unit > 0 {
            (at / grid.unit + 1).saturating_mul(grid.unit).min(end)
        } else {
            end
        };
        let len = next - at;
        if table.iter().any(|(t, _)| *t == len) {
            out.push(len);
        } else if at % PLAIN_UNIT == 0 && len % PLAIN_UNIT == 0 {
            let plain: Vec<(Ticks, bool)> = table.iter().copied().filter(|(_, q)| !q).collect();
            out.extend(fewest(len, &plain)?);
        } else {
            out.extend(fewest(len, &table)?);
        }
        at = next;
    }
    Some(out)
}

/// The first run of tuplets that is not whole, for [`check_tuplet_runs`]: the index of its first
/// beat and its tuplet `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IncompleteTuplet {
    /// The index of the run's first beat.
    pub beat: usize,
    /// The tuplet `n` of the run.
    pub tuplet: u32,
}

/// The rule "tuplets in whole groups" (§5.6) over the durations of one voice, in order: a maximal
/// run of beats whose canonical spellings have the same tuplet `n` (`n` in the time of `m`) must
/// last a whole multiple of `m` times the shortest plain value of the run (a spelling without its
/// tuplet). The first run that does not — what the reader reports as `incomplete-tuplet` — or
/// `None`. A duration without a spelling counts as no tuplet.
pub fn check_tuplet_runs(durs: &[Ticks]) -> Option<IncompleteTuplet> {
    let mut k = 0;
    while k < durs.len() {
        let Some(tuplet) = duration_spelling(durs[k]).and_then(|s| s.tuplet) else {
            k += 1;
            continue;
        };
        let first = k;
        let mut total: Ticks = 0;
        let mut base: Option<Ticks> = None;
        while k < durs.len() {
            let Some(sk) = duration_spelling(durs[k]).filter(|s| s.tuplet == Some(tuplet)) else {
                break;
            };
            total += durs[k];
            let plain = spelling_ticks(DurationSpelling {
                value: sk.value,
                dots: sk.dots,
                tuplet: None,
            });
            base = match (base, plain) {
                (Some(b), Some(p)) => Some(b.min(p)),
                (b, p) => b.or(p),
            };
            k += 1;
        }
        let m = Ticks::from(tuplet_time(tuplet).unwrap_or(1));
        let group = m * base.unwrap_or(1);
        if group == 0 || total % group != 0 {
            return Some(IncompleteTuplet {
                beat: first,
                tuplet,
            });
        }
    }
    None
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
