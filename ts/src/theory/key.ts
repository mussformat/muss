import type { Interval } from './interval'
import { between } from './interval'
import type { Pitch, PitchClass } from './pitch'
import { chroma, midi, mod, samePitchClass, STEPS } from './pitch'

/** A key: tonic and mode. Enough for naming (`A minor`) and for spelling a transposition. */
export interface Key {
  readonly tonic: PitchClass
  readonly mode: 'major' | 'minor'
}

/** Position on the circle of fifths of the natural steps (C = 0, G = 1, F = −1). */
const STEP_FIFTHS: Readonly<Record<PitchClass['step'], number>> = {
  F: -1,
  C: 0,
  G: 1,
  D: 2,
  A: 3,
  E: 4,
  B: 5,
}

/** Key signature as a signed count: +3 is three sharps (A major, F♯ minor), −2 two flats. */
export function keySignature(key: Key): number {
  const fifths = STEP_FIFTHS[key.tonic.step] + 7 * key.tonic.alter
  return key.mode === 'major' ? fifths : fifths - 3
}

/**
 * The interval to transpose a piece in `key` by `semitones`: of the target tonics
 * that sound `semitones` away (spelled with at most one accidental), the one whose key has the
 * fewest accidentals; the interval is whatever spells the way there. `C` up 1 → `D♭` (5 flats)
 * rather than `C♯` (7 sharps); `C♯` down 1 → `C`, not `B♯` (12 sharps) — a diminished octave is a
 * fine interval when the key it lands in is simple. A tie keeps the flat side.
 */
export function intervalInKey(key: Key, semitones: number): Interval {
  if (!Number.isInteger(semitones))
    throw new RangeError(`Semitones must be an integer: ${semitones}`)
  const start: Pitch = { ...key.tonic, octave: 4 }
  const target = midi(start) + semitones
  let best: { iv: Interval; signature: number } | undefined
  for (const step of STEPS) {
    for (const alter of [-1, 0, 1] as const) {
      const tonic: PitchClass = { step, alter }
      if (chroma(tonic) !== mod(target, 12)) continue
      // The octave follows the written step: B♯3 sounds as C4.
      const octave = Math.floor((target - alter) / 12) - 1
      const iv = between(start, { step, alter, octave })
      const signature = keySignature({ tonic, mode: key.mode })
      if (!best || better(signature, best.signature)) best = { iv, signature }
    }
  }
  if (!best) throw new RangeError(`No spelling for ${semitones} semitones from this key`)
  return best.iv
}

/** Fewer accidentals wins; on a tie the flat side (lower signed signature). */
function better(candidate: number, current: number): boolean {
  const a = Math.abs(candidate)
  const b = Math.abs(current)
  return a < b || (a === b && candidate < current)
}

/** The same key: mode and tonic as written (`Gb major` is not `F# major`). */
export function sameKey(a: Key, b: Key): boolean {
  return a.mode === b.mode && samePitchClass(a.tonic, b.tonic)
}
