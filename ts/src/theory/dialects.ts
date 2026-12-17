import type { PitchClass, Step } from './pitch'

/**
 * How a chord symbol is WRITTEN: note letters and accidentals. A dialect is a
 * value passed to every parse and print — there is no default, because a silently wrong dialect
 * gives a wrong chord: `B` is B♮ to an English reader and B♭ to a German one.
 *
 * The format writes `INTL`; other dialects (H notation, solfège) belong to a reader that shows chords
 * to people, and words ("A minor" in a language) are another axis again.
 */
export interface Dialect {
  readonly id: string
  /** Note names → step. Accidentals may follow them. */
  readonly notes: Readonly<Record<string, Step>>
  /** Whole-token spellings that take no further accidentals (`B` = B♭ in the H dialect). */
  readonly specials: Readonly<Record<string, PitchClass>>
  /** Solfège syllables are read in any case: `LAm`, `Lam`, `lam`. */
  readonly caseInsensitiveNotes: boolean
  /** Printing: step → name; `flatNames` overrides the name when the step carries flats. */
  readonly print: {
    readonly notes: Readonly<Record<Step, string>>
    readonly flatNames: Readonly<Partial<Record<Step, string>>>
  }
}

/** Letters name themselves: usable both for reading (name → step) and printing (step → name). */
export const LETTERS: Readonly<Record<Step, Step>> = {
  C: 'C',
  D: 'D',
  E: 'E',
  F: 'F',
  G: 'G',
  A: 'A',
  B: 'B',
}

/** International letters: `C … B`, `#`/`♯`, `b`/`♭`. Content, ids and tests use it. */
export const INTL: Dialect = {
  id: 'intl',
  notes: LETTERS,
  specials: {},
  caseInsensitiveNotes: false,
  print: { notes: LETTERS, flatNames: {} },
}
