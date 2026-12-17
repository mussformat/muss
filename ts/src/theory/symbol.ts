import type { Chord } from './chord'
import { isSpellable } from './chord'
import type { ChordTypeId } from './chord-types'
import { asciiSymbol, chordType, normalizeQuality, QUALITY_LOOKUP } from './chord-types'
import type { Dialect } from './dialects'
import type { Alter, PitchClass } from './pitch'

/**
 * Chord symbols: parse and print with an explicit dialect.
 *
 * Parsing is three steps, with no guessing anywhere:
 * 1. the root, read by the dialect (`Cb5` is a C♭ power chord: the root is read greedily);
 * 2. the quality, an EXACT match of one alias after `normalizeQuality` (`CM7 ≠ Cm7`, `C2` fails);
 * 3. the bass, after the last `/` that is followed by a complete note (`6/9/E` → `6/9` over E).
 */

/** `unspellable`: a valid symbol whose tones need a triple accidental (`C♭dim7`). */
export type ParseErrorCode = 'empty' | 'unknown-root' | 'unknown-quality' | 'unspellable'

/** A parse failure as data; the message is the app's job (vue-i18n), not the core's. */
export interface ParseError {
  readonly code: ParseErrorCode
  /** Offset and length of the offending part in the trimmed input, in code points (`C𝄪`: 1, 1). */
  readonly offset: number
  readonly length: number
  /** A dialect that would have read the root (`H7` read as `intl` suggests `h`). */
  readonly hint?: Dialect['id']
}

export type ParseResult<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: ParseError }

const SHARPS = ['#', '♯']
const FLATS = ['b', '♭']

interface NoteMatch {
  readonly pc: PitchClass
  readonly length: number
}

/** Reads a note at `from`: the longest special or note name, then up to two accidentals. */
export function readNote(text: string, from: number, dialect: Dialect): NoteMatch | undefined {
  const rest = text.slice(from)
  const special = longestKey(dialect.specials, rest, false)
  const name = longestKey(dialect.notes, rest, dialect.caseInsensitiveNotes)
  if (special && (!name || special.length >= name.length)) {
    return { pc: dialect.specials[special] as PitchClass, length: special.length }
  }
  if (!name) return undefined
  const step = dialect.notes[dialect.caseInsensitiveNotes ? name.toLowerCase() : name]
  if (step === undefined) return undefined
  // Up to two accidentals of ONE kind: `C##`, `Ebb`; `C#b` stops after `#`.
  let length = name.length
  const first = rest[length]
  const kind =
    first === undefined
      ? undefined
      : SHARPS.includes(first)
        ? SHARPS
        : FLATS.includes(first)
          ? FLATS
          : undefined
  let count = 0
  while (kind && count < 2 && kind.includes(rest[length] ?? '')) {
    count += 1
    length += 1
  }
  const alter = (kind === SHARPS ? count : -count) as Alter
  return { pc: { step, alter: alter === 0 ? 0 : alter }, length }
}

function longestKey(
  table: Readonly<Record<string, unknown>>,
  text: string,
  caseInsensitive: boolean,
): string | undefined {
  let best: string | undefined
  const haystack = caseInsensitive ? text.toLowerCase() : text
  for (const key of Object.keys(table)) {
    if (haystack.startsWith(key) && (!best || key.length > best.length)) best = key
  }
  if (!best) return undefined
  return caseInsensitive ? text.slice(0, best.length) : best
}

/** Reads a whole string as one note, or nothing. */
function readWholeNote(text: string, dialect: Dialect): PitchClass | undefined {
  const match = readNote(text, 0, dialect)
  return match && match.length === text.length ? match.pc : undefined
}

export function parseChord(input: string, dialect: Dialect): ParseResult<Chord> {
  return parseChordExact(input.trim(), dialect)
}

/**
 * `parseChord` without the trim: the text must be the symbol exactly, as in a chord mark, so
 * whitespace around it is an error and the error's offset counts from the start of `text`.
 */
export function parseChordExact(text: string, dialect: Dialect): ParseResult<Chord> {
  if (text === '') return fail('empty', 0, 0)

  const root = readNote(text, 0, dialect)
  if (!root) return fail('unknown-root', 0, 1, rootHint(text, dialect))

  let quality = text.slice(root.length)
  let bass: PitchClass | undefined
  // Each `/` from the right; the first one followed by a whole note is the bass. (Not
  // `lastIndexOf('/', slash - 1)`: at slash 0 that returns 0 again and never ends.)
  for (let slash = quality.length - 1; slash >= 0; slash--) {
    if (quality[slash] !== '/') continue
    const note = readWholeNote(quality.slice(slash + 1), dialect)
    if (note) {
      bass = note
      quality = quality.slice(0, slash)
      break
    }
  }

  const type = QUALITY_LOOKUP.get(normalizeQuality(quality))
  if (type === undefined)
    return fail('unknown-quality', codePoints(text.slice(0, root.length)), codePoints(quality))
  const value: Chord = bass === undefined ? { root: root.pc, type } : { root: root.pc, type, bass }
  if (!isSpellable(value)) return fail('unspellable', 0, codePoints(text))
  return { ok: true, value }
}

/** Which other dialect would read the root: the hint the error message can offer. */
function rootHint(text: string, dialect: Dialect): Dialect['id'] | undefined {
  if (dialect.id !== 'h' && /^H/.test(text)) return 'h'
  if (dialect.id !== 'solfege' && /^(do|re|mi|fa|sol|la|si)/i.test(text)) return 'solfege'
  return undefined
}

/** Code points, not UTF-16 units: every implementation counts the same. */
const codePoints = (s: string) => [...s].length

function fail(code: ParseErrorCode, offset: number, length: number, hint?: Dialect['id']) {
  const error: ParseError =
    hint === undefined ? { code, offset, length } : { code, offset, length, hint }
  return { ok: false as const, error }
}

export interface PrintOptions {
  /** `unicode` prints `F♯m7♭5`; `ascii` prints `F#m7b5` for fonts without ♯/♭. */
  readonly typography?: 'unicode' | 'ascii'
}

export function printNote(pc: PitchClass, dialect: Dialect, options: PrintOptions = {}): string {
  const ascii = options.typography === 'ascii'
  const name =
    pc.alter < 0
      ? (dialect.print.flatNames[pc.step] ?? dialect.print.notes[pc.step])
      : dialect.print.notes[pc.step]
  const sign = pc.alter > 0 ? (ascii ? '#' : '♯') : ascii ? 'b' : '♭'
  return name + sign.repeat(Math.abs(pc.alter))
}

export function printChord(chord: Chord, dialect: Dialect, options: PrintOptions = {}): string {
  const symbol = qualitySymbol(chord.type, options)
  const bass = chord.bass === undefined ? '' : `/${printNote(chord.bass, dialect, options)}`
  return printNote(chord.root, dialect, options) + symbol + bass
}

export function qualitySymbol(type: ChordTypeId, options: PrintOptions = {}): string {
  const { symbol } = chordType(type)
  return options.typography === 'ascii' ? asciiSymbol(symbol) : symbol
}
