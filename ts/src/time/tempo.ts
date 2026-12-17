import type { Ticks } from './ticks'
import { PPQ } from './ticks'

/**
 * Ticks → seconds through a tempo map. The written time stays in
 * ticks; seconds are a performance step. Swing is a parameter of this step: the record stays straight.
 */
export interface TempoPoint {
  readonly tick: Ticks
  /** Quarter notes per minute. */
  readonly bpm: number
}

/** Piecewise-constant tempo: the first point at tick 0, ticks strictly ascending, bpm > 0. */
export type TempoMap = readonly TempoPoint[]

export interface Swing {
  /** The swung unit (`EIGHTH`): pairs of units form one beat. */
  readonly unit: Ticks
  /** Share of the pair the first unit takes: `0.5` — straight, `2/3` — triplet swing. */
  readonly ratio: number
}

/** A map of one tempo. */
export function tempoMap(bpm: number): TempoMap {
  const map: TempoMap = [{ tick: 0, bpm }]
  checkTempoMap(map)
  return map
}

export function checkTempoMap(map: TempoMap): void {
  if (map.length === 0 || map[0]!.tick !== 0) {
    throw new RangeError('A tempo map starts at tick 0')
  }
  map.forEach((point, index) => {
    if (!(point.bpm > 0) || !Number.isFinite(point.bpm)) {
      throw new RangeError(`Tempo ${point.bpm} at tick ${point.tick}`)
    }
    if (index > 0 && point.tick <= map[index - 1]!.tick) {
      throw new RangeError('Tempo map ticks must ascend')
    }
  })
}

/** Seconds from tick 0 to `tick` (fractional ticks allowed — swing produces them). */
export function secondsAt(map: TempoMap, tick: number, swing?: Swing): number {
  checkTempoMap(map)
  const t = swing ? swingTick(tick, swing) : tick
  let seconds = 0
  for (let i = 0; i < map.length; i++) {
    const point = map[i]!
    if (t <= point.tick) break
    const end = map[i + 1]?.tick ?? Infinity
    seconds += ((Math.min(t, end) - point.tick) / PPQ) * (60 / point.bpm)
  }
  return seconds
}

/** The inverse of `secondsAt` without swing: which tick sounds at `seconds` (highlighting). */
export function ticksAt(map: TempoMap, seconds: number): number {
  checkTempoMap(map)
  let left = seconds
  for (let i = 0; i < map.length; i++) {
    const point = map[i]!
    const next = map[i + 1]
    const perTick = 60 / point.bpm / PPQ
    if (!next || left < (next.tick - point.tick) * perTick) return point.tick + left / perTick
    left -= (next.tick - point.tick) * perTick
  }
  return 0 // unreachable: the last point is open-ended
}

/** Swing moves the second unit of each pair later; the pair boundaries stay. */
export function swingTick(tick: number, { unit, ratio }: Swing): number {
  if (!(unit > 0) || !(ratio > 0 && ratio < 1))
    throw new RangeError('Swing unit > 0, 0 < ratio < 1')
  const pair = 2 * unit
  const base = Math.floor(tick / pair) * pair
  const p = tick - base
  return base + (p < unit ? p * 2 * ratio : pair * ratio + (p - unit) * 2 * (1 - ratio))
}

/** The tempo in effect at `tick` (quarter notes per minute). */
export function tempoAt(map: TempoMap, tick: number): number {
  checkTempoMap(map)
  if (!(tick >= 0) || !Number.isFinite(tick)) throw new RangeError(`Tick ${tick}`)
  let bpm = map[0]!.bpm
  for (const point of map) {
    if (point.tick > tick) break
    bpm = point.bpm
  }
  return bpm
}

/** Practice speed: every tempo of the map times `factor` (0.5 — half speed). */
export function scaleTempo(map: TempoMap, factor: number): TempoMap {
  if (!(factor > 0) || !Number.isFinite(factor)) throw new RangeError(`Speed ${factor}`)
  const scaled = map.map((point) => ({ tick: point.tick, bpm: point.bpm * factor }))
  checkTempoMap(scaled)
  return scaled
}
