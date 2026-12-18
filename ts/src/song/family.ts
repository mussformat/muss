import type { SongIssueArgs, SongIssueCode } from './codes'
import type { SongBeat, SongTrack } from './types'

/**
 * The seam of instrument families. The bar is common to every
 * family — frame, durations, tuplets, rests, chords, voices and their labels, `( )` groups, `{ }`
 * effects — and only the ATOM (how one note is written) and its techniques belong to the family:
 * `2.1` on a neck, `F#4` on keys, `sn` in a kit. A family module reads and prints its atoms; the
 * common reader finds where an atom starts and ends.
 *
 * A family the reader has no module for is OPAQUE: its atoms and techniques are kept as text, the
 * bar lengths, repeats and the skeleton are still checked, print is the identity.
 */

/** `{ key n … }` as lexed by the common reader: a name (`b`, `x-acme-glide`) and its numbers. */
export interface RawEffect {
  readonly key: string
  readonly args: readonly number[]
  /** UTF-16 indices in the bar line. */
  readonly at: number
  readonly end: number
}

/** One atom as found by the common reader: `text.slice(at, end)`, then its `{…}` effects. */
export interface AtomScan {
  /** The whole bar line. */
  readonly text: string
  readonly at: number
  readonly end: number
  readonly effects: readonly RawEffect[]
  /** Index after the atom and its `{…}`. */
  readonly after: number
}

/** Issues a family reports: `fail` stops the line (an error), `warn` goes on. */
export interface FamilyIssues {
  fail(code: SongIssueCode, start: number, end?: number, args?: SongIssueArgs, hint?: string): never
  warn(code: SongIssueCode, start: number, end: number, args?: SongIssueArgs, hint?: string): void
}

/**
 * The strength of a note, for every family: `acc` — an accent; `vel N` —
 * the exact strength, 1–127 as MIDI velocity (converters write it; it wins over the dynamic).
 */
export interface NoteStrength {
  readonly accent?: true
  readonly velocity?: number
}

export const STRENGTH_KEYS: ReadonlySet<string> = new Set(['acc', 'vel'])

export function readStrength(f: RawEffect, io: FamilyIssues): NoteStrength {
  const n = f.args[0]
  if (f.key === 'acc') {
    if (f.args.length > 0) io.fail('bad-effect', f.at, f.end, { effect: f.key })
    return { accent: true }
  }
  if (f.args.length !== 1 || n === undefined || !Number.isInteger(n) || n < 1 || n > 127)
    io.fail('bad-effect', f.at, f.end, { effect: f.key }, 'vel 96')
  return { velocity: n }
}

export const printStrength = (n: NoteStrength): string[] => [
  ...(n.accent ? ['acc'] : []),
  ...(n.velocity === undefined ? [] : [`vel ${n.velocity}`]),
]

/** The beat without its duration: what a family builds from notes and beat techniques. */
export type BeatBody<N> = Omit<SongBeat<N>, 'dur'>

export interface SongFamily<N, T> {
  /** The `family:` name of the track. */
  readonly id: string
  /** What the atoms need from the track (`fretted`: the number of strings). */
  facts(track: SongTrack): T
  /** Track keys of the family besides `family`, `instrument`, `voices`; others are warned. */
  readonly trackKeys: readonly string[]
  /** Track keys the family cannot do without (`keyboard`: `voices`). */
  readonly requiredTrackKeys?: readonly string[]
  /** The voice labels `voices:` may use (`keyboard`: the hands); absent — any slug. */
  readonly voiceLabels?: readonly string[]
  /** May a note (not `(` and not the rest `r`) start at `text[at]`? */
  startsNote(text: string, at: number): boolean
  /** Reads one atom with its effects; returns the note and the beat techniques written on it. */
  note(scan: AtomScan, track: T, io: FamilyIssues): { note: N; beatEffects: readonly RawEffect[] }
  /** Is `key` a technique of the beat (goes after `)` of a group)? */
  isBeatEffect(key: string): boolean
  /** Builds the beat: orders and checks its notes, reads the beat techniques. */
  beat(
    notes: N[],
    effects: readonly RawEffect[],
    span: readonly [number, number],
    track: T,
    io: FamilyIssues,
  ): BeatBody<N>
  printNote(note: N, track: T, beatEffects: readonly string[]): string
  /**
   * A tie (`t`, one rule for every family: a tied note is no new onset) continues `prev` — a note of
   * the previous beat of its voice — when it is the same key, string and fret, pitch… Absent: ties
   * are not checked (an opaque family).
   */
  continues?(note: N, prev: N): boolean
  /** How a note is named in an issue (`fretted`: `string`, `fret`; `keyboard`: `pitch`). */
  noteArgs?(note: N, track: SongTrack): SongIssueArgs
  /** Beat techniques in canonical order, as written in `{ }`. */
  printBeatEffects(beat: SongBeat<N>): string[]
}

/** A note of an opaque family: the atom and its techniques, as written. */
export interface OpaqueNote {
  readonly atom: string
  readonly effects?: readonly string[]
}

/** Characters that never belong to an atom (`muss.ebnf`, atom-char; `=`). */
const NOT_ATOM = new Set([' ', '\t', '(', ')', '[', ']', '{', '}', '|', '&', ':', '='])

/** End of the atom that starts at `at` (exclusive): the first character that cannot be in an atom. */
export function atomEnd(text: string, at: number): number {
  let k = at
  while (k < text.length && !NOT_ATOM.has(text[k]!)) k++
  return k
}

function effectText(e: RawEffect): string {
  return [e.key, ...e.args].join(' ')
}

/** The reader of a family without a module: everything is kept as text. */
export function opaqueFamily(id: string): SongFamily<OpaqueNote, unknown> {
  return {
    id,
    facts: () => undefined,
    trackKeys: [],
    startsNote(text, at) {
      const end = atomEnd(text, at)
      return end > at && text[end] !== '=' && text[end] !== ':' && text[at] !== '#'
    },
    note(scan) {
      const effects = scan.effects.map(effectText)
      return {
        note: { atom: scan.text.slice(scan.at, scan.end), ...(effects.length ? { effects } : {}) },
        beatEffects: [],
      }
    },
    isBeatEffect: () => true,
    beat(notes, effects) {
      const fx = effects.map(effectText)
      return { notes, ...(fx.length ? { effects: fx } : {}) }
    },
    // An opaque reader cannot tell a note's techniques from the beat's: a single note with beat
    // techniques prints as a group of one, `(sn){roll}` (in the note's braces they would read back
    // as the note's).
    printNote(note, _track, beatEffects) {
      const atom = note.atom + (note.effects?.length ? `{${note.effects.join(' ')}}` : '')
      return beatEffects.length ? `(${atom}){${beatEffects.join(' ')}}` : atom
    },
    printBeatEffects: (beat) => [...(beat.effects ?? [])],
  }
}
