import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { chordArb, intervalArb, simpleAlterArb, typeArb } from './arbitraries.spec-helpers'
import type { Chord } from './chord'
import { chordTones, sameChord, transposeChord } from './chord'
import { chordFromId, chordToId } from './chord-id'
import { CHORD_TYPES, normalizeQuality, QUALITY_LOOKUP } from './chord-types'
import type { Dialect } from './dialects'
import { INTL, LETTERS } from './dialects'
import { negate } from './interval'
import type { PitchClass } from './pitch'
import { chroma } from './pitch'
import type { ParseResult } from './symbol'
import { parseChord, parseChordExact, printChord, readNote } from './symbol'

const pc = (step: PitchClass['step'], alter: PitchClass['alter'] = 0): PitchClass => ({
  step,
  alter,
})

function attempt<T>(f: () => T): T | undefined {
  try {
    return f()
  } catch {
    return undefined
  }
}

function ok(result: ParseResult<Chord>): Chord {
  if (!result.ok) throw new Error(`Expected a chord, got ${JSON.stringify(result.error)}`)
  return result.value
}

/** Golden table: input, dialect → id, canonical print in that dialect. */
const GOLDEN: readonly [input: string, dialect: Dialect, id: string, canonical: string][] = [
  ['C', INTL, 'C', 'C'],
  ['Am', INTL, 'A-m', 'Am'],
  ['Amin', INTL, 'A-m', 'Am'],
  ['A-', INTL, 'A-m', 'Am'],
  ['Ami', INTL, 'A-m', 'Am'],
  ['C#m7/G', INTL, 'Csharp-m7_G', 'C♯m7/G'],
  ['C#m7/G#', INTL, 'Csharp-m7_Gsharp', 'C♯m7/G♯'],
  ['Db', INTL, 'Db', 'D♭'],
  ['C#', INTL, 'Csharp', 'C♯'],
  ['Bb7', INTL, 'Bb-7', 'B♭7'],
  ['B♭7', INTL, 'Bb-7', 'B♭7'],
  ['Cb', INTL, 'Cb', 'C♭'],
  ['E#', INTL, 'Esharp', 'E♯'],
  ['F##', INTL, 'Fsharpsharp', 'F♯♯'],
  ['Ebb', INTL, 'Ebb', 'E♭♭'],
  ['Cb5', INTL, 'Cb-5', 'C♭5'],
  ['C6/9', INTL, 'C-69', 'C6/9'],
  ['C69', INTL, 'C-69', 'C6/9'],
  ['Cm6/9', INTL, 'C-m69', 'Cm6/9'],
  ['C6/9/E', INTL, 'C-69_E', 'C6/9/E'],
  ['Cadd9', INTL, 'C-add9', 'Cadd9'],
  ['C(add9)', INTL, 'C-add9', 'Cadd9'],
  ['Cm(add9)', INTL, 'C-madd9', 'Cm(add9)'],
  ['Cmadd9', INTL, 'C-madd9', 'Cm(add9)'],
  ['C7b9', INTL, 'C-7b9', 'C7♭9'],
  ['C7(b9)', INTL, 'C-7b9', 'C7♭9'],
  ['C7-9', INTL, 'C-7b9', 'C7♭9'],
  ['C7#9', INTL, 'C-7sharp9', 'C7♯9'],
  ['C7(#9)', INTL, 'C-7sharp9', 'C7♯9'],
  ['C7#11', INTL, 'C-7sharp11', 'C7♯11'],
  ['C9#11', INTL, 'C-9sharp11', 'C9♯11'],
  ['Csus2', INTL, 'C-sus2', 'Csus2'],
  ['Csus', INTL, 'C-sus4', 'Csus4'],
  ['Csus4', INTL, 'C-sus4', 'Csus4'],
  ['C7sus4', INTL, 'C-7sus4', 'C7sus4'],
  ['C7sus', INTL, 'C-7sus4', 'C7sus4'],
  ['Cmaj7', INTL, 'C-maj7', 'Cmaj7'],
  ['CM7', INTL, 'C-maj7', 'Cmaj7'],
  ['CΔ', INTL, 'C-maj7', 'Cmaj7'],
  ['CMaj7', INTL, 'C-maj7', 'Cmaj7'],
  ['Cm7', INTL, 'C-m7', 'Cm7'],
  ['C-7', INTL, 'C-m7', 'Cm7'],
  ['Cmin7', INTL, 'C-m7', 'Cm7'],
  ['CmMaj7', INTL, 'C-mmaj7', 'Cm(maj7)'],
  ['Cm(maj7)', INTL, 'C-mmaj7', 'Cm(maj7)'],
  ['CmM7', INTL, 'C-mmaj7', 'Cm(maj7)'],
  ['Cø', INTL, 'C-m7b5', 'Cm7♭5'],
  ['Cm7b5', INTL, 'C-m7b5', 'Cm7♭5'],
  ['Cm7-5', INTL, 'C-m7b5', 'Cm7♭5'],
  ['C°7', INTL, 'C-dim7', 'Cdim7'],
  ['Co7', INTL, 'C-dim7', 'Cdim7'],
  ['Cdim7', INTL, 'C-dim7', 'Cdim7'],
  ['C+', INTL, 'C-aug', 'Caug'],
  ['Caug', INTL, 'C-aug', 'Caug'],
  ['C7#5', INTL, 'C-7sharp5', 'C7♯5'],
  ['C+7', INTL, 'C-7sharp5', 'C7♯5'],
  ['Caug7', INTL, 'C-7sharp5', 'C7♯5'],
  ['C/E', INTL, 'C_E', 'C/E'],
  ['D/F#', INTL, 'D_Fsharp', 'D/F♯'],
  ['Ab/Eb', INTL, 'Ab_Eb', 'A♭/E♭'],
  ['Am/G', INTL, 'A-m_G', 'Am/G'],
  ['C5', INTL, 'C-5', 'C5'],
  ['  Em  ', INTL, 'E-m', 'Em'],
]

describe('golden symbols', () => {
  it.each(GOLDEN)('%s (%o) → %s, %s', (input, dialect, id, canonical) => {
    const chord = ok(parseChord(input, dialect))
    expect(chordToId(chord)).toBe(id)
    expect(printChord(chord, dialect)).toBe(canonical)
  })

  it('ASCII typography', () => {
    const chord = ok(parseChord('F#m7b5/C#', INTL))
    expect(printChord(chord, INTL, { typography: 'ascii' })).toBe('F#m7b5/C#')
    expect(printChord(chord, INTL)).toBe('F♯m7♭5/C♯')
  })
})

describe('no guessing: failures are data', () => {
  const FAILURES: readonly [string, Dialect, string, number, number, string?][] = [
    ['', INTL, 'empty', 0, 0],
    ['   ', INTL, 'empty', 0, 0],
    ['H7', INTL, 'unknown-root', 0, 1, 'h'],
    ['Lam', INTL, 'unknown-root', 0, 1, 'solfege'],
    ['X', INTL, 'unknown-root', 0, 1],
    ['C(b5)', INTL, 'unknown-quality', 1, 4],
    ['C/9', INTL, 'unknown-quality', 1, 2],
    ['Cm7/', INTL, 'unknown-quality', 1, 3],
    ['C-5', INTL, 'unknown-quality', 1, 2],
    ['C2', INTL, 'unknown-quality', 1, 1],
    ['Csus#4', INTL, 'unknown-quality', 1, 5],
    ['Ch7', INTL, 'unknown-quality', 1, 2],
    ['C maj7', INTL, 'unknown-quality', 1, 5],
    ['Calt', INTL, 'unknown-quality', 1, 3],
    // Code points, not UTF-16 units: `𝄪` (U+1D12A) is one.
    ['C𝄪', INTL, 'unknown-quality', 1, 1],
    ['C𝄪7', INTL, 'unknown-quality', 1, 2],
    ['Cbdim7', INTL, 'unspellable', 0, 6],
    ['Fbdim7', INTL, 'unspellable', 0, 6],
    ['Fbbdim', INTL, 'unspellable', 0, 6],
  ]

  it.each(FAILURES)('%s (%o) → %s', (input, dialect, code, offset, length, hint) => {
    const result = parseChord(input, dialect)
    expect(result.ok).toBe(false)
    if (result.ok) return
    expect(result.error).toEqual(
      hint === undefined ? { code, offset, length } : { code, offset, length, hint },
    )
  })

  it('parseChord trims whitespace; parseChordExact does not', () => {
    expect(ok(parseChord('\u00a0Am\u3000', INTL))).toEqual(ok(parseChordExact('Am', INTL)))
    expect(parseChord('\u00a0Cx', INTL)).toEqual({
      ok: false,
      error: { code: 'unknown-quality', offset: 1, length: 1 },
    })
    expect(parseChordExact('\u00a0Cx', INTL)).toEqual({
      ok: false,
      error: { code: 'unknown-root', offset: 0, length: 1 },
    })
    expect(parseChordExact('C\ufeff', INTL)).toEqual({
      ok: false,
      error: { code: 'unknown-quality', offset: 1, length: 1 },
    })
  })

  it('written equality: the type, the root and the bass all count', () => {
    const c = (text: string) => ok(parseChord(text, INTL))
    expect(sameChord(c('C'), c('C'))).toBe(true)
    expect(sameChord(c('C'), c('Cm'))).toBe(false)
    expect(sameChord(c('C#'), c('Db'))).toBe(false)
    expect(sameChord(c('C/E'), c('C/E'))).toBe(true)
    expect(sameChord(c('C/E'), c('C/Fb'))).toBe(false)
    expect(sameChord(c('C/E'), c('C'))).toBe(false)
    expect(sameChord(c('C'), c('C/E'))).toBe(false)
  })

  it('CM7 and Cm7 are different chords', () => {
    expect(ok(parseChord('CM7', INTL)).type).toBe('maj7')
    expect(ok(parseChord('Cm7', INTL)).type).toBe('m7')
  })
})

describe('chord ids', () => {
  it('strict decoder: no guess on anything that is not canonical', () => {
    expect(chordFromId('Cb-dim7')).toBeNull()
    for (const bad of [
      'C-M7',
      'cs-m7',
      'C-maj',
      'C-',
      'Cs-m7',
      'H-m',
      'C_',
      'C-m7_',
      'C--m',
      'C-xyz',
      '',
    ]) {
      expect(chordFromId(bad), bad).toBeNull()
    }
  })

  it('canonical ids stay unique after lowercasing (case-insensitive file systems)', () => {
    const seen = new Map<string, string>()
    for (const row of CHORD_TYPES) {
      for (const step of ['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const) {
        for (const alter of [-2, -1, 0, 1, 2] as const) {
          const id = chordToId({ root: pc(step, alter), type: row.id })
          const key = id.toLowerCase()
          expect(seen.get(key) ?? id, `${id} collides with ${seen.get(key)}`).toBe(id)
          seen.set(key, id)
        }
      }
    }
  })

  it('property: chordFromId(chordToId(c)) ≡ c', () => {
    fc.assert(
      fc.property(chordArb(), (chord) => {
        const back = chordFromId(chordToId(chord))
        expect(back && sameChord(back, chord)).toBe(true)
      }),
    )
  })
})

describe('the type table', () => {
  it('has 41 types with ids [a-z0-9]+, unique ignoring case', () => {
    expect(CHORD_TYPES).toHaveLength(41)
    const lower = new Set(CHORD_TYPES.map((row) => row.id.toLowerCase()))
    expect(lower.size).toBe(41)
    for (const row of CHORD_TYPES) expect(row.id).toMatch(/^[a-z0-9]+$/)
  })

  it('every symbol and alias reads back as its own type (no collisions)', () => {
    for (const row of CHORD_TYPES) {
      for (const spelling of [row.symbol, ...row.aliases]) {
        expect(QUALITY_LOOKUP.get(normalizeQuality(spelling)), `${row.id}: "${spelling}"`).toBe(
          row.id,
        )
      }
    }
  })

  it('no alias starts like a note in any dialect (the root is read first)', () => {
    for (const key of QUALITY_LOOKUP.keys()) {
      expect(key, key).not.toMatch(/^[A-H#b♯♭]/)
    }
  })

  it('spelled tones: C#m7 → C♯ E G♯ B, Ebdim7 → E♭ G♭ B𝄫 D𝄫', () => {
    expect(chordTones(ok(parseChord('C#m7', INTL)))).toEqual([
      pc('C', 1),
      pc('E'),
      pc('G', 1),
      pc('B'),
    ])
    expect(chordTones(ok(parseChord('Ebdim7', INTL)))).toEqual([
      pc('E', -1),
      pc('G', -1),
      pc('B', -2),
      pc('D', -2),
    ])
  })
})

describe('properties', () => {
  it('parse(print(c)) ≡ c in INTL, in both typographies', () => {
    fc.assert(
      fc.property(
        chordArb(),
        fc.constantFrom(INTL),
        fc.constantFrom('unicode' as const, 'ascii' as const),
        (chord, dialect, typography) => {
          const text = printChord(chord, dialect, { typography })
          const back = ok(parseChord(text, dialect))
          expect(sameChord(back, chord), `${text} in ${dialect.id}`).toBe(true)
        },
      ),
      { numRuns: 2000 },
    )
  })

  it('transposition is equivariant on sounding classes and undoes itself on spelling', () => {
    fc.assert(
      fc.property(chordArb(simpleAlterArb), intervalArb, (chord, iv) => {
        // A result that would need a triple accidental (C♭dim7 has B♭♭♭) is a RangeError.
        const moved = attempt(() => transposeChord(chord, iv))
        fc.pre(moved !== undefined)
        if (moved === undefined) return
        expect(chordTones(moved).map(chroma)).toEqual(
          chordTones(chord).map((tone) => (chroma(tone) + iv.semitones) % 12),
        )
        expect(sameChord(transposeChord(moved, negate(iv)), chord)).toBe(true)
      }),
    )
  })

  it('every type parses from its own canonical symbol over any root', () => {
    fc.assert(
      fc.property(typeArb, (type) => {
        const chord = { root: pc('G'), type }
        expect(ok(parseChord(printChord(chord, INTL), INTL)).type).toBe(type)
      }),
    )
  })
})

describe('dialects other than INTL', () => {
  // A made-up dialect: `H` is B natural, the whole token `B` is B flat (it takes no accidentals).
  const LETTER_H: Dialect = {
    id: 'letter-h',
    notes: { C: 'C', D: 'D', E: 'E', F: 'F', G: 'G', A: 'A', H: 'B' },
    specials: { B: pc('B', -1) },
    caseInsensitiveNotes: false,
    print: { notes: { C: 'C', D: 'D', E: 'E', F: 'F', G: 'G', A: 'A', B: 'H' }, flatNames: {} },
  }
  // A made-up dialect read in any case, with a longer name that shares a prefix with a shorter one.
  const WORDS: Dialect = {
    id: 'words',
    notes: { c: 'C', d: 'D', e: 'E', f: 'F', g: 'G', a: 'A', b: 'B', bee: 'B' },
    specials: {},
    caseInsensitiveNotes: true,
    print: { notes: LETTERS, flatNames: {} },
  }

  it('a special is a whole token: no accidental follows it', () => {
    expect(readNote('B7', 0, LETTER_H)).toEqual({ pc: pc('B', -1), length: 1 })
    expect(readNote('H#', 0, LETTER_H)).toEqual({ pc: pc('B', 1), length: 2 })
    expect(ok(parseChord('Bm', LETTER_H))).toEqual({ root: pc('B', -1), type: 'm' })
    expect(ok(parseChord('Hm', LETTER_H))).toEqual({ root: pc('B'), type: 'm' })
    expect(ok(parseChord('C/B', LETTER_H))).toEqual({
      root: pc('C'),
      type: 'maj',
      bass: pc('B', -1),
    })
  })

  it('names are read in any case when the dialect says so; the longest name wins', () => {
    expect(readNote('BEEm', 0, WORDS)).toEqual({ pc: pc('B'), length: 3 })
    expect(readNote('Beeb', 0, WORDS)).toEqual({ pc: pc('B', -1), length: 4 })
    expect(readNote('gm', 0, WORDS)).toEqual({ pc: pc('G'), length: 1 })
    expect(readNote('x', 0, WORDS)).toBeUndefined()
    expect(ok(parseChord('Beem7', WORDS))).toEqual({ root: pc('B'), type: 'm7' })
    expect(ok(parseChord('A#', WORDS))).toEqual({ root: pc('A', 1), type: 'maj' })
  })

  it('a special and a name that both match: the longer one wins', () => {
    // Made up: `Be` is B flat as a whole token, `Bee` and `B` are B natural.
    const PREFIXES: Dialect = {
      ...INTL,
      id: 'prefixes',
      notes: { ...LETTERS, Bee: 'B' },
      specials: { Be: pc('B', -1) },
    }
    expect(readNote('Be7', 0, PREFIXES)).toEqual({ pc: pc('B', -1), length: 2 })
    expect(readNote('Bee7', 0, PREFIXES)).toEqual({ pc: pc('B'), length: 3 })
    expect(readNote('B7', 0, PREFIXES)).toEqual({ pc: pc('B'), length: 1 })
    expect(readNote('xB', 1, PREFIXES)).toEqual({ pc: pc('B'), length: 1 })
  })
})
