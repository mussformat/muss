import type { Ticks } from './ticks'
import { WHOLE } from './ticks'

/**
 * Meters and the meter map. Points are keyed by BAR and ticks are derived
 * from them: a change of meter in the middle of a bar cannot be written, so ticks and bar lengths never
 * disagree. Songs build the map from their performed bars; drills and the chord page need one point.
 */
export interface Meter {
  readonly num: number
  readonly den: number
}

export const COMMON_TIME: Meter = { num: 4, den: 4 }

const DENOMINATORS: ReadonlySet<number> = new Set([1, 2, 4, 8, 16, 32])

/** A meter a song may carry: `num` ≥ 1 (≤ 64), `den` a power of two up to 32. */
export function isMeter(m: Meter): boolean {
  return Number.isInteger(m.num) && m.num >= 1 && m.num <= 64 && DENOMINATORS.has(m.den)
}

export function checkMeter(m: Meter): void {
  if (!isMeter(m)) throw new RangeError(`Meter ${m.num}/${m.den}`)
}

export function sameMeter(a: Meter, b: Meter): boolean {
  return a.num === b.num && a.den === b.den
}

/** Ticks in one bar: `num · WHOLE / den` (whole for every allowed meter: WHOLE = 3840 = 2⁸·15). */
export function barTicks(m: Meter): Ticks {
  checkMeter(m)
  return (m.num * WHOLE) / m.den
}

export interface Pulse {
  /** Felt beats in a bar. */
  readonly beats: number
  /** Ticks in one felt beat. */
  readonly beat: Ticks
}

/**
 * The felt beat — what a count-in, a metronome and «beat 2» count. Compound meters (6/8, 9/8, 12/8,
 * 6/16…) count dotted beats; the rest count the denominator.
 */
export function pulse(m: Meter): Pulse {
  checkMeter(m)
  const unit = WHOLE / m.den
  return m.den >= 8 && m.num > 3 && m.num % 3 === 0
    ? { beats: m.num / 3, beat: 3 * unit }
    : { beats: m.num, beat: unit }
}

export interface MeterPoint {
  /** 0-based index of the bar where this meter starts. */
  readonly bar: number
  /** Derived: the tick that bar starts at. */
  readonly tick: Ticks
  readonly meter: Meter
}

/** Points by bar: the first at bar 0, bars strictly ascending, neighbours differ. */
export type MeterMap = readonly MeterPoint[]

export interface MeterChange {
  readonly bar: number
  readonly meter: Meter
}

/** A map from changes (first at bar 0, bars ascending); a change to the same meter is merged away. */
export function meterMap(changes: readonly MeterChange[]): MeterMap {
  const out: MeterPoint[] = []
  for (const change of changes) {
    const last = out.at(-1)
    if (!Number.isInteger(change.bar)) throw new RangeError(`Bar ${change.bar}`)
    checkMeter(change.meter)
    if (!last) {
      if (change.bar !== 0) throw new RangeError('A meter map starts at bar 0')
      out.push({ bar: 0, tick: 0, meter: change.meter })
      continue
    }
    if (change.bar <= last.bar) throw new RangeError('Meter map bars must ascend')
    if (sameMeter(change.meter, last.meter)) continue
    const tick = last.tick + (change.bar - last.bar) * barTicks(last.meter)
    out.push({ bar: change.bar, tick, meter: change.meter })
  }
  if (out.length === 0) throw new RangeError('A meter map needs a point')
  return out
}

/** The map of one meter for the whole piece. */
export function constantMeter(m: Meter): MeterMap {
  return meterMap([{ bar: 0, meter: m }])
}

/** The last point whose `key` is ≤ `value` (the map is sorted by both keys). */
function pointAt(map: MeterMap, key: 'bar' | 'tick', value: number): MeterPoint {
  let lo = 0
  let hi = map.length - 1
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1
    if (map[mid]![key] <= value) lo = mid
    else hi = mid - 1
  }
  return map[lo]!
}

/** The meter of bar `bar`. */
export function meterAt(map: MeterMap, bar: number): Meter {
  if (!Number.isInteger(bar) || bar < 0) throw new RangeError(`Bar ${bar}`)
  return pointAt(map, 'bar', bar).meter
}

/** The tick bar `bar` starts at. */
export function barStart(map: MeterMap, bar: number): Ticks {
  if (!Number.isInteger(bar) || bar < 0) throw new RangeError(`Bar ${bar}`)
  const point = pointAt(map, 'bar', bar)
  return point.tick + (bar - point.bar) * barTicks(point.meter)
}

export interface BarPosition {
  readonly bar: number
  /** The tick the bar starts at. */
  readonly start: Ticks
  readonly meter: Meter
  /** Ticks from the bar start. */
  readonly offset: number
  /** 0-based felt beat (by `pulse`) and the ticks into it. */
  readonly beat: number
  readonly beatOffset: number
}

/** Where `tick` falls: bar, felt beat, offsets. Fractional ticks are allowed (swing). */
export function barAt(map: MeterMap, tick: number): BarPosition {
  if (!(tick >= 0) || !Number.isFinite(tick)) throw new RangeError(`Tick ${tick}`)
  const point = pointAt(map, 'tick', tick)
  const length = barTicks(point.meter)
  const n = Math.floor((tick - point.tick) / length)
  const start = point.tick + n * length
  const offset = tick - start
  const { beat } = pulse(point.meter)
  const index = Math.floor(offset / beat)
  return {
    bar: point.bar + n,
    start,
    meter: point.meter,
    offset,
    beat: index,
    beatOffset: offset - index * beat,
  }
}
