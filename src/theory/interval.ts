import type { Pitch, PitchClass } from './pitch'
import { isAlter, midi, naturalSemitones, stepAt, stepIndex } from './pitch'

/**
 * Interval with spelling: a number of diatonic steps plus a number of semitones.
 * `A1` (C → C♯) and `m2` (C → D♭) both span one semitone but spell differently — this is what
 * keeps the spelling through transposition. Directed: negative values go down.
 */
export interface Interval {
  /** Diatonic steps: 0 unison, 2 third, 7 octave. */
  readonly degrees: number
  readonly semitones: number
}

/** Perfect simple intervals by degree (unison, fourth, fifth); the rest are major/minor. */
const PERFECT = new Set([0, 3, 4])

const NOTATION = /^(-?)(\d+)(P|M|m|A|AA|d|dd)$/

/**
 * Reads the notation used in chord tables: `"1P"`, `"3m"`, `"5d"`, `"9M"`, `"11A"`, `"-3m"`.
 * Throws on a malformed name: the notation appears only in our own data and tests.
 */
export function interval(name: string): Interval {
  const match = NOTATION.exec(name)
  if (!match) throw new Error(`Bad interval notation: "${name}"`)
  const [, sign, num, quality] = match as unknown as [string, string, string, string]
  const number = Number(num)
  if (number < 1) throw new Error(`Bad interval number: "${name}"`)
  const degrees = number - 1
  const simple = degrees % 7
  const octaves = Math.floor(degrees / 7)
  const base = naturalSemitones(stepAt(simple)) + 12 * octaves
  const perfect = PERFECT.has(simple)
  const offset = qualityOffset(quality, perfect)
  if (offset === undefined) throw new Error(`Quality "${quality}" impossible for ${number}`)
  const result = { degrees, semitones: base + offset }
  return sign === '-' ? negate(result) : result
}

function qualityOffset(quality: string, perfect: boolean): number | undefined {
  if (perfect) {
    return { P: 0, A: 1, AA: 2, d: -1, dd: -2 }[quality]
  }
  return { M: 0, m: -1, A: 1, AA: 2, d: -2, dd: -3 }[quality]
}

export const UNISON: Interval = { degrees: 0, semitones: 0 }

export function negate(iv: Interval): Interval {
  return { degrees: -iv.degrees || 0, semitones: -iv.semitones || 0 }
}

export function addIntervals(a: Interval, b: Interval): Interval {
  return { degrees: a.degrees + b.degrees, semitones: a.semitones + b.semitones }
}

export function sameInterval(a: Interval, b: Interval): boolean {
  return a.degrees === b.degrees && a.semitones === b.semitones
}

/** Interval from `a` up (or down) to `b`, spelling included. */
export function between(a: Pitch, b: Pitch): Interval {
  return {
    degrees: stepIndex(b.step) + 7 * b.octave - (stepIndex(a.step) + 7 * a.octave),
    semitones: midi(b) - midi(a),
  }
}

/**
 * Transposes a pitch keeping the spelling: `D♯4 + m2 = E4`, `E♭4 + A1 = E4`, `C4 + A1 = C♯4`.
 * Throws a RangeError when the result would need a triple accidental (e.g. `B♯♯ + A1`): use
 * `respell` first. Such pitches appear only from chains of transpositions, never in real notation.
 */
export function transposePitch(pitch: Pitch, iv: Interval): Pitch {
  const position = stepIndex(pitch.step) + 7 * pitch.octave + iv.degrees
  const octave = Math.floor(position / 7)
  const step = stepAt(position)
  const target = midi(pitch) + iv.semitones
  const alter = target - (12 * (octave + 1) + naturalSemitones(step))
  if (!isAlter(alter)) {
    throw new RangeError(`Transposition needs a triple accidental: alter ${alter} on ${step}`)
  }
  return { step, alter, octave }
}

/** Same as `transposePitch`, for a pitch class (the octave is irrelevant to the spelling). */
export function transposePitchClass(pc: PitchClass, iv: Interval): PitchClass {
  const { step, alter } = transposePitch({ ...pc, octave: 4 }, iv)
  return { step, alter }
}

/**
 * Removes a double accidental: `F𝄪 → G`, `B𝄫 → A`, `E𝄪 → F♯`. Single accidentals stay as written
 * (`C♭`, `E♯` are legitimate spellings in their keys).
 */
export function respell(pc: PitchClass): PitchClass {
  if (Math.abs(pc.alter) < 2) return pc
  const direction = pc.alter > 0 ? 1 : -1
  return transposePitchClass(pc, { degrees: direction, semitones: 0 })
}
