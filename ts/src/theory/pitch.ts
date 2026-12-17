/**
 * Pitch with spelling: `D♯` and `E♭` are different written pitches that sound the
 * same. The MIDI number is derived, never stored.
 */

export type Step = 'C' | 'D' | 'E' | 'F' | 'G' | 'A' | 'B'

/** Accidentals: −2 double flat … +2 double sharp. Wider values appear nowhere in real notation. */
export type Alter = -2 | -1 | 0 | 1 | 2

/** A pitch without octave: what a chord root or a key tonic is. */
export interface PitchClass {
  readonly step: Step
  readonly alter: Alter
}

export interface Pitch extends PitchClass {
  /** Scientific octave: C4 is middle C, A4 = 440 Hz by default. */
  readonly octave: number
}

export const STEPS: readonly Step[] = ['C', 'D', 'E', 'F', 'G', 'A', 'B']

/** Semitones of the natural steps above C. */
const NATURAL_SEMITONES: Readonly<Record<Step, number>> = {
  C: 0,
  D: 2,
  E: 4,
  F: 5,
  G: 7,
  A: 9,
  B: 11,
}

export function isAlter(value: number): value is Alter {
  return Number.isInteger(value) && value >= -2 && value <= 2
}

/** Position of the step in `C D E F G A B`, 0…6. */
export function stepIndex(step: Step): number {
  return STEPS.indexOf(step)
}

/** The step at a diatonic position; any integer, wraps around. */
export function stepAt(index: number): Step {
  return STEPS[mod(index, 7)] as Step
}

export function naturalSemitones(step: Step): number {
  return NATURAL_SEMITONES[step]
}

/** Sounding class 0…11 (C = 0): `D♯` and `E♭` both give 3. */
export function chroma(pc: PitchClass): number {
  return mod(NATURAL_SEMITONES[pc.step] + pc.alter, 12)
}

/** MIDI number: C4 = 60, A4 = 69. `B♯3` gives 60, `C♭4` gives 59. */
export function midi(pitch: Pitch): number {
  return 12 * (pitch.octave + 1) + NATURAL_SEMITONES[pitch.step] + pitch.alter
}

/** Written equality of pitch classes: `D♯ ≠ E♭`. */
export function samePitchClass(a: PitchClass, b: PitchClass): boolean {
  return a.step === b.step && a.alter === b.alter
}

/** Written equality: same step, accidental and octave. */
export function sameWritten(a: Pitch, b: Pitch): boolean {
  return samePitchClass(a, b) && a.octave === b.octave
}

/** Sounding equality: same key on a piano (`D♯4 = E♭4`). */
export function sameSounding(a: Pitch, b: Pitch): boolean {
  return midi(a) === midi(b)
}

export function pitchClassOf(pitch: Pitch): PitchClass {
  return { step: pitch.step, alter: pitch.alter }
}

/** Default spelling of a sounding class when nothing else decides: naturals and sharps. */
export function sharpSpelling(chromaValue: number): PitchClass {
  const c = mod(chromaValue, 12)
  for (const step of STEPS) {
    if (NATURAL_SEMITONES[step] === c) return { step, alter: 0 }
  }
  const step = STEPS.find((s) => NATURAL_SEMITONES[s] === c - 1) as Step
  return { step, alter: 1 }
}

export function mod(value: number, base: number): number {
  return ((value % base) + base) % base
}
