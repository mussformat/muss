import type { Ticks } from '../time/ticks'
import { WHOLE } from '../time/ticks'

/**
 * Durations a song may write: note values 1…64, up to two dots, tuplets 3, 5, 6, 7, 9 —
 * only those that are whole ticks at PPQ 960. The model keeps ticks; the text spells each tick value
 * one canonical way (`:8/6` and `:8/3` are the same 320 ticks and print `:8/3`).
 */
export const NOTE_VALUES: readonly number[] = [1, 2, 4, 8, 16, 32, 64]

/** Tuplets: `n` notes in the time of `m`. */
export const TUPLETS: Readonly<Record<number, number>> = { 3: 2, 5: 4, 6: 4, 7: 4, 9: 8 }

export interface DurationSpelling {
  readonly value: number
  readonly dots: number
  readonly tuplet?: number
}

/** Ticks of a spelling, or `undefined` when they are not whole (or the tuplet is unknown). */
export function spellingTicks(s: DurationSpelling): Ticks | undefined {
  let t = WHOLE / s.value
  if (s.dots === 1) t = (t * 3) / 2
  else if (s.dots === 2) t = (t * 7) / 4
  if (s.tuplet !== undefined) {
    const m = TUPLETS[s.tuplet]
    if (m === undefined) return undefined
    t = (t * m) / s.tuplet
  }
  return Number.isInteger(t) ? t : undefined
}

/** The canonical spelling of every allowed tick value: plain, dotted, double dotted, then tuplets. */
const SPELLING: ReadonlyMap<Ticks, DurationSpelling> = buildSpelling()

function buildSpelling(): Map<Ticks, DurationSpelling> {
  const out = new Map<Ticks, DurationSpelling>()
  for (const tuplet of [undefined, 3, 5, 6, 7, 9])
    for (const dots of [0, 1, 2])
      for (const value of NOTE_VALUES) {
        const s: DurationSpelling = tuplet === undefined ? { value, dots } : { value, dots, tuplet }
        const t = spellingTicks(s)
        if (t !== undefined && !out.has(t)) out.set(t, s)
      }
  return out
}

/** Every tick value a beat may last, ascending. */
export const ALLOWED_DURATIONS: readonly Ticks[] = [...SPELLING.keys()].sort((a, b) => a - b)

export function durationSpelling(ticks: Ticks): DurationSpelling | undefined {
  return SPELLING.get(ticks)
}

/** `:8`, `:4.`, `:8/3`. Throws on a value that has no spelling (an invariant of the model). */
export function printDuration(ticks: Ticks): string {
  const s = SPELLING.get(ticks)
  if (!s) throw new RangeError(`No spelling for ${ticks} ticks`)
  return `:${s.value}${'.'.repeat(s.dots)}${s.tuplet === undefined ? '' : `/${s.tuplet}`}`
}
