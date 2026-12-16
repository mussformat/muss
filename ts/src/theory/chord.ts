import type { ChordTypeId } from './chord-types'
import { chordType } from './chord-types'
import type { Interval } from './interval'
import { interval, transposePitchClass } from './interval'
import type { PitchClass } from './pitch'
import { samePitchClass } from './pitch'

/**
 * A chord symbol as data: spelled root, a type from the closed table, optional bass.
 * `C#m7/G#` is `{ root: C♯, type: 'm7', bass: G♯ }`.
 */
export interface Chord {
  readonly root: PitchClass
  readonly type: ChordTypeId
  readonly bass?: PitchClass
}

/**
 * Spelled chord tones from the root up, bass excluded: `C#m7` → `C♯ E G♯ B`. Total on spellable
 * chords (`isSpellable`); `parseChord` and `chordFromId` never return any other.
 */
export function chordTones(chord: Chord): PitchClass[] {
  return chordIntervals(chord.type).map((iv) => transposePitchClass(chord.root, iv))
}

/**
 * Whether every tone fits the model's accidentals (|alter| ≤ 2). `C♭dim7` does not: its seventh is
 * B♭♭♭. Such a chord has a symbol but no notes, so the core refuses it at its doors.
 */
export function isSpellable(chord: Chord): boolean {
  try {
    chordTones(chord)
    return true
  } catch {
    return false
  }
}

export function chordIntervals(type: ChordTypeId): Interval[] {
  return chordType(type).intervals.split(' ').map(interval)
}

/**
 * Transposes root and bass by a spelled interval: `C#m7/G# + m2 = Dm7/A`. Throws a RangeError when
 * the result is not spellable (`Cdim7 − A1` would be `C♭dim7`): pick another interval or `respell`.
 */
export function transposeChord(chord: Chord, iv: Interval): Chord {
  const root = transposePitchClass(chord.root, iv)
  const result: Chord =
    chord.bass === undefined
      ? { root, type: chord.type }
      : { root, type: chord.type, bass: transposePitchClass(chord.bass, iv) }
  if (!isSpellable(result)) throw new RangeError('The transposed chord needs a triple accidental')
  return result
}

/** Written equality of chords: `C#` and `Db` differ. */
export function sameChord(a: Chord, b: Chord): boolean {
  if (a.type !== b.type || !samePitchClass(a.root, b.root)) return false
  if (a.bass === undefined || b.bass === undefined) return a.bass === b.bass
  return samePitchClass(a.bass, b.bass)
}
