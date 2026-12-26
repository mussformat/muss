import type { Chord } from './chord'
import { isSpellable } from './chord'
import type { ChordTypeId } from './chord-types'
import type { Interval } from './interval'
import { interval, respell, transposePitchClass } from './interval'
import type { Key } from './key'
import type { PitchClass } from './pitch'

/**
 * Roman numerals (specification, Appendix E, non-normative): a chord by its place in a key — `I`, `vi`,
 * `V7`, `bVII`, `ii7`, `vii°`, `Imaj7`, `iiø7`.
 *
 * The root is the degree of the NATURAL scale of the key's mode (major; natural minor), moved by the
 * accidental; the quality comes from the case and the suffix. So `V` in A minor is `E` and `VII` is
 * `G`: `i VII VI V` and `i iv V i` need no harmonic minor. The spelling follows from spelled
 * intervals: `bVII` in G is `F`, not `E♯`.
 */

/** A degree of the scale. */
export type Degree = 1 | 2 | 3 | 4 | 5 | 6 | 7

/** A numeral as data. */
export interface Numeral {
  readonly degree: Degree
  /** Chromatic shift of the root: `bVII` is −1. */
  readonly alter: -1 | 0 | 1
  readonly type: ChordTypeId
}

export type NumeralErrorCode = 'empty' | 'unknown-degree' | 'unknown-suffix'

/** A failure as data: offset and length of the offending part in the trimmed input, in code points. */
export interface NumeralError {
  readonly code: NumeralErrorCode
  readonly offset: number
  readonly length: number
}

export type NumeralResult =
  | { readonly ok: true; readonly value: Numeral }
  | { readonly ok: false; readonly error: NumeralError }

/**
 * Suffix → chord type for an upper-case and a lower-case numeral. The first spelling of a row is the
 * printed one; every type appears once, so printing is unambiguous.
 */
interface SuffixRow {
  readonly suffixes: readonly string[]
  readonly upper?: ChordTypeId
  readonly lower?: ChordTypeId
}

const SUFFIXES: readonly SuffixRow[] = [
  { suffixes: [''], upper: 'maj', lower: 'm' },
  { suffixes: ['5'], upper: '5' },
  { suffixes: ['+'], upper: 'aug' },
  { suffixes: ['°', 'o'], lower: 'dim' },
  { suffixes: ['°7', 'o7'], lower: 'dim7' },
  { suffixes: ['ø7', 'ø'], lower: 'm7b5' },
  { suffixes: ['6'], upper: '6', lower: 'm6' },
  { suffixes: ['7'], upper: '7', lower: 'm7' },
  { suffixes: ['maj7'], upper: 'maj7', lower: 'mmaj7' },
  { suffixes: ['9'], upper: '9', lower: 'm9' },
  { suffixes: ['maj9'], upper: 'maj9', lower: 'mmaj9' },
  { suffixes: ['11'], upper: '11', lower: 'm11' },
  { suffixes: ['13'], upper: '13' },
  { suffixes: ['add9'], upper: 'add9', lower: 'madd9' },
  { suffixes: ['sus2'], upper: 'sus2' },
  { suffixes: ['sus4'], upper: 'sus4' },
  { suffixes: ['7sus4'], upper: '7sus4' },
]

const ROMANS = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII'] as const

/** Longest roman first, so `VII` is not read as `V` + `II`. */
const ROMAN_BY_LENGTH = ROMANS.map((r, i) => ({ text: r, degree: (i + 1) as Degree })).sort(
  (a, b) => b.text.length - a.text.length,
)

const ACCIDENTALS: Readonly<Record<string, -1 | 1>> = { b: -1, '♭': -1, '#': 1, '♯': 1 }

/** Reads a numeral; whitespace around it is trimmed. */
export function parseNumeral(input: string): NumeralResult {
  const text = input.trim()
  if (text === '') return fail('empty', 0, 0)
  const alter = ACCIDENTALS[text[0]!] ?? 0
  const start = alter === 0 ? 0 : 1
  const rest = text.slice(start)
  const match = ROMAN_BY_LENGTH.find(
    ({ text: roman }) => rest.startsWith(roman) || rest.startsWith(roman.toLowerCase()),
  )
  if (!match) return fail('unknown-degree', start, Math.max(1, codePoints(rest)))
  const written = rest.slice(0, match.text.length)
  // Mixed case (`Vi`, `vI`) is neither: the case is the quality.
  const upper = written === match.text
  const next = rest[match.text.length]
  if (
    (!upper && written !== match.text.toLowerCase()) ||
    (next !== undefined && 'IViv'.includes(next))
  ) {
    return fail(
      'unknown-degree',
      start,
      written.length + (next !== undefined && 'IViv'.includes(next) ? 1 : 0),
    )
  }
  const suffix = rest.slice(match.text.length)
  const row = SUFFIXES.find((r) => r.suffixes.includes(suffix))
  const type = row && (upper ? row.upper : row.lower)
  if (!type) return fail('unknown-suffix', start + written.length, codePoints(suffix))
  return { ok: true, value: { degree: match.degree, alter, type } }
}

/** The canonical spelling: `b` for a flat, `#` for a sharp, `°` and `ø7`. */
export function printNumeral(n: Numeral): string {
  const row = SUFFIXES.find((r) => r.upper === n.type || r.lower === n.type)
  if (!row) throw new RangeError(`No roman numeral for chord type ${n.type}`)
  const roman = ROMANS[n.degree - 1]!
  const accidental = n.alter === -1 ? 'b' : n.alter === 1 ? '#' : ''
  return accidental + (row.upper === n.type ? roman : roman.toLowerCase()) + row.suffixes[0]!
}

/** Whether a chord type has a numeral. */
export function hasNumeral(type: ChordTypeId): boolean {
  return SUFFIXES.some((r) => r.upper === type || r.lower === type)
}

const SCALES: Readonly<Record<Key['mode'], readonly Interval[]>> = {
  major: ['1P', '2M', '3M', '4P', '5P', '6M', '7M'].map(interval),
  minor: ['1P', '2M', '3m', '4P', '5P', '6m', '7m'].map(interval),
}

/** The degree of the key's natural scale: `scaleDegree(A minor, 7)` is `G`. */
export function scaleDegree(key: Key, degree: Degree): PitchClass {
  return transposePitchClass(key.tonic, SCALES[key.mode][degree - 1]!)
}

/**
 * The chord of a numeral in a key: `V7` in E♭ minor is `B♭7`, `bVII` in G is `F`. A root that needs
 * a double accidental is respelled (`bIII` in B♭ minor is D♭♭ → C); a chord whose tones would not
 * fit the model takes the natural name of its root (`C♭dim7` → `Bdim7`).
 */
export function chordOfNumeral(key: Key, n: Numeral): Chord {
  const shift: Interval = { degrees: 0, semitones: n.alter }
  const natural = scaleDegree(key, n.degree)
  // The 6th of D♭ minor is B♭♭: a flat on it fits the model only from its simple name, A.
  const degree = Math.abs(natural.alter + n.alter) > 2 ? respell(natural) : natural
  const written = transposePitchClass(degree, shift)
  const respelled = respell(written)
  for (const root of [written, respelled, enharmonicNatural(respelled)]) {
    if (!root || Math.abs(root.alter) > 1) continue
    const chord: Chord = { root, type: n.type }
    if (isSpellable(chord)) return chord
  }
  throw new RangeError(`No spelling for ${printNumeral(n)} in this key`)
}

/** `E♯ → F`, `C♭ → B`; otherwise undefined. */
function enharmonicNatural(pc: PitchClass): PitchClass | undefined {
  if (pc.alter === 0) return undefined
  const other = transposePitchClass(pc, { degrees: pc.alter > 0 ? 1 : -1, semitones: 0 })
  return other.alter === 0 ? other : undefined
}

function fail(code: NumeralErrorCode, offset: number, length: number): NumeralResult {
  return { ok: false, error: { code, offset, length } }
}

const codePoints = (text: string): number => [...text].length
