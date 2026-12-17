import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { intervalArb, pitchArb, simpleAlterArb } from './arbitraries.spec-helpers'
import {
  between,
  interval,
  negate,
  respell,
  sameInterval,
  transposePitch,
  transposePitchClass,
} from './interval'
import { intervalInKey, keySignature } from './key'
import type { Pitch, PitchClass } from './pitch'
import { chroma, midi, pitchClassOf, sameSounding, sameWritten, sharpSpelling } from './pitch'

const p = (step: Pitch['step'], alter: Pitch['alter'], octave: number): Pitch => ({
  step,
  alter,
  octave,
})
const pc = (step: PitchClass['step'], alter: PitchClass['alter']): PitchClass => ({ step, alter })

describe('pitch', () => {
  it('MIDI numbers: C4 = 60, A4 = 69, B♯3 = 60, C♭4 = 59', () => {
    expect(midi(p('C', 0, 4))).toBe(60)
    expect(midi(p('A', 0, 4))).toBe(69)
    expect(midi(p('B', 1, 3))).toBe(60)
    expect(midi(p('C', -1, 4))).toBe(59)
    expect(midi(p('E', 0, 2))).toBe(40)
  })

  it('two equalities: D♯4 and E♭4 sound the same but are written differently', () => {
    expect(sameSounding(p('D', 1, 4), p('E', -1, 4))).toBe(true)
    expect(sameWritten(p('D', 1, 4), p('E', -1, 4))).toBe(false)
    expect(chroma(pc('D', 1))).toBe(chroma(pc('E', -1)))
  })

  it('the class of a pitch drops the octave and keeps the spelling', () => {
    expect(pitchClassOf(p('D', 1, 4))).toEqual(pc('D', 1))
    expect(pitchClassOf(p('E', -1, 2))).toEqual(pc('E', -1))
    expect(pitchClassOf(p('B', 1, 3))).not.toEqual(pitchClassOf(p('C', 0, 4)))
  })

  it('default spelling: naturals and sharps', () => {
    expect([0, 1, 3, 6, 10, 11, -1, 13].map((c) => sharpSpelling(c))).toEqual([
      pc('C', 0),
      pc('C', 1),
      pc('D', 1),
      pc('F', 1),
      pc('A', 1),
      pc('B', 0),
      pc('B', 0),
      pc('C', 1),
    ])
  })
})

describe('interval', () => {
  it('reads the table notation', () => {
    expect(interval('1P')).toEqual({ degrees: 0, semitones: 0 })
    expect(interval('3m')).toEqual({ degrees: 2, semitones: 3 })
    expect(interval('5d')).toEqual({ degrees: 4, semitones: 6 })
    expect(interval('4A')).toEqual({ degrees: 3, semitones: 6 })
    expect(interval('7d')).toEqual({ degrees: 6, semitones: 9 })
    expect(interval('9M')).toEqual({ degrees: 8, semitones: 14 })
    expect(interval('11A')).toEqual({ degrees: 10, semitones: 18 })
    expect(interval('13M')).toEqual({ degrees: 12, semitones: 21 })
    expect(interval('-3m')).toEqual({ degrees: -2, semitones: -3 })
  })

  it('rejects malformed or impossible names', () => {
    for (const bad of ['', '3', 'm3', '0P', '3P', '5M', '3x']) {
      expect(() => interval(bad), bad).toThrow()
    }
  })

  it('transposition keeps spelling: C + A1 = C♯, C + m2 = D♭, D♯ + m2 = E, E♭ + A1 = E', () => {
    expect(transposePitch(p('C', 0, 4), interval('1A'))).toEqual(p('C', 1, 4))
    expect(transposePitch(p('C', 0, 4), interval('2m'))).toEqual(p('D', -1, 4))
    expect(transposePitch(p('D', 1, 4), interval('2m'))).toEqual(p('E', 0, 4))
    expect(transposePitch(p('E', -1, 4), interval('1A'))).toEqual(p('E', 0, 4))
    expect(transposePitch(p('B', 0, 3), interval('2m'))).toEqual(p('C', 0, 4))
    expect(transposePitch(p('C', 0, 4), interval('-2M'))).toEqual(p('B', -1, 3))
  })

  it('a triple accidental is a RangeError, not a silent wrong note', () => {
    expect(() => transposePitch(p('B', 2, 4), interval('1A'))).toThrow(RangeError)
  })

  it('between is the inverse of transposition', () => {
    expect(between(p('C', 0, 4), p('E', -1, 4))).toEqual(interval('3m'))
    expect(between(p('C', 0, 4), p('D', 1, 4))).toEqual(interval('2A'))
  })

  it('respell removes double accidentals only', () => {
    expect(respell(pc('F', 2))).toEqual(pc('G', 0))
    expect(respell(pc('B', -2))).toEqual(pc('A', 0))
    expect(respell(pc('E', 2))).toEqual(pc('F', 1))
    expect(respell(pc('C', -1))).toEqual(pc('C', -1))
  })

  it('property: transposition moves the sound by exactly the semitones', () => {
    fc.assert(
      fc.property(pitchArb, intervalArb, (pitch, iv) => {
        fc.pre(Math.abs(pitch.alter) <= 1)
        expect(midi(transposePitch(pitch, iv))).toBe(midi(pitch) + iv.semitones)
      }),
    )
  })

  it('property: transposing there and back restores the WRITTEN pitch', () => {
    fc.assert(
      fc.property(pitchArb, intervalArb, (pitch, iv) => {
        fc.pre(Math.abs(pitch.alter) <= 1)
        const back = transposePitch(transposePitch(pitch, iv), negate(iv))
        expect(sameWritten(back, pitch)).toBe(true)
      }),
    )
  })

  it('property: between(a, transpose(a, iv)) = iv', () => {
    fc.assert(
      fc.property(pitchArb, intervalArb, (pitch, iv) => {
        fc.pre(Math.abs(pitch.alter) <= 1)
        expect(sameInterval(between(pitch, transposePitch(pitch, iv)), iv)).toBe(true)
      }),
    )
  })
})

describe('key', () => {
  it('signatures: G major +1, F major −1, A minor 0, F♯ minor +3, B♭ minor −5', () => {
    expect(keySignature({ tonic: pc('G', 0), mode: 'major' })).toBe(1)
    expect(keySignature({ tonic: pc('F', 0), mode: 'major' })).toBe(-1)
    expect(keySignature({ tonic: pc('A', 0), mode: 'minor' })).toBe(0)
    expect(keySignature({ tonic: pc('F', 1), mode: 'minor' })).toBe(3)
    expect(keySignature({ tonic: pc('B', -1), mode: 'minor' })).toBe(-5)
  })

  it('the interval for a transposition picks the key with fewer accidentals', () => {
    const C = { tonic: pc('C', 0), mode: 'major' } as const
    const A = { tonic: pc('A', 0), mode: 'major' } as const
    const up = (key: typeof C | typeof A, s: number) =>
      transposePitchClass(key.tonic, intervalInKey(key, s))
    expect(up(C, 1)).toEqual(pc('D', -1))
    expect(up(C, 3)).toEqual(pc('E', -1))
    expect(up(C, 6)).toEqual(pc('G', -1)) // tritone tie → flat side
    expect(up(A, 1)).toEqual(pc('B', -1))
    expect(up(C, 0)).toEqual(pc('C', 0))
    // From a sharp key the simple target wins, whatever the interval.
    const Cs = { tonic: pc('C', 1), mode: 'major' } as const
    expect(transposePitchClass(Cs.tonic, intervalInKey(Cs, -1))).toEqual(pc('C', 0))
    expect(transposePitchClass(Cs.tonic, intervalInKey(Cs, 2))).toEqual(pc('E', -1))
    expect(intervalInKey(C, 13)).toEqual({ degrees: 8, semitones: 13 })
    expect(intervalInKey(C, -11)).toEqual({ degrees: -6, semitones: -11 })
  })

  it('semitones are whole: a fraction is a RangeError', () => {
    const C = { tonic: pc('C', 0), mode: 'major' } as const
    expect(() => intervalInKey(C, 1.5)).toThrow(RangeError)
    expect(() => intervalInKey(C, Number.NaN)).toThrow(RangeError)
  })

  it('property: the target key never has more than 7 accidentals', () => {
    fc.assert(
      fc.property(
        simpleAlterArb,
        fc.constantFrom(...(['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const)),
        fc.constantFrom('major', 'minor'),
        fc.integer({ min: -24, max: 24 }),
        (alter, step, mode, semitones) => {
          const key = { tonic: pc(step, alter), mode }
          const tonic = transposePitchClass(key.tonic, intervalInKey(key, semitones))
          expect(Math.abs(keySignature({ tonic, mode }))).toBeLessThanOrEqual(7)
        },
      ),
    )
  })

  it('property: the chosen interval spans exactly the requested semitones', () => {
    fc.assert(
      fc.property(
        simpleAlterArb,
        fc.constantFrom(...(['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const)),
        fc.constantFrom('major', 'minor'),
        fc.integer({ min: -24, max: 24 }),
        (alter, step, mode, semitones) => {
          expect(intervalInKey({ tonic: pc(step, alter), mode }, semitones).semitones).toBe(
            semitones,
          )
        },
      ),
    )
  })
})
