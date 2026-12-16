import { describe, expect, it } from 'vitest'

import {
  codePoints,
  editDistance,
  parseDecimal,
  parseKey,
  parseMeter,
  parseOrigin,
  parsePitch,
  parseSongRef,
  parseWhole,
  printKey,
  printMeter,
  printOrigin,
  printPitch,
  printSongRef,
  SLUG,
} from './values'

describe('song values', () => {
  it('reads and prints pitches with up to two accidentals and negative octaves', () => {
    expect(parsePitch('E2')).toEqual({ step: 'E', alter: 0, octave: 2 })
    expect(parsePitch('F##3')).toEqual({ step: 'F', alter: 2, octave: 3 })
    expect(parsePitch('Bbb-1')).toEqual({ step: 'B', alter: -2, octave: -1 })
    expect(Object.is(parsePitch('C-0')!.octave, 0)).toBe(true)
    for (const bad of ['H2', 'E', 'e2', 'E10', 'E#b2']) expect(parsePitch(bad)).toBeUndefined()
    for (const t of ['E2', 'F##3', 'Bbb-1', 'Db4']) expect(printPitch(parsePitch(t)!)).toBe(t)
  })

  it('reads meters the core allows', () => {
    expect(parseMeter('6/8')).toEqual({ num: 6, den: 8 })
    expect(parseMeter('64/32')).toEqual({ num: 64, den: 32 })
    for (const bad of ['4/3', '0/4', '65/4', '4/64', '4-4', '4/4 '])
      expect(parseMeter(bad)).toBeUndefined()
    expect(printMeter({ num: 12, den: 8 })).toBe('12/8')
  })

  it('reads keys: a tonic with one accidental and a mode', () => {
    expect(parseKey('F# minor')).toEqual({ tonic: { step: 'F', alter: 1 }, mode: 'minor' })
    expect(parseKey('Bb\tmajor')).toEqual({ tonic: { step: 'B', alter: -1 }, mode: 'major' })
    for (const bad of ['Am', 'A dorian', 'A## minor', 'a minor'])
      expect(parseKey(bad)).toBeUndefined()
    expect(printKey({ tonic: { step: 'E', alter: -1 }, mode: 'major' })).toBe('Eb major')
  })

  it('reads whole and decimal numbers strictly', () => {
    expect(parseWhole('092')).toBe(92)
    expect(parseWhole('12345')).toBeUndefined()
    expect(parseWhole('123', 2)).toBeUndefined()
    expect(parseWhole('-1')).toBeUndefined()
    expect(parseDecimal('0.670')).toBe(0.67)
    expect(parseDecimal('1')).toBe(1)
    for (const bad of ['.5', '0.', '1e3', '-0.5', '0.5.1'])
      expect(parseDecimal(bad)).toBeUndefined()
  })

  it('reads song references and section origins', () => {
    expect(parseSongRef('a-song@0f')).toEqual({ song: 'a-song', rev: '0f' })
    for (const bad of ['a-song', 'A@0f', 'a@0F', 'a@', 'a@xyz'])
      expect(parseSongRef(bad)).toBeUndefined()
    expect(printSongRef({ song: 'a', rev: '1' })).toBe('a@1')
    const o = parseOrigin('rising-sun@0123abcd:verse#2/7')
    expect(o).toEqual({
      song: 'rising-sun',
      rev: '0123abcd',
      section: 'verse',
      occurrence: 2,
      bar: 7,
    })
    expect(printOrigin(o!)).toBe('rising-sun@0123abcd:verse#2/7')
    const later = parseOrigin('s@1:v#1/3*2')
    expect(later).toEqual({ song: 's', rev: '1', section: 'v', occurrence: 1, bar: 3, pass: 2 })
    expect(printOrigin(later!)).toBe('s@1:v#1/3*2')
    // An offset into the bar is reserved in the record, `+TICK`, from 1.
    const inside = parseOrigin('s@1:v#1/3*2+480')
    expect(inside).toEqual({ ...later, tick: 480 })
    expect(printOrigin(inside!)).toBe('s@1:v#1/3*2+480')
    expect(parseOrigin('s@1:v#1/3+0')).toBeUndefined()
    expect(parseOrigin('s@1:v#1/3+1234567')).toBeUndefined()
    for (const bad of [
      's@1:v#0/0',
      's@1:v#1',
      's@1:V#1/0',
      's@1#1/0',
      's:v#1/0',
      's@1:v#1/0*1',
      's@1:v#1/0*',
    ])
      expect(parseOrigin(bad)).toBeUndefined()
  })

  it('muss names the arrangement in a reference, a song-style reference does not', () => {
    const ref = { song: 'ode', arrangement: 'level-2', rev: '0123456789abcdef' }
    expect(parseSongRef('ode~level-2@0123456789abcdef', 'arrangement')).toEqual(ref)
    expect(printSongRef(ref)).toBe('ode~level-2@0123456789abcdef')
    expect(parseSongRef('ode@0f', 'arrangement')).toBeUndefined()
    expect(parseSongRef('ode~tab@0f')).toBeUndefined()
    for (const bad of ['ode~@0f', 'ode~Tab@0f', '~tab@0f', 'ode~tab~x@0f'])
      expect(parseSongRef(bad, 'arrangement')).toBeUndefined()
    const o = parseOrigin('ode~chords@0f:verse#2/7*3', 'arrangement')
    expect(o).toEqual({
      song: 'ode',
      arrangement: 'chords',
      rev: '0f',
      section: 'verse',
      occurrence: 2,
      bar: 7,
      pass: 3,
    })
    expect(printOrigin(o!)).toBe('ode~chords@0f:verse#2/7*3')
    expect(parseOrigin('ode@0f:verse#2/7', 'arrangement')).toBeUndefined()
    expect(parseOrigin('ode~chords@0f:verse#2/7')).toBeUndefined()
  })

  it('slugs are lower case with single hyphens inside', () => {
    for (const ok of ['a', 'verse-2', 'x5']) expect(SLUG.test(ok)).toBe(true)
    for (const bad of ['', '-a', 'a-', 'a--b', 'Verse', 'a_b']) expect(SLUG.test(bad)).toBe(false)
  })

  it('counts edits with swaps of neighbours as one', () => {
    expect(editDistance('secton', 'section')).toBe(1)
    expect(editDistance('from', 'form')).toBe(1)
    expect(editDistance('meta', 'meta')).toBe(0)
    expect(editDistance('lyrics', 'meta')).toBeGreaterThan(2)
    expect(editDistance('', 'abc')).toBe(3)
  })

  it('counts code points, not UTF-16 units', () => {
    expect(codePoints('a\tb')).toBe(3)
    expect(codePoints('😀é')).toBe(2)
    expect(codePoints('\uD83D')).toBe(1)
  })
})
