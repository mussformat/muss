import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { chordToId } from './chord-id'
import { CHORD_TYPES } from './chord-types'
import type { Key } from './key'
import type { Degree, Numeral } from './numeral'
import { chordOfNumeral, hasNumeral, parseNumeral, printNumeral, scaleDegree } from './numeral'
import { parseKey } from '../song/values'

const keyOf = (text: string): Key => {
  const key = parseKey(text)
  if (!key) throw new Error(`no key ${text}`)
  return key
}
/** Every key of at most seven accidentals. */
/** Every key a file can name. */
const KEYS = [...'ABCDEFG'].flatMap((step) =>
  ['', 'b', '#'].flatMap((sign) =>
    ['major', 'minor'].map((mode) => keyOf(`${step}${sign} ${mode}`)),
  ),
)
const parsed = (text: string): Numeral => {
  const result = parseNumeral(text)
  if (!result.ok) throw new Error(`${text}: ${result.error.code}`)
  return result.value
}
/** A progression in a key, as chord ids. */
const play = (key: string, numerals: string) =>
  numerals.split(' ').map((n) => chordToId(chordOfNumeral(keyOf(key), parsed(n))))

describe('roman numerals — parse', () => {
  it('reads the degree, the case as quality and the suffix', () => {
    expect(parsed('I')).toEqual({ degree: 1, alter: 0, type: 'maj' })
    expect(parsed('vi')).toEqual({ degree: 6, alter: 0, type: 'm' })
    expect(parsed('V7')).toEqual({ degree: 5, alter: 0, type: '7' })
    expect(parsed('ii7')).toEqual({ degree: 2, alter: 0, type: 'm7' })
    expect(parsed('bVII')).toEqual({ degree: 7, alter: -1, type: 'maj' })
    expect(parsed('♯iv°')).toEqual({ degree: 4, alter: 1, type: 'dim' })
    expect(parsed('viio7')).toEqual({ degree: 7, alter: 0, type: 'dim7' })
    expect(parsed('iiø7')).toEqual({ degree: 2, alter: 0, type: 'm7b5' })
    expect(parsed('Imaj7')).toEqual({ degree: 1, alter: 0, type: 'maj7' })
    expect(parsed(' IV ')).toEqual({ degree: 4, alter: 0, type: 'maj' })
  })

  it('reads the longest roman: VII is not V + II, IV is not I + V', () => {
    expect(parsed('VII').degree).toBe(7)
    expect(parsed('iv').degree).toBe(4)
    expect(parsed('III').degree).toBe(3)
  })

  it('fails with a code and the place of the offending part', () => {
    expect(parseNumeral('  ')).toEqual({
      ok: false,
      error: { code: 'empty', offset: 0, length: 0 },
    })
    expect(parseNumeral('X7')).toMatchObject({ error: { code: 'unknown-degree', offset: 0 } })
    expect(parseNumeral('bX')).toMatchObject({ error: { code: 'unknown-degree', offset: 1 } })
    expect(parseNumeral('Vi')).toMatchObject({ error: { code: 'unknown-degree', offset: 0 } })
    expect(parseNumeral('vI')).toMatchObject({ error: { code: 'unknown-degree', offset: 0 } })
    expect(parseNumeral('bVIi')).toMatchObject({ error: { code: 'unknown-degree', offset: 1 } })
    expect(parseNumeral('V7b9')).toEqual({
      ok: false,
      error: { code: 'unknown-suffix', offset: 1, length: 3 },
    })
    // Lengths count code points, as every error of the package.
    expect(parseNumeral('V𝄪𝄪')).toMatchObject({ error: { offset: 1, length: 2 } })
    // The case decides what a suffix may be: a major chord has no `°`, a minor one no `+`.
    expect(parseNumeral('V°')).toMatchObject({ error: { code: 'unknown-suffix', offset: 1 } })
    expect(parseNumeral('vi+')).toMatchObject({ error: { code: 'unknown-suffix', offset: 2 } })
  })
})

describe('roman numerals — print', () => {
  it('prints the canonical spelling', () => {
    expect(printNumeral(parsed('♭VII'))).toBe('bVII')
    expect(printNumeral(parsed('viio'))).toBe('vii°')
    expect(printNumeral(parsed('iiø'))).toBe('iiø7')
  })

  it('print ∘ parse is the identity on numerals', () => {
    const typed = CHORD_TYPES.map((r) => r.id).filter(hasNumeral)
    const numeral = fc.record({
      degree: fc.constantFrom<Degree>(1, 2, 3, 4, 5, 6, 7),
      alter: fc.constantFrom<-1 | 0 | 1>(-1, 0, 1),
      type: fc.constantFrom(...typed),
    })
    fc.assert(
      fc.property(numeral, (n) => {
        expect(parseNumeral(printNumeral(n))).toEqual({ ok: true, value: n })
      }),
    )
  })

  it('refuses a type without a numeral', () => {
    expect(hasNumeral('7sharp9')).toBe(false)
    expect(() => printNumeral({ degree: 5, alter: 0, type: '7sharp9' })).toThrow(RangeError)
  })
})

describe('roman numerals — chords in a key', () => {
  it('golden progressions', () => {
    expect(play('C major', 'I V vi IV')).toEqual(['C', 'G', 'A-m', 'F'])
    expect(play('G major', 'I bVII IV I')).toEqual(['G', 'F', 'C', 'G'])
    expect(play('A major', 'ii7 V7 Imaj7')).toEqual(['B-m7', 'E-7', 'A-maj7'])
    expect(play('C major', 'vii° bIII')).toEqual(['B-dim', 'Eb'])
    // The natural minor: V is major on the 5th degree, VII is the natural 7th.
    expect(play('A minor', 'i VII VI V')).toEqual(['A-m', 'G', 'F', 'E'])
    expect(play('Eb minor', 'i iv V7')).toEqual(['Eb-m', 'Ab-m', 'Bb-7'])
    expect(play('F# minor', 'i VI III VII')).toEqual(['Fsharp-m', 'D', 'A', 'E'])
    expect(play('Db major', 'I IV V vi')).toEqual(['Db', 'Gb', 'Ab', 'Bb-m'])
  })

  it('respells a root that would need a double accidental', () => {
    // B♭ minor: the 3rd is D♭, a flat on it is D♭♭ — written C.
    expect(play('Bb minor', 'bIII')).toEqual(['C'])
    expect(play('Gb major', 'bvii°7')).toEqual(['E-dim7'])
  })

  it('respells a degree that would need a triple accidental', () => {
    // D♭ minor: the 6th is B♭♭, a flat on it is written A♭.
    expect(play('Db minor', 'VI bVI')).toEqual(['A', 'Ab'])
    expect(play('Gb minor', 'bIII bVI')).toEqual(['Ab', 'Db'])
    expect(play('G# major', '#VII')).toEqual(['Gsharp'])
  })

  it('the natural scales', () => {
    const steps = (id: string) =>
      ([1, 2, 3, 4, 5, 6, 7] as const).map((d) =>
        chordToId({ root: scaleDegree(keyOf(id), d), type: 'maj' }),
      )
    expect(steps('A minor')).toEqual(['A', 'B', 'C', 'D', 'E', 'F', 'G'])
    expect(steps('Eb major')).toEqual(['Eb', 'F', 'G', 'Ab', 'Bb', 'C', 'D'])
  })

  it('every numeral spells in every key', () => {
    const typed = CHORD_TYPES.map((r) => r.id).filter(hasNumeral)
    for (const key of KEYS)
      for (const degree of [1, 2, 3, 4, 5, 6, 7] as const)
        for (const alter of [-1, 0, 1] as const)
          for (const type of typed)
            expect(() => chordOfNumeral(key, { degree, alter, type })).not.toThrow()
  })
})
