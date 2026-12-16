import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import type { Stroke } from '../fretted/stroke'
import type { Music } from '../music/music'
import { duration } from '../music/music'
import type { MusicEvent } from '../music/perform'
import { perform } from '../music/perform'
import type { Meter } from '../time/meter'
import { EIGHTH, QUARTER, SIXTEENTH, WHOLE } from '../time/ticks'
import type { Pattern, PatternErrorCode } from './notation'
import { parsePattern, printPattern } from './notation'

/**
 * The notation as the format reads it: syntax, grid, pendulum, strokes as `Music`, errors and the
 * canonical print. How the strokes sound on an instrument is the player's business, not tested here.
 */

function parsed(text: string, meter?: Meter): Pattern {
  const result = parsePattern(text, meter)
  if (!result.ok) throw new Error(`${text}: ${result.error.code} @${result.error.offset}`)
  return result.value
}
const events = (music: Music<Stroke>) => perform(music).events as MusicEvent<Stroke>[]
const strokes = (text: string, meter?: Meter) =>
  events(parsed(text, meter).music).map((e) => [e.tick, e.value])

describe('the strum patterns as notation', () => {
  it('>D is one accented whole-bar downstroke', () => {
    expect(strokes('>D')).toEqual([[0, { kind: 'strum', dir: 'down', velocity: 1 }]])
  })

  it('>DDDD: an accented downstroke, then three on the quarters', () => {
    expect(strokes('>DDDD')).toEqual([
      [0, { kind: 'strum', dir: 'down', velocity: 1 }],
      [QUARTER, { kind: 'strum', dir: 'down', velocity: 0.8 }],
      [2 * QUARTER, { kind: 'strum', dir: 'down', velocity: 0.8 }],
      [3 * QUARTER, { kind: 'strum', dir: 'down', velocity: 0.8 }],
    ])
  })

  it('>D-D-D-D-: the same downstrokes, the hand missing the strings on the way up', () => {
    const s = strokes('>D-D-D-D-')
    expect(s.filter(([, v]) => (v as Stroke).kind === 'strum').map(([t]) => t)).toEqual([
      0,
      2 * EIGHTH,
      4 * EIGHTH,
      6 * EIGHTH,
    ])
    expect(s.filter(([, v]) => (v as Stroke).kind === 'miss')).toEqual(
      [1, 3, 5, 7].map((k) => [k * EIGHTH, { kind: 'miss', dir: 'up' }]),
    )
  })

  it('pimamima: eight picks, bass first', () => {
    const roles = strokes('pimamima').map(([t, s]) => {
      const target = (s as Extract<Stroke, { kind: 'pluck' }>).target
      return [t, target.role === 'treble' ? target.rank : target.role]
    })
    expect(roles).toEqual(['bass', 3, 2, 1, 2, 3, 2, 1].map((r, k) => [k * EIGHTH, r]))
  })
})

describe('steps divide the bar equally', () => {
  it('eight eighths, four quarters, sixteen sixteenths', () => {
    expect(parsed('D-DU-UDU').bars).toEqual([
      { start: 0, steps: 8, cell: EIGHTH, pendulum: EIGHTH },
    ])
    expect(parsed('>DDDD').bars[0]!.cell).toBe(QUARTER)
    expect(parsed('DUDUDUDUDUDUDUDU').bars[0]!.cell).toBe(SIXTEENTH)
  })

  it('a group divides its step; comma layers sound together', () => {
    expect(strokes('p[im]am').map(([t]) => t)).toEqual([
      0,
      QUARTER,
      QUARTER + EIGHTH,
      2 * QUARTER,
      3 * QUARTER,
    ])
    const chord = strokes('[p,a]mim')
    expect(chord.slice(0, 2).map(([t]) => t)).toEqual([0, 0])
  })

  it('bars follow each other; all have the same meter', () => {
    const two = parsed('D-DU-UDU|>DDDD')
    expect(two.bars.map((b) => b.start)).toEqual([0, WHOLE])
    expect(two.ticks).toBe(2 * WHOLE)
    expect(duration(two.music)).toBe(2 * WHOLE)
  })

  it('other meters: 6/8 and 3/4', () => {
    const six = parsed('D-DUDU', { num: 6, den: 8 })
    expect(six.bars[0]).toMatchObject({ cell: EIGHTH, pendulum: EIGHTH })
    expect(parsed('>DDD', { num: 3, den: 4 }).ticks).toBe(3 * QUARTER)
  })
})

describe('symbols become strokes', () => {
  it('velocities: strum 0.8, ghost 0.45, accent +0.2, mute 0.7, bass 0.9, treble 0.7', () => {
    const v = (text: string) =>
      strokes(text).map(([, s]) => (s as { velocity?: number }).velocity ?? null)
    expect(v('DU>Dd')).toEqual([0.8, 0.8, 1, 0.45])
    expect(v('x>xp>pa>a')).toEqual([0.7, 0.9, 0.9, 1, 0.7, 0.9])
  })

  it('`:n` strums the n thinnest strings', () => {
    expect(strokes('D:4U:3')).toEqual([
      [0, { kind: 'strum', dir: 'down', velocity: 0.8, strings: 4 }],
      [2 * QUARTER, { kind: 'strum', dir: 'up', velocity: 0.8, strings: 3 }],
    ])
  })

  it("picks: p, p', a m i and digits by rank from the top", () => {
    const targets = strokes("pp'ami4").map(
      ([, s]) => (s as Extract<Stroke, { kind: 'pluck' }>).target,
    )
    expect(targets).toEqual([
      { role: 'bass' },
      { role: 'alt-bass' },
      { role: 'treble', rank: 1 },
      { role: 'treble', rank: 2 },
      { role: 'treble', rank: 3 },
      { role: 'treble', rank: 4 },
    ])
  })

  it('`-` is a miss along the pendulum in a strummed bar, a rest in a picking bar', () => {
    expect(strokes('D-DU-UDU').filter(([, s]) => (s as Stroke).kind === 'miss')).toEqual([
      [EIGHTH, { kind: 'miss', dir: 'up' }],
      [4 * EIGHTH, { kind: 'miss', dir: 'down' }],
    ])
    expect(strokes('p-a-')).toHaveLength(2)
  })

  it('`x` follows the pendulum; `.` damps', () => {
    const muted = strokes('D-xUDUxU').filter(([, s]) => (s as Stroke).kind === 'mute')
    expect(muted.map(([t, s]) => [t, (s as { dir: string }).dir])).toEqual([
      [2 * EIGHTH, 'down'],
      [6 * EIGHTH, 'down'],
    ])
    expect(strokes('--D.--D.').filter(([, s]) => (s as Stroke).kind === 'damp')).toHaveLength(2)
  })

  it('whitespace is insignificant', () => {
    expect(printPattern(parsed(' D - D U  - U D U '))).toBe('D-DU-UDU')
  })
})

describe('the pendulum', () => {
  it.each([
    ['D-DU-UDU', EIGHTH],
    ['>DDDD', EIGHTH],
    ['>D-D-D-D-', EIGHTH],
    ['DDDDDDDD', SIXTEENTH],
    ['DUDU', QUARTER],
  ] as const)('%s swings on %i ticks', (text, unit) => {
    expect(parsed(text).bars[0]!.pendulum).toBe(unit)
    expect(parsed(text).issues).toEqual([])
  })

  it('a picking bar has no pendulum', () => {
    expect(parsed('pimamima').bars[0]!.pendulum).toBeUndefined()
  })

  it('against the pendulum: a warning at each wrong stroke, the pattern still reads', () => {
    const p = parsed('DDUUDDUU')
    expect(p.bars[0]!.pendulum).toBeUndefined()
    expect(p.issues.map((i) => [i.offset, i.expected])).toEqual([
      [1, 'up'],
      [2, 'down'],
      [5, 'up'],
      [6, 'down'],
    ])
  })
})

describe('errors: a code, the place, a hint', () => {
  it.each([
    ['', 'empty', 0, undefined],
    ['D-DV-UDU', 'unknown-symbol', 3, 'D'],
    ['x↑', 'unknown-symbol', 1, 'U'],
    ['D-[DU', 'unclosed-group', 2, undefined],
    ['D-DU]', 'stray-close', 4, undefined],
    ['D||U', 'empty-bar', 2, undefined],
    ['D-DU-UDU|', 'empty-bar', 9, undefined],
    ['D>', 'dangling-accent', 1, undefined],
    ['D:0', 'bad-count', 1, undefined],
    ['D:12U', 'bad-count', 1, undefined],
    ['DUDUDUD', 'uneven-bar', 0, undefined],
    ['[D,]U', 'empty-group', 0, undefined],
    ['D[DU|U]', 'bar-in-group', 4, undefined],
    ['D[DUDUDUD]DD', 'uneven-group', 1, undefined],
    ['D,U', 'unknown-symbol', 1, undefined],
    ['>>D', 'dangling-accent', 0, undefined],
    ['[D>]', 'dangling-accent', 2, undefined],
    ['D:', 'bad-count', 1, undefined],
    ['x:a', 'bad-count', 1, undefined],
    ['D[DU', 'unclosed-group', 1, undefined],
    ['Q', 'unknown-symbol', 0, undefined],
  ] as const)('%j → %s at %i', (text, code: PatternErrorCode, offset, hint) => {
    const result = parsePattern(text)
    expect(result.ok).toBe(false)
    if (result.ok) return
    expect(result.error).toMatchObject({ code, offset })
    expect(result.error.hint).toBe(hint)
  })

  it('triplets divide evenly: PPQ 960 has a factor of 3', () => {
    expect(parsed('D[DUD]DD').bars[0]!.steps).toBe(4)
  })

  it('a meter that does not divide into ticks', () => {
    expect(parsePattern('D', { num: 4, den: 0 })).toMatchObject({ error: { code: 'bad-meter' } })
    expect(parsePattern('D', { num: 1, den: 7 })).toMatchObject({ error: { code: 'bad-meter' } })
    expect(parsePattern('D', { num: 1.5, den: 4 })).toMatchObject({ error: { code: 'bad-meter' } })
    expect(parsePattern('D', { num: 0, den: 4 })).toMatchObject({ error: { code: 'bad-meter' } })
    expect(parsePattern('D', { num: 4, den: 4.5 })).toMatchObject({ error: { code: 'bad-meter' } })
  })
})

describe('print and parse', () => {
  it('the canonical text', () => {
    expect(printPattern(parsed('p 1 2 3 [ p , a ] > x : 4'))).toBe('pami[p,a]>x:4')
    expect(printPattern(parsed("d : 2 u >[ D U ] p' 9 | . - x U:5"))).toBe("d:2u>[DU]p'9|.-xU:5")
  })

  it('a muted hit without strums keeps a grid: on the downbeat it is down', () => {
    expect(strokes('x')).toEqual([[0, { kind: 'mute', dir: 'down', velocity: 0.7 }]])
  })

  it('print ∘ parse is a fixed point, and the music is the same', () => {
    const symbol = fc.constantFrom(
      ...'DUdux-.pima123>[],|: '.split(''),
      "p'",
      ':4',
      '[p,a]',
      '[DU]',
    )
    fc.assert(
      fc.property(fc.array(symbol, { maxLength: 16 }), (parts) => {
        const first = parsePattern(parts.join(''))
        if (!first.ok) return
        const text = printPattern(first.value)
        const again = parsePattern(text)
        expect(again.ok).toBe(true)
        if (!again.ok) return
        expect(printPattern(again.value)).toBe(text)
        expect(again.value.music).toEqual(first.value.music)
        expect(duration(again.value.music)).toBe(again.value.ticks)
      }),
      { numRuns: 2000 },
    )
  })
})

describe('an accent on a group', () => {
  it('accents every stroke in it', () => {
    const r = parsePattern('>[DU] D U D')
    if (!r.ok) throw new Error(r.error.code)
    const strokes = perform(r.value.music).events.map((e) => e.value)
    expect(strokes.slice(0, 2).map((s) => ('velocity' in s ? s.velocity : 0))).toEqual([1, 1])
    expect(strokes.slice(2).map((s) => ('velocity' in s ? s.velocity : 0))).toEqual([0.8, 0.8, 0.8])
  })
})

describe('blanks are a space or a tab, as in every language', () => {
  it('a no-break space is not a blank', () => {
    expect(parsePattern('D U').ok).toBe(true)
    expect(parsePattern('D\u00A0U').ok).toBe(false)
  })
})
