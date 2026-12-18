import type { Pitch } from './theory/pitch'
import { midi } from './theory/pitch'
import { INSTRUMENT_TABLE } from './instruments-table'

/**
 * The instrument registry (non-normative): instrument ids for the track key `instrument:` and their
 * facts — the strings, frets and named tunings of fretted instruments, the range of keyboards. The
 * data is `spec/instruments.json` (its shape: `spec/instruments.schema.json`), built into the
 * package.
 *
 * Readers do not use it: they do not resolve instrument ids, except the range of `piano-88`
 * (specification §6.2). Tools use it to pick, describe and set up an instrument.
 */

/** A named tuning of a fretted instrument. */
export interface Tuning {
  /** The tuning's id within its instrument: `standard`, `drop-d`, `dadgad`. */
  readonly id: string
  /** Its name in English. */
  readonly name: string
  /** The open strings from the bass string up: the value of the track key `tuning:`. */
  readonly pitches: readonly Pitch[]
}

/** An instrument of the registry. */
export interface Instrument {
  /** The id the track key `instrument:` writes: `guitar-6-std`, `piano-88`. */
  readonly id: string
  /** The family of its tracks: `fretted`, `keyboard`. */
  readonly family: string
  /** Its name in English. */
  readonly name: string
  /** Fretted: the number of strings. */
  readonly strings?: number
  /** Fretted: the number of frets. */
  readonly frets?: number
  /** Fretted: the named tunings, the default first. */
  readonly tunings?: readonly Tuning[]
  /** Keyboard: the lowest and the highest key. */
  readonly range?: readonly [low: Pitch, high: Pitch]
}

/** Every instrument of the registry, in the order of `spec/instruments.json`. */
export function instruments(): readonly Instrument[] {
  return INSTRUMENT_TABLE
}

/** The instrument `id` of the registry: `instrument('bass-4-std')`. */
export function instrument(id: string): Instrument | undefined {
  return INSTRUMENT_TABLE.find((i) => i.id === id)
}

/** The tuning `id` of `instrument`, or its default (the first) without `id`. */
export function tuningOf(instrument: Instrument, id?: string): Tuning | undefined {
  return id === undefined ? instrument.tunings?.[0] : instrument.tunings?.find((t) => t.id === id)
}

/** The range of a keyboard as MIDI numbers, lowest and highest: `piano-88` is 21…108. */
export function midiRange(instrument: Instrument): readonly [number, number] | undefined {
  return instrument.range && [midi(instrument.range[0]), midi(instrument.range[1])]
}
