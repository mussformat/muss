import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { intervalArb } from '../theory/arbitraries.spec-helpers'
import type { Chord } from '../theory/chord'
import { transposeChord } from '../theory/chord'
import type { Interval } from '../theory/interval'
import { interval, transposePitch } from '../theory/interval'
import type { Pitch } from '../theory/pitch'
import { EIGHTH, HALF, PPQ, QUARTER, tuplet, WHOLE, dotted } from '../time/ticks'
import type { Music } from './music'
import { duration, mapMusic, mark, note, par, repeat, rest, seq, transpose } from './music'
import { perform } from './perform'

const C4: Pitch = { step: 'C', alter: 0, octave: 4 }
const E4: Pitch = { step: 'E', alter: 0, octave: 4 }
const G4: Pitch = { step: 'G', alter: 0, octave: 4 }
const transposePitchValue = (value: Pitch, iv: Interval): Pitch => transposePitch(value, iv)

describe('ticks', () => {
  it('PPQ 960: triplets and quintuplets are whole numbers', () => {
    expect(PPQ).toBe(960)
    expect(tuplet(EIGHTH, 3, 2)).toBe(320)
    expect(tuplet(QUARTER, 5, 4)).toBe(768)
    expect(tuplet(WHOLE, 6, 4)).toBe(2560)
    expect(dotted(QUARTER)).toBe(1440)
    expect(() => tuplet(7, 3, 2)).toThrow(RangeError)
  })
})

describe('constructors', () => {
  it('reject bad durations and counts', () => {
    expect(() => note(-1, C4)).toThrow(RangeError)
    expect(() => rest(1.5)).toThrow(RangeError)
    expect(() => repeat(-1, rest(QUARTER))).toThrow(RangeError)
  })
})

describe('perform', () => {
  it('a C major arpeggio and chord: ticks, durations, stable ids', () => {
    const music = seq(
      note(QUARTER, C4),
      note(QUARTER, E4),
      note(QUARTER, G4),
      par(note(HALF, C4), note(HALF, E4)),
    )
    const { events } = perform(music)
    expect(events.map((e) => [e.id, e.tick, e.dur])).toEqual([
      ['0', 0, 960],
      ['1', 960, 960],
      ['2', 1920, 960],
      ['3.0', 2880, 1920],
      ['3.1', 2880, 1920],
    ])
  })

  it('at the same tick, events keep tree order: voice 2 before voice 10', () => {
    const voices = Array.from({ length: 12 }, () => note(QUARTER, C4))
    expect(perform(par(...voices)).events.map((e) => e.id)).toEqual(
      voices.map((_, index) => String(index)),
    )
  })

  it('repeat is a node, unrolled on performance with distinct ids', () => {
    const { events } = perform(repeat(2, seq(note(QUARTER, C4), rest(QUARTER))))
    expect(events.map((e) => [e.id, e.tick])).toEqual([
      ['*0.0', 0],
      ['*1.0', 1920],
    ])
  })

  it('marks give sections, transposition applies to the content', () => {
    const verse = mark('verse', seq(note(QUARTER, C4), note(QUARTER, E4)))
    const music = seq(verse, mark('chorus', transpose(interval('2M'), note(HALF, C4))))
    const { events, sections } = perform(music, { transpose: transposePitchValue })
    expect(sections).toEqual([
      { sectionId: 'verse', start: 0, end: 1920 },
      { sectionId: 'chorus', start: 1920, end: 3840 },
    ])
    expect(events.at(-1)?.value).toEqual({ step: 'D', alter: 0, octave: 4 })
  })

  it('nested sections at the same tick: the outer one comes first', () => {
    const { sections } = perform(mark('song', mark('verse', note(QUARTER, C4))))
    expect(sections.map((s) => s.sectionId)).toEqual(['song', 'verse'])
  })

  it('a transpose node without a transposer is an error, not a silent no-op', () => {
    expect(() => perform(transpose(interval('2M'), note(QUARTER, C4)))).toThrow('transpose')
  })

  it('works for chords too: Music<Chord> is a progression', () => {
    const am: Chord = { root: { step: 'A', alter: 0 }, type: 'm' }
    const progression = transpose(interval('2m'), seq(note(WHOLE, am)))
    const { events } = perform(progression, { transpose: transposeChord })
    expect(events[0]?.value).toEqual({ root: { step: 'B', alter: -1 }, type: 'm' })
  })
})

/** Random trees of `Music<Pitch>` for the laws. */
const durArb = fc.constantFrom(0, EIGHTH, QUARTER, HALF, tuplet(EIGHTH, 3, 2))
const pitchArb = fc.constantFrom(C4, E4, G4, { step: 'F', alter: 1, octave: 3 } as Pitch)
const { music: musicArb } = fc.letrec<{ music: Music<Pitch> }>((tie) => ({
  music: fc.oneof(
    { depthSize: 'small', withCrossShrink: true },
    fc.record({ dur: durArb, value: pitchArb }).map(({ dur, value }) => note(dur, value)),
    durArb.map((dur) => rest<Pitch>(dur)),
    fc.array(tie('music'), { maxLength: 3 }).map((parts) => seq(...parts)),
    fc.array(tie('music'), { maxLength: 3 }).map((parts) => par(...parts)),
    fc
      .tuple(fc.integer({ min: 0, max: 3 }), tie('music'))
      .map(([times, body]) => repeat(times, body)),
    fc.tuple(fc.constantFrom('a', 'b'), tie('music')).map(([id, body]) => mark(id, body)),
  ),
}))

describe('laws (fast-check)', () => {
  it('duration(seq) = Σ, duration(par) = max', () => {
    fc.assert(
      fc.property(fc.array(musicArb, { maxLength: 4 }), (parts) => {
        expect(duration(seq(...parts))).toBe(parts.reduce((sum, m) => sum + duration(m), 0))
        expect(duration(par(...parts))).toBe(
          parts.reduce((max, m) => Math.max(max, duration(m)), 0),
        )
      }),
    )
  })

  it('every event ends within the duration of the whole', () => {
    fc.assert(
      fc.property(musicArb, (music) => {
        const total = duration(music)
        for (const event of perform(music).events)
          expect(event.tick + event.dur).toBeLessThanOrEqual(total)
      }),
    )
  })

  it('repeat n = seq of n copies (same ticks and values)', () => {
    fc.assert(
      fc.property(musicArb, fc.integer({ min: 0, max: 4 }), (body, n) => {
        const strip = (m: Music<Pitch>) => perform(m).events.map((e) => [e.tick, e.dur, e.value])
        expect(strip(repeat(n, body))).toEqual(strip(seq(...Array.from({ length: n }, () => body))))
      }),
    )
  })

  it('perform ∘ transpose = transpose ∘ perform', () => {
    fc.assert(
      fc.property(musicArb, intervalArb, (music, iv) => {
        const left = perform(transpose(iv, music), { transpose: transposePitchValue }).events
        const right = perform(music).events.map((e) => ({
          ...e,
          value: transposePitch(e.value, iv),
        }))
        expect(left).toEqual(right)
      }),
    )
  })

  it('perform ∘ map = map ∘ perform', () => {
    const f = (p: Pitch) => p.octave
    fc.assert(
      fc.property(musicArb, (music) => {
        expect(perform(mapMusic(music, f)).events).toEqual(
          perform(music).events.map((e) => ({ ...e, value: f(e.value) })),
        )
      }),
    )
  })
})
