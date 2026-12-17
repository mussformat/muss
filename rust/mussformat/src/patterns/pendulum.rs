//! The strumming hand as a pendulum: it swings down and up on a steady unit whether it hits the
//! strings or not. Down strokes land on even multiples of the unit, up strokes on odd ones. The unit
//! is derived from the pattern, never written.

use crate::fretted::stroke::Direction;
use crate::js;
use crate::time::ticks::{EIGHTH, QUARTER, SIXTEENTH, Ticks};

/// Units tried in order: the eighth first (how the hand is held in ordinary strumming), the quarter
/// last.
pub const PENDULUM_UNITS: [Ticks; 4] = [EIGHTH, SIXTEENTH, SIXTEENTH / 2, QUARTER];

/// A stroke of the hand in a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HandStroke {
    /// Tick from the start of the bar.
    pub tick: Ticks,
    /// A direction the pattern wrote (`D U d u`); `None` for a muted hit that follows the hand.
    pub dir: Option<Direction>,
}

/// The first unit on whose multiples every hand stroke lies with downs on even and ups on odd ones;
/// `None` when no unit fits (`DDUUDDUU`).
pub fn pendulum_unit(strokes: &[HandStroke]) -> Option<Ticks> {
    PENDULUM_UNITS.into_iter().find(|&unit| {
        strokes.iter().all(|s| {
            if s.tick % unit != 0 {
                return false;
            }
            match s.dir {
                None => true,
                Some(dir) => (s.tick / unit) % 2 == if dir == Direction::Down { 0 } else { 1 },
            }
        })
    })
}

/// The first unit on whose multiples every stroke lies, directions aside: the grid of a bar without
/// a pendulum.
pub fn aligned_unit(ticks: &[Ticks]) -> Option<Ticks> {
    PENDULUM_UNITS
        .into_iter()
        .find(|&unit| ticks.iter().all(|t| t % unit == 0))
}

/// Where the hand goes at `tick` on a pendulum of `unit` (a unit of 0 gives `Up`, as NaN does in the
/// reference).
pub fn hand_direction(tick: Ticks, unit: Ticks) -> Direction {
    match js::floor_div(tick, unit) {
        Some(q) if q % 2 == 0 => Direction::Down,
        _ => Direction::Up,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_directions() {
        let down = |tick| HandStroke {
            tick,
            dir: Some(Direction::Down),
        };
        let up = |tick| HandStroke {
            tick,
            dir: Some(Direction::Up),
        };
        assert_eq!(pendulum_unit(&[down(0), up(480)]), Some(EIGHTH));
        assert_eq!(pendulum_unit(&[down(0), up(240)]), Some(SIXTEENTH));
        assert_eq!(pendulum_unit(&[down(0), up(960)]), Some(QUARTER));
        assert_eq!(pendulum_unit(&[down(0), down(480)]), Some(SIXTEENTH));
        assert_eq!(pendulum_unit(&[down(0), up(-480)]), None);
        assert_eq!(pendulum_unit(&[]), Some(EIGHTH));
        assert_eq!(aligned_unit(&[0, 120]), Some(120));
        assert_eq!(aligned_unit(&[0, 7]), None);
        assert_eq!(hand_direction(480, 480), Direction::Up);
        assert_eq!(hand_direction(959, 480), Direction::Up);
        assert_eq!(hand_direction(-1, 480), Direction::Up);
        assert_eq!(hand_direction(-960, 480), Direction::Down);
        assert_eq!(hand_direction(0, 0), Direction::Up);
        assert_eq!(hand_direction(480, -480), Direction::Up);
    }
}
