import { describe, expect, it } from 'vitest'

import { ALLOWED_DURATIONS, durationSpelling, printDuration, spellingTicks } from './durations'

describe('song durations', () => {
  it('spells every allowed tick value one canonical way', () => {
    for (const t of ALLOWED_DURATIONS) {
      const text = printDuration(t)
      const m = /^:(\d+)(\.*)(?:\/(\d))?$/.exec(text)!
      const s = {
        value: Number(m[1]),
        dots: m[2]!.length,
        ...(m[3] ? { tuplet: Number(m[3]) } : {}),
      }
      expect(spellingTicks(s)).toBe(t)
      expect(durationSpelling(t)).toEqual(s)
    }
    expect(printDuration(320)).toBe(':8/3')
    expect(printDuration(1440)).toBe(':4.')
    expect(printDuration(192)).toBe(':16/5')
  })

  it('refuses values that are not whole ticks and unknown tuplets', () => {
    expect(spellingTicks({ value: 16, dots: 0, tuplet: 7 })).toBeUndefined()
    expect(spellingTicks({ value: 8, dots: 0, tuplet: 4 })).toBeUndefined()
    expect(durationSpelling(100)).toBeUndefined()
    expect(() => printDuration(100)).toThrow(RangeError)
  })
})
