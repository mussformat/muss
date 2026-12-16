import { describe, expect, it } from 'vitest'

import { songText } from './fixtures.spec-helpers'
import { docOf, sample } from './samples.spec-helpers'
import { spanOfBars, spanOfEntries, spotIndex, whole } from './span'
import { songTimeline } from './timeline'

describe('spans from a selection', () => {
  const rising = songTimeline(sample('house-of-the-rising-sun'))

  it('form entries: from the start of the first to the end of the last', () => {
    const span = spanOfEntries(rising, 2, 4) // verse #2 … outro
    expect(span.from).toEqual({ at: 2, bar: 0, pass: 1 })
    expect(span.to).toEqual({ at: 5, bar: 0, pass: 1 })
    expect(spanOfEntries(rising, 0, 4)).toEqual(whole(sample('house-of-the-rising-sun')))
    expect(() => spanOfEntries(rising, 3, 2)).toThrow(RangeError)
    expect(() => spanOfEntries(rising, 0, 9)).toThrow(RangeError)
  })

  it('written bars: a repeat inside the selection plays as written', () => {
    const doc = docOf(songText({ body: 'section a\n|: :1 0.6\n| :1 1.6 :|\n| :1 2.6\n| :1 3.6' }))
    const t = songTimeline(doc)
    const span = spanOfBars(doc, t, 0, 0, 2) // bars 0 1 :| 2 → 0 1 0 1 2
    expect(spotIndex(t, span.to) - spotIndex(t, span.from)).toBe(5)
    expect(span.from).toEqual({ at: 0, bar: 0, pass: 1 })
    expect(span.to).toEqual({ at: 0, bar: 3, pass: 1 })
    const one = spanOfBars(doc, t, 0, 3, 3)
    expect(one).toEqual({ from: { at: 0, bar: 3, pass: 1 }, to: { at: 1, bar: 0, pass: 1 } })
  })

  it('written bars inside a repeat body, no repeat end among them: each bar once', () => {
    const doc = docOf(songText({ body: 'section a\n|: :1 0.6\n| :1 1.6\n| :1 2.6 :|\n| :1 3.6' }))
    const t = songTimeline(doc)
    const span = spanOfBars(doc, t, 0, 0, 1) // plays 0 1 2 0 1 2 3; the selection loops 0 1
    expect(span).toEqual({ from: { at: 0, bar: 0, pass: 1 }, to: { at: 0, bar: 2, pass: 1 } })
    expect(spotIndex(t, span.to) - spotIndex(t, span.from)).toBe(2)
  })

  it('refuses bars that do not play there; voltas alone are fine', () => {
    const doc = sample('house-of-the-rising-sun')
    expect(() => spanOfBars(doc, rising, 0, 5, 2)).toThrow(RangeError)
    expect(() => spanOfBars(doc, rising, 0, 0, 99)).toThrow(RangeError)
    expect(() => spanOfBars(doc, rising, 0, 99, 99)).toThrow(RangeError)
    expect(() => spanOfBars(doc, rising, 9, 0, 0)).toThrow(RangeError)
    // Volta 1 and volta 2 without the repeat end between them never play in a row.
    const v = docOf(
      songText({
        body: 'section a\n|: :1 0.6\n| ending=1 :1 1.6\n| ending=1 :1 2.6 :|\n| ending=2 :1 3.6',
      }),
    )
    expect(() => spanOfBars(v, songTimeline(v), 0, 1, 1)).not.toThrow()
    expect(() => spanOfBars(v, songTimeline(v), 0, 3, 3)).not.toThrow()
  })
})
