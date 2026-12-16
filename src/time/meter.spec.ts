import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import {
  barAt,
  barStart,
  barTicks,
  checkMeter,
  COMMON_TIME,
  constantMeter,
  isMeter,
  meterAt,
  meterMap,
  pulse,
  sameMeter,
  type Meter,
  type MeterMap,
} from './meter'
import { scaleTempo, secondsAt, tempoAt, type TempoMap } from './tempo'
import { EIGHTH, PPQ, QUARTER, SIXTEENTH, WHOLE } from './ticks'

const meter = (num: number, den: number): Meter => ({ num, den })

const arbMeter = fc.record({
  num: fc.integer({ min: 1, max: 64 }),
  den: fc.constantFrom(1, 2, 4, 8, 16, 32),
})

/** Random changes: bar 0 first, then strictly ascending bars. */
const arbChanges = fc
  .tuple(arbMeter, fc.array(fc.tuple(fc.integer({ min: 1, max: 9 }), arbMeter), { maxLength: 8 }))
  .map(([first, rest]) => {
    let bar = 0
    return [{ bar: 0, meter: first }, ...rest.map(([gap, m]) => ({ bar: (bar += gap), meter: m }))]
  })

describe('meters', () => {
  it('bar lengths are whole ticks', () => {
    expect(barTicks(COMMON_TIME)).toBe(WHOLE)
    expect(barTicks(meter(3, 4))).toBe(3 * QUARTER)
    expect(barTicks(meter(6, 8))).toBe(6 * EIGHTH)
    expect(barTicks(meter(7, 16))).toBe(7 * SIXTEENTH)
    fc.assert(
      fc.property(arbMeter, (m) => {
        expect(Number.isInteger(barTicks(m))).toBe(true)
      }),
    )
  })

  it('refuses meters a song cannot carry', () => {
    for (const bad of [meter(0, 4), meter(65, 4), meter(4, 3), meter(4, 64), meter(2.5, 4)]) {
      expect(isMeter(bad)).toBe(false)
      expect(() => checkMeter(bad)).toThrow(RangeError)
      expect(() => barTicks(bad)).toThrow(RangeError)
    }
    expect(isMeter(meter(1, 1))).toBe(true)
  })

  it('compares meters by value', () => {
    expect(sameMeter(meter(6, 8), { num: 6, den: 8 })).toBe(true)
    expect(sameMeter(meter(6, 8), meter(3, 4))).toBe(false)
    expect(sameMeter(meter(6, 8), meter(6, 4))).toBe(false)
  })

  it('compound meters count dotted beats, simple ones count the denominator', () => {
    expect(pulse(meter(6, 8))).toEqual({ beats: 2, beat: 3 * EIGHTH })
    expect(pulse(meter(9, 8))).toEqual({ beats: 3, beat: 3 * EIGHTH })
    expect(pulse(meter(12, 8))).toEqual({ beats: 4, beat: 3 * EIGHTH })
    expect(pulse(meter(3, 8))).toEqual({ beats: 3, beat: EIGHTH })
    expect(pulse(meter(6, 4))).toEqual({ beats: 6, beat: QUARTER })
    expect(pulse(meter(7, 8))).toEqual({ beats: 7, beat: EIGHTH })
    fc.assert(
      fc.property(arbMeter, (m) => {
        const { beats, beat } = pulse(m)
        expect(beats * beat).toBe(barTicks(m))
      }),
    )
  })
})

describe('meter map', () => {
  const song: MeterMap = meterMap([
    { bar: 0, meter: COMMON_TIME },
    { bar: 2, meter: COMMON_TIME }, // same meter: merged away
    { bar: 4, meter: meter(6, 8) },
    { bar: 6, meter: meter(2, 4) },
  ])

  it('derives ticks from bars and merges equal neighbours', () => {
    expect(song).toEqual([
      { bar: 0, tick: 0, meter: COMMON_TIME },
      { bar: 4, tick: 4 * WHOLE, meter: meter(6, 8) },
      { bar: 6, tick: 4 * WHOLE + 2 * 3 * QUARTER, meter: meter(2, 4) },
    ])
  })

  it('finds bar starts and meters', () => {
    expect(barStart(song, 0)).toBe(0)
    expect(barStart(song, 3)).toBe(3 * WHOLE)
    expect(barStart(song, 5)).toBe(4 * WHOLE + 3 * QUARTER)
    expect(barStart(song, 8)).toBe(4 * WHOLE + 6 * QUARTER + 4 * QUARTER)
    expect(meterAt(song, 3)).toEqual(COMMON_TIME)
    expect(meterAt(song, 4)).toEqual(meter(6, 8))
    expect(meterAt(song, 100)).toEqual(meter(2, 4))
  })

  it('places a tick in its bar and felt beat', () => {
    expect(barAt(song, 0)).toEqual({
      bar: 0,
      start: 0,
      meter: COMMON_TIME,
      offset: 0,
      beat: 0,
      beatOffset: 0,
    })
    // 6/8: two dotted beats; an eighth past the second beat.
    const at = barStart(song, 5) + 3 * EIGHTH + EIGHTH
    expect(barAt(song, at)).toMatchObject({
      bar: 5,
      offset: 4 * EIGHTH,
      beat: 1,
      beatOffset: EIGHTH,
    })
    // Swing makes fractional ticks.
    expect(barAt(song, PPQ / 3)).toMatchObject({ bar: 0, beat: 0, beatOffset: PPQ / 3 })
  })

  it('barAt inverts barStart on any map', () => {
    fc.assert(
      fc.property(arbChanges, fc.integer({ min: 0, max: 80 }), (changes, bar) => {
        const map = meterMap(changes)
        const start = barStart(map, bar)
        const length = barTicks(meterAt(map, bar))
        expect(barStart(map, bar + 1) - start).toBe(length)
        expect(barAt(map, start)).toMatchObject({ bar, start, offset: 0, beat: 0 })
        expect(barAt(map, start + length - 1)).toMatchObject({ bar, start })
      }),
    )
  })

  it('a constant map is one point', () => {
    expect(constantMeter(meter(3, 4))).toEqual([{ bar: 0, tick: 0, meter: meter(3, 4) }])
    expect(barStart(constantMeter(meter(3, 4)), 10)).toBe(30 * QUARTER)
  })

  it('refuses a broken map or position', () => {
    expect(() => meterMap([])).toThrow(RangeError)
    expect(() => meterMap([{ bar: 1, meter: COMMON_TIME }])).toThrow(RangeError)
    expect(() =>
      meterMap([
        { bar: 0, meter: COMMON_TIME },
        { bar: 0, meter: meter(3, 4) },
      ]),
    ).toThrow(RangeError)
    expect(() => meterMap([{ bar: 0.5, meter: COMMON_TIME }])).toThrow(RangeError)
    expect(() => meterMap([{ bar: 0, meter: meter(4, 5) }])).toThrow(RangeError)
    expect(() => barStart(song, -1)).toThrow(RangeError)
    expect(() => barStart(song, 1.5)).toThrow(RangeError)
    expect(() => meterAt(song, -1)).toThrow(RangeError)
    expect(() => barAt(song, -1)).toThrow(RangeError)
    expect(() => barAt(song, Number.POSITIVE_INFINITY)).toThrow(RangeError)
    expect(() => barAt(song, Number.NaN)).toThrow(RangeError)
  })
})

describe('tempo additions', () => {
  const map: TempoMap = [
    { tick: 0, bpm: 92 },
    { tick: 2 * WHOLE, bpm: 104 },
  ]

  it('tempoAt reads the tempo in effect', () => {
    expect(tempoAt(map, 0)).toBe(92)
    expect(tempoAt(map, 2 * WHOLE - 1)).toBe(92)
    expect(tempoAt(map, 2 * WHOLE)).toBe(104)
    expect(tempoAt(map, 1e9)).toBe(104)
    expect(() => tempoAt(map, -1)).toThrow(RangeError)
    expect(() => tempoAt(map, Number.NaN)).toThrow(RangeError)
  })

  it('scaleTempo stretches time by the inverse factor', () => {
    const half = scaleTempo(map, 0.5)
    expect(half).toEqual([
      { tick: 0, bpm: 46 },
      { tick: 2 * WHOLE, bpm: 52 },
    ])
    fc.assert(
      fc.property(
        fc.integer({ min: 0, max: 10 * WHOLE }),
        fc.integer({ min: 25, max: 150 }),
        (tick, percent) => {
          const scaled = scaleTempo(map, percent / 100)
          expect(secondsAt(scaled, tick)).toBeCloseTo((secondsAt(map, tick) * 100) / percent, 9)
        },
      ),
    )
    expect(() => scaleTempo(map, 0)).toThrow(RangeError)
    expect(() => scaleTempo(map, Number.POSITIVE_INFINITY)).toThrow(RangeError)
  })
})
