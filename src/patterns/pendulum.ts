import type { Ticks } from '../time/ticks'
import { EIGHTH, QUARTER, SIXTEENTH } from '../time/ticks'

/**
 * The strumming hand as a pendulum: it swings down and up on
 * a steady unit whether it hits the strings or not. Down strokes land on even multiples of the unit,
 * up strokes on odd ones. The unit is derived from the pattern, never written.
 */

/** Units tried in order: the eighth first (how the hand is held in ordinary strumming), the quarter last. */
export const PENDULUM_UNITS: readonly Ticks[] = [EIGHTH, SIXTEENTH, SIXTEENTH / 2, QUARTER]

export interface HandStroke {
  /** Tick from the start of the bar. */
  readonly tick: Ticks
  /** A direction the pattern wrote (`D U d u`); undefined for a muted hit that follows the hand. */
  readonly dir?: 'down' | 'up'
}

/**
 * The first unit on whose multiples every hand stroke lies with downs on even and ups on odd ones;
 * undefined when no unit fits (`DDUUDDUU`).
 */
export function pendulumUnit(strokes: readonly HandStroke[]): Ticks | undefined {
  return PENDULUM_UNITS.find((unit) =>
    strokes.every((s) => {
      if (s.tick % unit !== 0) return false
      if (s.dir === undefined) return true
      return (s.tick / unit) % 2 === (s.dir === 'down' ? 0 : 1)
    }),
  )
}

/** The first unit on whose multiples every stroke lies, directions aside: the grid of a bar without a pendulum. */
export function alignedUnit(ticks: readonly Ticks[]): Ticks | undefined {
  return PENDULUM_UNITS.find((unit) => ticks.every((t) => t % unit === 0))
}

/** Where the hand goes at `tick` on a pendulum of `unit`. */
export function handDirection(tick: Ticks, unit: Ticks): 'down' | 'up' {
  return Math.floor(tick / unit) % 2 === 0 ? 'down' : 'up'
}
