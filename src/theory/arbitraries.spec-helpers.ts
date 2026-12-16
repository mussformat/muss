import fc from 'fast-check'

import type { Chord } from './chord'
import { isSpellable } from './chord'
import type { ChordTypeId } from './chord-types'
import { CHORD_TYPES } from './chord-types'
import type { Interval } from './interval'
import { interval } from './interval'
import type { Alter, Pitch, PitchClass } from './pitch'
import { STEPS } from './pitch'

/** Shared fast-check generators for the theory specs (not a spec itself: no tests here). */

export const alterArb: fc.Arbitrary<Alter> = fc.constantFrom<Alter>(-2, -1, 0, 1, 2)
export const simpleAlterArb: fc.Arbitrary<Alter> = fc.constantFrom<Alter>(-1, 0, 1)

export const pitchClassArb = (alter: fc.Arbitrary<Alter> = alterArb): fc.Arbitrary<PitchClass> =>
  fc.record({ step: fc.constantFrom(...STEPS), alter })

export const pitchArb: fc.Arbitrary<Pitch> = fc.record({
  step: fc.constantFrom(...STEPS),
  alter: alterArb,
  octave: fc.integer({ min: 0, max: 8 }),
})

export const typeArb: fc.Arbitrary<ChordTypeId> = fc.constantFrom(
  ...CHORD_TYPES.map((row) => row.id),
)

export const chordArb = (alter: fc.Arbitrary<Alter> = alterArb): fc.Arbitrary<Chord> =>
  fc
    .record({
      root: pitchClassArb(alter),
      type: typeArb,
      bass: fc.option(pitchClassArb(alter), { nil: undefined }),
    })
    .map(({ root, type, bass }): Chord =>
      bass === undefined ? { root, type } : { root, type, bass },
    )
    // Chords whose tones need a triple accidental are outside the model (`isSpellable`).
    .filter(isSpellable)

/** Simple intervals that keep |alter| ≤ 2 when applied to pitches with |alter| ≤ 1. */
export const SIMPLE_INTERVALS: readonly Interval[] = [
  '1P',
  '2m',
  '2M',
  '3m',
  '3M',
  '4P',
  '4A',
  '5d',
  '5P',
  '6m',
  '6M',
  '7m',
  '7M',
  '8P',
].map(interval)

export const intervalArb: fc.Arbitrary<Interval> = fc.constantFrom(...SIMPLE_INTERVALS)
