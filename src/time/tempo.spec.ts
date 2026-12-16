import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { checkTempoMap, secondsAt, swingTick, tempoMap, ticksAt, type TempoMap } from './tempo'
import { EIGHTH, PPQ, QUARTER, WHOLE } from './ticks'

describe('tempo map', () => {
  it('one tempo: a quarter at 120 bpm is half a second, a bar at 80 is three', () => {
    expect(secondsAt(tempoMap(120), QUARTER)).toBe(0.5)
    expect(secondsAt(tempoMap(80), WHOLE)).toBe(3)
    expect(secondsAt(tempoMap(80), 0)).toBe(0)
  })

  it('a change of tempo: time adds up piece by piece', () => {
    const map: TempoMap = [
      { tick: 0, bpm: 60 },
      { tick: WHOLE, bpm: 120 },
    ]
    expect(secondsAt(map, WHOLE)).toBe(4)
    expect(secondsAt(map, WHOLE + QUARTER)).toBe(4.5)
  })

  it('ticksAt inverts secondsAt', () => {
    const map: TempoMap = [
      { tick: 0, bpm: 90 },
      { tick: 2 * PPQ, bpm: 150 },
      { tick: 7 * PPQ, bpm: 45 },
    ]
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 20 * PPQ }), (tick) => {
        expect(ticksAt(map, secondsAt(map, tick))).toBeCloseTo(tick, 6)
      }),
    )
  })

  it('refuses a broken map', () => {
    expect(() => tempoMap(0)).toThrow(RangeError)
    expect(() => checkTempoMap([])).toThrow(RangeError)
    expect(() => checkTempoMap([{ tick: 10, bpm: 60 }])).toThrow(RangeError)
    expect(() =>
      checkTempoMap([
        { tick: 0, bpm: 60 },
        { tick: 0, bpm: 90 },
      ]),
    ).toThrow(RangeError)
    expect(() => checkTempoMap([{ tick: 0, bpm: Infinity }])).toThrow(RangeError)
  })
})

describe('swing', () => {
  const triplet = { unit: EIGHTH, ratio: 2 / 3 }

  it('straight swing changes nothing; triplet swing moves the off-beat to 2/3', () => {
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 8 * PPQ }), (tick) => {
        expect(swingTick(tick, { unit: EIGHTH, ratio: 0.5 })).toBeCloseTo(tick, 9)
      }),
    )
    expect(swingTick(EIGHTH, triplet)).toBeCloseTo((2 / 3) * QUARTER, 9)
    expect(swingTick(QUARTER, triplet)).toBe(QUARTER)
    expect(secondsAt(tempoMap(60), EIGHTH, triplet)).toBeCloseTo(2 / 3, 9)
  })

  it('beats stay on the grid and order is kept', () => {
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 8 * PPQ }), (tick) => {
        expect(swingTick(tick + 1, triplet)).toBeGreaterThan(swingTick(tick, triplet))
      }),
    )
    expect(() => swingTick(0, { unit: EIGHTH, ratio: 1 })).toThrow(RangeError)
  })
})
