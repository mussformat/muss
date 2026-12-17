import { describe, expect, it } from 'vitest'

import { concat, empty, slice } from './algebra'
import { originOf, spanOfOrigin } from './origin'
import { sample } from './samples.spec-helpers'
import type { Span } from './span'
import { songTimeline } from './timeline'
import type { SongDoc, SongRef } from './types'

const SUN: SongRef = { song: 'house-of-the-rising-sun', rev: '0123456789abcdef' }
const KING: SongRef = { song: 'in-the-hall-of-the-mountain-king', rev: 'fedcba' }
const sun = sample('house-of-the-rising-sun')
const king = sample('in-the-hall-of-the-mountain-king')
const source = (r: SongRef) => (r.song === SUN.song ? sun : r.song === KING.song ? king : undefined)

const verse2ToEnd: Span = { from: { at: 2, bar: 0, pass: 1 }, to: { at: 5, bar: 0, pass: 1 } }

describe('origin', () => {
  it('"Verse 2 → the end" of Rising Sun: every played bar leads back to the same bar of the song', () => {
    const part = slice(sun, verse2ToEnd, SUN)
    expect(part.form).toEqual(['verse', 'verse-2', 'outro'])
    const t = songTimeline(sun)
    const pt = songTimeline(part)
    const first = t.sections[2]!.first
    expect(pt.bars).toHaveLength(t.bars.length - first)
    pt.bars.forEach((b, i) => {
      const s = t.bars[first + i]!
      const entry = t.sections[s.form]!
      expect(originOf(part, b.start, source, pt)).toEqual({
        ...SUN,
        section: entry.sectionId,
        occurrence: entry.occurrence,
        at: entry.form,
        bar: s.bar,
        pass: s.pass,
      })
    })
    expect(spanOfOrigin(part, source)).toEqual([{ ref: SUN, span: verse2ToEnd }])
  })

  it('the cursor of a piece leads to the bar of the song; a joint of two songs to both', () => {
    const verse = slice(
      sun,
      { from: { at: 1, bar: 2, pass: 2 }, to: { at: 2, bar: 0, pass: 1 } },
      SUN,
    )
    const riff = slice(
      king,
      { from: { at: 1, bar: 3, pass: 1 }, to: { at: 2, bar: 0, pass: 1 } },
      KING,
    )
    const both = concat(verse, riff)
    if (!both.ok) throw new Error(both.code)
    const t = songTimeline(both.value)
    expect(originOf(both.value, 0, source, t)).toEqual({
      ...SUN,
      section: 'verse',
      occurrence: 1,
      at: 1,
      bar: 2,
      pass: 2,
    })
    expect(originOf(both.value, t.bars[6]!.start, source)).toEqual({
      ...KING,
      section: 'theme',
      occurrence: 1,
      at: 1,
      bar: 3,
      pass: 1,
    })
    expect(spanOfOrigin(both.value, source)).toEqual([
      { ref: SUN, span: { from: { at: 1, bar: 2, pass: 2 }, to: { at: 2, bar: 0, pass: 1 } } },
      { ref: KING, span: { from: { at: 1, bar: 3, pass: 1 }, to: { at: 2, bar: 0, pass: 1 } } },
    ])
    // Two pieces that meet in the song are one span of it.
    const next = slice(sun, verse2ToEnd, SUN)
    const glued = concat(verse, next)
    expect(glued.ok && spanOfOrigin(glued.value, source)).toEqual([
      { ref: SUN, span: { from: { at: 1, bar: 2, pass: 2 }, to: verse2ToEnd.to } },
    ])
  })

  it('a source that reads the song anew on every call gives the same spans', () => {
    let calls = 0
    const fresh = (r: SongRef) => {
      calls++
      const doc = source(r)
      return doc && (JSON.parse(JSON.stringify(doc)) as SongDoc)
    }
    const part = slice(sun, verse2ToEnd, SUN)
    expect(spanOfOrigin(part, fresh)).toEqual([{ ref: SUN, span: verse2ToEnd }])
    expect(calls).toBe(1)
  })

  it('no origin, no source, or a source that changed: undefined', () => {
    const part = slice(sun, verse2ToEnd, SUN)
    const withOrigin = (o: object): SongDoc => ({
      ...part,
      sections: part.sections.map((s, i) =>
        i === 0 ? { ...s, origin: { ...s.origin!, ...o } } : s,
      ),
    })
    expect(originOf(sun, 0, source)).toBeUndefined()
    expect(originOf(empty(part), 0, source)).toBeUndefined()
    expect(originOf(part, 0, () => undefined)).toBeUndefined()
    expect(originOf(withOrigin({ occurrence: 9 }), 0, source)).toBeUndefined()
    expect(originOf(withOrigin({ bar: 99 }), 0, source)).toBeUndefined()
    // Starts at the last bar of the occurrence: the rest of the piece is not in the song.
    const late = withOrigin({ bar: 11, pass: 2 })
    expect(originOf(late, 0, source)).toMatchObject({ bar: 11, pass: 2 })
    expect(originOf(late, songTimeline(late).bars[1]!.start, source)).toBeUndefined()
    expect(spanOfOrigin(late, source)).toBeUndefined()
    expect(spanOfOrigin(empty(part), source)).toEqual([])
  })

  it('two arrangements of one song are two sources: the arrangement is part of the ref', () => {
    const tab: SongRef = { ...SUN, arrangement: 'tab' }
    const chords: SongRef = { ...SUN, arrangement: 'chords' }
    const both = concat(slice(sun, verse2ToEnd, tab), slice(sun, verse2ToEnd, chords))
    if (!both.ok) throw new Error(both.code)
    expect(both.value.sections[0]!.origin).toMatchObject({ arrangement: 'tab' })
    const either = (r: SongRef) => (r.song === SUN.song ? sun : undefined)
    expect(spanOfOrigin(both.value, either)).toEqual([
      { ref: tab, span: verse2ToEnd },
      { ref: chords, span: verse2ToEnd },
    ])
  })
})
