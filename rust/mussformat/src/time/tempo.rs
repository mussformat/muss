//! Ticks → seconds through a tempo map. The written time stays in ticks; seconds are a performance
//! step. Swing is a parameter of this step: the record stays straight.
//!
//! Seconds and tempos are `f64` and computed in the same order of operations as the reference, so
//! the results are bit for bit those of JavaScript numbers.

use alloc::vec::Vec;
use core::fmt;

use super::ticks::{PPQ, Ticks};
use crate::js;

/// A tempo from a tick on.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TempoPoint {
    /// Where the tempo starts.
    pub tick: Ticks,
    /// Quarter notes per minute.
    pub bpm: f64,
}

/// Piecewise-constant tempo: the first point at tick 0, ticks strictly ascending, bpm > 0.
pub type TempoMap = Vec<TempoPoint>;

/// Swing: the second unit of each pair moved later.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Swing {
    /// The swung unit (`EIGHTH`): pairs of units form one beat.
    pub unit: Ticks,
    /// Share of the pair the first unit takes: `0.5` — straight, `2/3` — triplet swing.
    pub ratio: f64,
}

/// A broken tempo map or argument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoError {
    /// The map is empty or its first point is not at tick 0.
    NoStart,
    /// A tempo that is not a finite positive number.
    BadTempo {
        /// Where.
        tick: Ticks,
        /// The tempo.
        bpm: f64,
    },
    /// The ticks of the map do not strictly ascend.
    NotAscending,
    /// A tick that is negative or not finite.
    BadTick(f64),
    /// A swing whose unit is not positive or whose ratio is not strictly between 0 and 1.
    BadSwing,
    /// A speed factor that is not a finite positive number.
    BadSpeed(f64),
}

impl fmt::Display for TempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TempoError::NoStart => f.write_str("a tempo map starts at tick 0"),
            TempoError::BadTempo { tick, bpm } => write!(f, "tempo {bpm} at tick {tick}"),
            TempoError::NotAscending => f.write_str("tempo map ticks must ascend"),
            TempoError::BadTick(tick) => write!(f, "tick {tick}"),
            TempoError::BadSwing => f.write_str("swing unit > 0, 0 < ratio < 1"),
            TempoError::BadSpeed(factor) => write!(f, "speed {factor}"),
        }
    }
}

/// A map of one tempo.
pub fn tempo_map(bpm: f64) -> Result<TempoMap, TempoError> {
    let map = alloc::vec![TempoPoint { tick: 0, bpm }];
    check_tempo_map(&map)?;
    Ok(map)
}

/// Checks a map: the first point at tick 0, ticks strictly ascending, every tempo finite and > 0.
pub fn check_tempo_map(map: &[TempoPoint]) -> Result<(), TempoError> {
    if map.first().is_none_or(|p| p.tick != 0) {
        return Err(TempoError::NoStart);
    }
    for (index, point) in map.iter().enumerate() {
        if !(point.bpm > 0.0 && point.bpm.is_finite()) {
            return Err(TempoError::BadTempo {
                tick: point.tick,
                bpm: point.bpm,
            });
        }
        if index > 0 && point.tick <= map[index - 1].tick {
            return Err(TempoError::NotAscending);
        }
    }
    Ok(())
}

/// Seconds from tick 0 to `tick` (fractional ticks allowed — swing produces them).
pub fn seconds_at(map: &[TempoPoint], tick: f64, swing: Option<Swing>) -> Result<f64, TempoError> {
    check_tempo_map(map)?;
    let t = match swing {
        Some(swing) => swing_tick(tick, swing)?,
        None => tick,
    };
    let mut seconds = 0.0;
    for (i, point) in map.iter().enumerate() {
        let start = point.tick as f64;
        if t <= start {
            break;
        }
        let end = map
            .get(i + 1)
            .map_or(f64::INFINITY, |next| next.tick as f64);
        seconds += ((js::min(t, end) - start) / PPQ as f64) * (60.0 / point.bpm);
    }
    Ok(seconds)
}

/// The inverse of [`seconds_at`] without swing: which tick sounds at `seconds` (highlighting).
pub fn ticks_at(map: &[TempoPoint], seconds: f64) -> Result<f64, TempoError> {
    check_tempo_map(map)?;
    let mut left = seconds;
    for (i, point) in map.iter().enumerate() {
        let per_tick = 60.0 / point.bpm / PPQ as f64;
        let Some(next) = map.get(i + 1) else {
            return Ok(point.tick as f64 + left / per_tick);
        };
        let span = (next.tick - point.tick) as f64 * per_tick;
        if left < span {
            return Ok(point.tick as f64 + left / per_tick);
        }
        left -= span;
    }
    Ok(0.0) // unreachable: the last point is open-ended
}

/// Swing moves the second unit of each pair later; the pair boundaries stay.
pub fn swing_tick(tick: f64, swing: Swing) -> Result<f64, TempoError> {
    let Swing { unit, ratio } = swing;
    if !(unit > 0) || !(ratio > 0.0 && ratio < 1.0) {
        return Err(TempoError::BadSwing);
    }
    let unit = unit as f64;
    let pair = 2.0 * unit;
    let base = js::floor(tick / pair) * pair;
    let p = tick - base;
    Ok(base
        + if p < unit {
            p * 2.0 * ratio
        } else {
            pair * ratio + (p - unit) * 2.0 * (1.0 - ratio)
        })
}

/// The tempo in effect at `tick` (quarter notes per minute).
pub fn tempo_at(map: &[TempoPoint], tick: f64) -> Result<f64, TempoError> {
    check_tempo_map(map)?;
    if !(tick >= 0.0 && tick.is_finite()) {
        return Err(TempoError::BadTick(tick));
    }
    let mut bpm = map[0].bpm;
    for point in map {
        if point.tick as f64 > tick {
            break;
        }
        bpm = point.bpm;
    }
    Ok(bpm)
}

/// Practice speed: every tempo of the map times `factor` (0.5 — half speed).
pub fn scale_tempo(map: &[TempoPoint], factor: f64) -> Result<TempoMap, TempoError> {
    if !(factor > 0.0 && factor.is_finite()) {
        return Err(TempoError::BadSpeed(factor));
    }
    let scaled: TempoMap = map
        .iter()
        .map(|point| TempoPoint {
            tick: point.tick,
            bpm: point.bpm * factor,
        })
        .collect();
    check_tempo_map(&scaled)?;
    Ok(scaled)
}

#[cfg(test)]
mod tests {
    use super::super::ticks::{EIGHTH, QUARTER, WHOLE};
    use super::*;
    use alloc::vec;
    use proptest::prelude::*;

    fn close(a: f64, b: f64, digits: i32) -> bool {
        // vitest `toBeCloseTo(b, digits)`: |a − b| < 10^−digits / 2.
        (a - b).abs() < 10f64.powi(-digits) / 2.0
    }

    fn point(tick: Ticks, bpm: f64) -> TempoPoint {
        TempoPoint { tick, bpm }
    }

    #[test]
    fn one_tempo() {
        assert_eq!(
            seconds_at(&tempo_map(120.0).unwrap(), QUARTER as f64, None),
            Ok(0.5)
        );
        assert_eq!(
            seconds_at(&tempo_map(80.0).unwrap(), WHOLE as f64, None),
            Ok(3.0)
        );
        assert_eq!(seconds_at(&tempo_map(80.0).unwrap(), 0.0, None), Ok(0.0));
    }

    #[test]
    fn a_change_of_tempo_adds_up() {
        let map = vec![point(0, 60.0), point(WHOLE, 120.0)];
        assert_eq!(seconds_at(&map, WHOLE as f64, None), Ok(4.0));
        assert_eq!(seconds_at(&map, (WHOLE + QUARTER) as f64, None), Ok(4.5));
    }

    #[test]
    fn nan_tick_gives_nan_seconds() {
        let map = tempo_map(60.0).unwrap();
        assert!(seconds_at(&map, f64::NAN, None).unwrap().is_nan());
    }

    #[test]
    fn refuses_a_broken_map() {
        assert_eq!(
            tempo_map(0.0),
            Err(TempoError::BadTempo { tick: 0, bpm: 0.0 })
        );
        assert!(tempo_map(f64::NAN).is_err());
        assert_eq!(check_tempo_map(&[]), Err(TempoError::NoStart));
        assert_eq!(
            check_tempo_map(&[point(10, 60.0)]),
            Err(TempoError::NoStart)
        );
        assert_eq!(
            check_tempo_map(&[point(0, 60.0), point(0, 90.0)]),
            Err(TempoError::NotAscending)
        );
        assert!(check_tempo_map(&[point(0, f64::INFINITY)]).is_err());
    }

    #[test]
    fn triplet_swing() {
        let triplet = Swing {
            unit: EIGHTH,
            ratio: 2.0 / 3.0,
        };
        assert!(close(
            swing_tick(EIGHTH as f64, triplet).unwrap(),
            (2.0 / 3.0) * QUARTER as f64,
            9
        ));
        assert_eq!(swing_tick(QUARTER as f64, triplet), Ok(QUARTER as f64));
        assert!(close(
            seconds_at(&tempo_map(60.0).unwrap(), EIGHTH as f64, Some(triplet)).unwrap(),
            2.0 / 3.0,
            9
        ));
        assert_eq!(
            swing_tick(
                0.0,
                Swing {
                    unit: EIGHTH,
                    ratio: 1.0
                }
            ),
            Err(TempoError::BadSwing)
        );
        assert_eq!(
            swing_tick(
                0.0,
                Swing {
                    unit: 0,
                    ratio: 0.5
                }
            ),
            Err(TempoError::BadSwing)
        );
    }

    #[test]
    fn tempo_at_reads_the_tempo_in_effect() {
        let map = vec![point(0, 92.0), point(2 * WHOLE, 104.0)];
        assert_eq!(tempo_at(&map, 0.0), Ok(92.0));
        assert_eq!(tempo_at(&map, (2 * WHOLE - 1) as f64), Ok(92.0));
        assert_eq!(tempo_at(&map, (2 * WHOLE) as f64), Ok(104.0));
        assert_eq!(tempo_at(&map, 1e9), Ok(104.0));
        assert_eq!(tempo_at(&map, -1.0), Err(TempoError::BadTick(-1.0)));
        assert!(tempo_at(&map, f64::NAN).is_err());
    }

    #[test]
    fn scale_tempo_stretches_time() {
        let map = vec![point(0, 92.0), point(2 * WHOLE, 104.0)];
        assert_eq!(
            scale_tempo(&map, 0.5),
            Ok(vec![point(0, 46.0), point(2 * WHOLE, 52.0)])
        );
        assert_eq!(scale_tempo(&map, 0.0), Err(TempoError::BadSpeed(0.0)));
        assert!(scale_tempo(&map, f64::INFINITY).is_err());
    }

    proptest! {
        #[test]
        fn ticks_at_inverts_seconds_at(tick in 0i64..=20 * PPQ) {
            let map = vec![point(0, 90.0), point(2 * PPQ, 150.0), point(7 * PPQ, 45.0)];
            let back = ticks_at(&map, seconds_at(&map, tick as f64, None).unwrap()).unwrap();
            prop_assert!(close(back, tick as f64, 6), "{} vs {}", back, tick);
        }

        #[test]
        fn straight_swing_changes_nothing(tick in 0i64..=8 * PPQ) {
            let straight = Swing { unit: EIGHTH, ratio: 0.5 };
            prop_assert!(close(swing_tick(tick as f64, straight).unwrap(), tick as f64, 9));
        }

        #[test]
        fn swing_keeps_order(tick in 0i64..=8 * PPQ) {
            let triplet = Swing { unit: EIGHTH, ratio: 2.0 / 3.0 };
            prop_assert!(
                swing_tick((tick + 1) as f64, triplet).unwrap() > swing_tick(tick as f64, triplet).unwrap()
            );
        }

        #[test]
        fn scaled_seconds(tick in 0i64..=10 * WHOLE, percent in 25i64..=150) {
            let map = vec![point(0, 92.0), point(2 * WHOLE, 104.0)];
            let scaled = scale_tempo(&map, percent as f64 / 100.0).unwrap();
            let expected = seconds_at(&map, tick as f64, None).unwrap() * 100.0 / percent as f64;
            prop_assert!(close(seconds_at(&scaled, tick as f64, None).unwrap(), expected, 9));
        }
    }
}
