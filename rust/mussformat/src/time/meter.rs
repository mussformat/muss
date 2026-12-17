//! Meters and the meter map.
//!
//! Points are keyed by BAR and ticks are derived from them: a change of meter in the middle of a bar
//! cannot be written, so ticks and bar lengths never disagree. Songs build the map from their
//! performed bars; drills and the chord page need one point.

use alloc::vec::Vec;
use core::fmt;

use super::ticks::{Ticks, WHOLE};
use crate::js;

/// A time signature: `num` beats of `1/den` notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Meter {
    /// Beats in a bar.
    pub num: u32,
    /// The note value of a beat.
    pub den: u32,
}

impl Meter {
    /// A meter of `num`/`den`.
    pub const fn new(num: u32, den: u32) -> Meter {
        Meter { num, den }
    }
}

impl fmt::Display for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

/// 4/4.
pub const COMMON_TIME: Meter = Meter { num: 4, den: 4 };

/// A broken meter, meter map or position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeterError {
    /// A meter a song cannot carry.
    BadMeter(Meter),
    /// A map without points.
    Empty,
    /// The first change is not at bar 0.
    NoStart,
    /// The bars of the changes do not strictly ascend.
    NotAscending,
    /// A tick that is negative or not finite.
    BadTick(f64),
    /// A position past the range of bar numbers.
    OutOfRange,
}

impl fmt::Display for MeterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeterError::BadMeter(m) => write!(f, "meter {m}"),
            MeterError::Empty => f.write_str("a meter map needs a point"),
            MeterError::NoStart => f.write_str("a meter map starts at bar 0"),
            MeterError::NotAscending => f.write_str("meter map bars must ascend"),
            MeterError::BadTick(tick) => write!(f, "tick {tick}"),
            MeterError::OutOfRange => f.write_str("position out of range"),
        }
    }
}

/// A meter a song may carry: `num` ≥ 1 (≤ 64), `den` a power of two up to 32.
pub const fn is_meter(m: Meter) -> bool {
    m.num >= 1 && m.num <= 64 && matches!(m.den, 1 | 2 | 4 | 8 | 16 | 32)
}

/// [`is_meter`] as a result.
pub const fn check_meter(m: Meter) -> Result<(), MeterError> {
    if is_meter(m) {
        Ok(())
    } else {
        Err(MeterError::BadMeter(m))
    }
}

/// Equality of meters by value.
pub fn same_meter(a: Meter, b: Meter) -> bool {
    a == b
}

/// Ticks in one bar: `num · WHOLE / den` (whole for every allowed meter: WHOLE = 3840 = 2⁸·15).
pub const fn bar_ticks(m: Meter) -> Result<Ticks, MeterError> {
    match check_meter(m) {
        Ok(()) => Ok(m.num as Ticks * WHOLE / m.den as Ticks),
        Err(e) => Err(e),
    }
}

/// The felt beat of a meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pulse {
    /// Felt beats in a bar.
    pub beats: u32,
    /// Ticks in one felt beat.
    pub beat: Ticks,
}

/// The felt beat — what a count-in, a metronome and «beat 2» count. Compound meters (6/8, 9/8,
/// 12/8, 6/16…) count dotted beats; the rest count the denominator.
pub const fn pulse(m: Meter) -> Result<Pulse, MeterError> {
    if let Err(e) = check_meter(m) {
        return Err(e);
    }
    let unit = WHOLE / m.den as Ticks;
    Ok(if m.den >= 8 && m.num > 3 && m.num % 3 == 0 {
        Pulse {
            beats: m.num / 3,
            beat: 3 * unit,
        }
    } else {
        Pulse {
            beats: m.num,
            beat: unit,
        }
    })
}

/// A point of a meter map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MeterPoint {
    /// 0-based index of the bar where this meter starts.
    pub bar: u32,
    /// Derived: the tick that bar starts at.
    pub tick: Ticks,
    /// The meter from that bar on.
    pub meter: Meter,
}

/// Points by bar: the first at bar 0, bars strictly ascending, neighbours differ.
pub type MeterMap = Vec<MeterPoint>;

/// A change of meter at a bar: the input of [`meter_map`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MeterChange {
    /// 0-based bar.
    pub bar: u32,
    /// The meter from that bar on.
    pub meter: Meter,
}

/// A map from changes (first at bar 0, bars ascending); a change to the same meter is merged away.
pub fn meter_map(changes: &[MeterChange]) -> Result<MeterMap, MeterError> {
    let mut out: MeterMap = Vec::new();
    for change in changes {
        check_meter(change.meter)?;
        let Some(&last) = out.last() else {
            if change.bar != 0 {
                return Err(MeterError::NoStart);
            }
            out.push(MeterPoint {
                bar: 0,
                tick: 0,
                meter: change.meter,
            });
            continue;
        };
        if change.bar <= last.bar {
            return Err(MeterError::NotAscending);
        }
        if change.meter == last.meter {
            continue;
        }
        let tick = last.tick + Ticks::from(change.bar - last.bar) * bar_ticks(last.meter)?;
        out.push(MeterPoint {
            bar: change.bar,
            tick,
            meter: change.meter,
        });
    }
    if out.is_empty() {
        return Err(MeterError::Empty);
    }
    Ok(out)
}

/// The map of one meter for the whole piece.
pub fn constant_meter(m: Meter) -> Result<MeterMap, MeterError> {
    meter_map(&[MeterChange { bar: 0, meter: m }])
}

/// The last point whose key is ≤ `value` (the map is sorted by both keys); the first point when
/// none is.
fn point_at(
    map: &[MeterPoint],
    value: f64,
    key: fn(&MeterPoint) -> f64,
) -> Result<MeterPoint, MeterError> {
    if map.is_empty() {
        return Err(MeterError::Empty);
    }
    let (mut lo, mut hi) = (0, map.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if key(&map[mid]) <= value {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Ok(map[lo])
}

fn by_bar(point: &MeterPoint) -> f64 {
    f64::from(point.bar)
}

fn by_tick(point: &MeterPoint) -> f64 {
    point.tick as f64
}

/// The meter of bar `bar`.
pub fn meter_at(map: &[MeterPoint], bar: u32) -> Result<Meter, MeterError> {
    Ok(point_at(map, f64::from(bar), by_bar)?.meter)
}

/// The tick bar `bar` starts at.
pub fn bar_start(map: &[MeterPoint], bar: u32) -> Result<Ticks, MeterError> {
    let point = point_at(map, f64::from(bar), by_bar)?;
    let bars = Ticks::from(bar) - Ticks::from(point.bar);
    bars.checked_mul(bar_ticks(point.meter)?)
        .and_then(|t| t.checked_add(point.tick))
        .ok_or(MeterError::OutOfRange)
}

/// Where a tick falls: bar, felt beat, offsets.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BarPosition {
    /// 0-based bar.
    pub bar: u32,
    /// The tick the bar starts at.
    pub start: Ticks,
    /// The meter of the bar.
    pub meter: Meter,
    /// Ticks from the bar start.
    pub offset: f64,
    /// 0-based felt beat (by [`pulse`]).
    pub beat: u32,
    /// The ticks into the felt beat.
    #[cfg_attr(feature = "serde", serde(rename = "beatOffset"))]
    pub beat_offset: f64,
}

/// Where `tick` falls: bar, felt beat, offsets. Fractional ticks are allowed (swing).
pub fn bar_at(map: &[MeterPoint], tick: f64) -> Result<BarPosition, MeterError> {
    if !(tick >= 0.0 && tick.is_finite()) {
        return Err(MeterError::BadTick(tick));
    }
    let point = point_at(map, tick, by_tick)?;
    let length = bar_ticks(point.meter)? as f64;
    let n = js::floor((tick - point.tick as f64) / length);
    let start = point.tick as f64 + n * length;
    let offset = tick - start;
    let beat = pulse(point.meter)?.beat as f64;
    let index = js::floor(offset / beat);
    let bar = f64::from(point.bar) + n;
    if !(0.0..=f64::from(u32::MAX)).contains(&bar) || !(0.0..=f64::from(u32::MAX)).contains(&index)
    {
        return Err(MeterError::OutOfRange);
    }
    Ok(BarPosition {
        bar: bar as u32,
        start: start as Ticks,
        meter: point.meter,
        offset,
        beat: index as u32,
        beat_offset: offset - index * beat,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tempo::{TempoPoint, scale_tempo, seconds_at, tempo_at};
    use super::super::ticks::{EIGHTH, PPQ, QUARTER, SIXTEENTH};
    use super::*;
    use alloc::vec;
    use proptest::prelude::*;

    fn meter(num: u32, den: u32) -> Meter {
        Meter::new(num, den)
    }

    fn meter_arb() -> impl Strategy<Value = Meter> {
        (
            1u32..=64,
            proptest::sample::select(vec![1u32, 2, 4, 8, 16, 32]),
        )
            .prop_map(|(num, den)| meter(num, den))
    }

    /// Random changes: bar 0 first, then strictly ascending bars.
    fn changes_arb() -> impl Strategy<Value = Vec<MeterChange>> {
        (
            meter_arb(),
            proptest::collection::vec((1u32..=9, meter_arb()), 0..=8),
        )
            .prop_map(|(first, rest)| {
                let mut bar = 0;
                let mut out = vec![MeterChange {
                    bar: 0,
                    meter: first,
                }];
                for (gap, m) in rest {
                    bar += gap;
                    out.push(MeterChange { bar, meter: m });
                }
                out
            })
    }

    #[test]
    fn bar_lengths_are_whole_ticks() {
        assert_eq!(bar_ticks(COMMON_TIME), Ok(WHOLE));
        assert_eq!(bar_ticks(meter(3, 4)), Ok(3 * QUARTER));
        assert_eq!(bar_ticks(meter(6, 8)), Ok(6 * EIGHTH));
        assert_eq!(bar_ticks(meter(7, 16)), Ok(7 * SIXTEENTH));
        assert_eq!(bar_ticks(meter(1, 32)), Ok(120));
    }

    #[test]
    fn refuses_meters_a_song_cannot_carry() {
        for bad in [
            meter(0, 4),
            meter(65, 4),
            meter(4, 3),
            meter(4, 64),
            meter(4, 0),
        ] {
            assert!(!is_meter(bad));
            assert_eq!(check_meter(bad), Err(MeterError::BadMeter(bad)));
            assert_eq!(bar_ticks(bad), Err(MeterError::BadMeter(bad)));
            assert!(pulse(bad).is_err());
        }
        assert!(is_meter(meter(1, 1)));
    }

    #[test]
    fn compares_meters_by_value() {
        assert!(same_meter(meter(6, 8), Meter { num: 6, den: 8 }));
        assert!(!same_meter(meter(6, 8), meter(3, 4)));
        assert!(!same_meter(meter(6, 8), meter(6, 4)));
    }

    #[test]
    fn compound_meters_count_dotted_beats() {
        let p = |beats, beat| Ok(Pulse { beats, beat });
        assert_eq!(pulse(meter(6, 8)), p(2, 3 * EIGHTH));
        assert_eq!(pulse(meter(9, 8)), p(3, 3 * EIGHTH));
        assert_eq!(pulse(meter(12, 8)), p(4, 3 * EIGHTH));
        assert_eq!(pulse(meter(3, 8)), p(3, EIGHTH));
        assert_eq!(pulse(meter(6, 4)), p(6, QUARTER));
        assert_eq!(pulse(meter(7, 8)), p(7, EIGHTH));
    }

    fn song() -> MeterMap {
        meter_map(&[
            MeterChange {
                bar: 0,
                meter: COMMON_TIME,
            },
            MeterChange {
                bar: 2,
                meter: COMMON_TIME,
            }, // same meter: merged away
            MeterChange {
                bar: 4,
                meter: meter(6, 8),
            },
            MeterChange {
                bar: 6,
                meter: meter(2, 4),
            },
        ])
        .unwrap()
    }

    #[test]
    fn derives_ticks_from_bars_and_merges_equal_neighbours() {
        assert_eq!(
            song(),
            vec![
                MeterPoint {
                    bar: 0,
                    tick: 0,
                    meter: COMMON_TIME
                },
                MeterPoint {
                    bar: 4,
                    tick: 4 * WHOLE,
                    meter: meter(6, 8)
                },
                MeterPoint {
                    bar: 6,
                    tick: 4 * WHOLE + 2 * 3 * QUARTER,
                    meter: meter(2, 4)
                },
            ]
        );
    }

    #[test]
    fn finds_bar_starts_and_meters() {
        let song = song();
        assert_eq!(bar_start(&song, 0), Ok(0));
        assert_eq!(bar_start(&song, 3), Ok(3 * WHOLE));
        assert_eq!(bar_start(&song, 5), Ok(4 * WHOLE + 3 * QUARTER));
        assert_eq!(
            bar_start(&song, 8),
            Ok(4 * WHOLE + 6 * QUARTER + 4 * QUARTER)
        );
        assert_eq!(meter_at(&song, 3), Ok(COMMON_TIME));
        assert_eq!(meter_at(&song, 4), Ok(meter(6, 8)));
        assert_eq!(meter_at(&song, 100), Ok(meter(2, 4)));
        assert_eq!(
            bar_start(&song, u32::MAX),
            Ok(4 * WHOLE + 6 * QUARTER + Ticks::from(u32::MAX - 6) * 2 * QUARTER)
        );
    }

    #[test]
    fn places_a_tick_in_its_bar_and_felt_beat() {
        let song = song();
        assert_eq!(
            bar_at(&song, 0.0),
            Ok(BarPosition {
                bar: 0,
                start: 0,
                meter: COMMON_TIME,
                offset: 0.0,
                beat: 0,
                beat_offset: 0.0,
            })
        );
        // 6/8: two dotted beats; an eighth past the second beat.
        let at = bar_start(&song, 5).unwrap() + 3 * EIGHTH + EIGHTH;
        let pos = bar_at(&song, at as f64).unwrap();
        assert_eq!(
            (pos.bar, pos.offset, pos.beat, pos.beat_offset),
            (5, (4 * EIGHTH) as f64, 1, EIGHTH as f64)
        );
        // Swing makes fractional ticks.
        let pos = bar_at(&song, PPQ as f64 / 3.0).unwrap();
        assert_eq!(
            (pos.bar, pos.beat, pos.beat_offset),
            (0, 0, PPQ as f64 / 3.0)
        );
    }

    #[test]
    fn a_constant_map_is_one_point() {
        assert_eq!(
            constant_meter(meter(3, 4)),
            Ok(vec![MeterPoint {
                bar: 0,
                tick: 0,
                meter: meter(3, 4)
            }])
        );
        assert_eq!(
            bar_start(&constant_meter(meter(3, 4)).unwrap(), 10),
            Ok(30 * QUARTER)
        );
    }

    #[test]
    fn refuses_a_broken_map_or_position() {
        let c = |bar, meter| MeterChange { bar, meter };
        assert_eq!(meter_map(&[]), Err(MeterError::Empty));
        assert_eq!(meter_map(&[c(1, COMMON_TIME)]), Err(MeterError::NoStart));
        assert_eq!(
            meter_map(&[c(0, COMMON_TIME), c(0, meter(3, 4))]),
            Err(MeterError::NotAscending)
        );
        assert_eq!(
            meter_map(&[c(0, meter(4, 5))]),
            Err(MeterError::BadMeter(meter(4, 5)))
        );
        let song = song();
        assert_eq!(bar_at(&song, -1.0), Err(MeterError::BadTick(-1.0)));
        assert!(bar_at(&song, f64::INFINITY).is_err());
        assert!(bar_at(&song, f64::NAN).is_err());
        assert_eq!(bar_at(&song, 1e300), Err(MeterError::OutOfRange));
        assert_eq!(meter_at(&[], 0), Err(MeterError::Empty));
        assert_eq!(bar_start(&[], 0), Err(MeterError::Empty));
        assert_eq!(bar_at(&[], 0.0), Err(MeterError::Empty));
    }

    #[test]
    fn tempo_additions() {
        let map = vec![
            TempoPoint { tick: 0, bpm: 92.0 },
            TempoPoint {
                tick: 2 * WHOLE,
                bpm: 104.0,
            },
        ];
        assert_eq!(tempo_at(&map, 0.0), Ok(92.0));
        let half = scale_tempo(&map, 0.5).unwrap();
        assert_eq!(
            seconds_at(&half, WHOLE as f64, None),
            Ok(2.0 * seconds_at(&map, WHOLE as f64, None).unwrap())
        );
    }

    proptest! {
        #[test]
        fn bar_ticks_are_whole_and_pulses_fill_bars(m in meter_arb()) {
            let total = bar_ticks(m).unwrap();
            prop_assert_eq!(total * Ticks::from(m.den), Ticks::from(m.num) * WHOLE);
            let Pulse { beats, beat } = pulse(m).unwrap();
            prop_assert_eq!(Ticks::from(beats) * beat, total);
        }

        #[test]
        fn bar_at_inverts_bar_start(changes in changes_arb(), bar in 0u32..=80) {
            let map = meter_map(&changes).unwrap();
            let start = bar_start(&map, bar).unwrap();
            let length = bar_ticks(meter_at(&map, bar).unwrap()).unwrap();
            prop_assert_eq!(bar_start(&map, bar + 1).unwrap() - start, length);
            let at = bar_at(&map, start as f64).unwrap();
            prop_assert_eq!((at.bar, at.start, at.offset, at.beat), (bar, start, 0.0, 0));
            let end = bar_at(&map, (start + length - 1) as f64).unwrap();
            prop_assert_eq!((end.bar, end.start), (bar, start));
        }
    }
}
