/**
 * Musical time in integer ticks. PPQ 960 = 2⁶·3·5: triplets and quintuplets
 * of every common value are whole numbers. Seconds come later, from the tempo map.
 */
export type Ticks = number

/** Ticks per quarter note. */
export const PPQ = 960

export const WHOLE: Ticks = 4 * PPQ
export const HALF: Ticks = 2 * PPQ
export const QUARTER: Ticks = PPQ
export const EIGHTH: Ticks = PPQ / 2
export const SIXTEENTH: Ticks = PPQ / 4

/** `n` notes in the time of `inTimeOf` such notes: `tuplet(EIGHTH, 3, 2)` is an eighth triplet. */
export function tuplet(value: Ticks, n: number, inTimeOf: number): Ticks {
  const ticks = (value * inTimeOf) / n
  if (!Number.isInteger(ticks))
    throw new RangeError(`${n}:${inTimeOf} of ${value} ticks is not whole`)
  return ticks
}

/** A dotted value: one and a half. */
export function dotted(value: Ticks): Ticks {
  return tuplet(value, 2, 3)
}
