import type { Interval } from '../theory/interval'
import type { Ticks } from '../time/ticks'

/**
 * Music as an algebra: Euterpea by Pareto, polymorphic in the note content —
 * `Music<Pitch>` for melody, `Music<Chord>` for a progression, `Music<Stroke>` for a strumming
 * pattern. Interpretations are separate pure functions (`perform`, `duration`, `map`).
 *
 * `repeat` and `mark` are nodes, not copies: a song shows its verse once.
 */
export type Music<T> =
  | { readonly kind: 'note'; readonly dur: Ticks; readonly value: T }
  | { readonly kind: 'rest'; readonly dur: Ticks }
  | { readonly kind: 'seq'; readonly parts: readonly Music<T>[] }
  | { readonly kind: 'par'; readonly parts: readonly Music<T>[] }
  | { readonly kind: 'repeat'; readonly times: number; readonly body: Music<T> }
  | { readonly kind: 'modify'; readonly control: Control; readonly body: Music<T> }

export type Control =
  | { readonly kind: 'transpose'; readonly interval: Interval }
  | { readonly kind: 'mark'; readonly sectionId: string }

export function note<T>(dur: Ticks, value: T): Music<T> {
  assertDuration(dur)
  return { kind: 'note', dur, value }
}

export function rest<T>(dur: Ticks): Music<T> {
  assertDuration(dur)
  return { kind: 'rest', dur }
}

export function seq<T>(...parts: Music<T>[]): Music<T> {
  return { kind: 'seq', parts }
}

export function par<T>(...parts: Music<T>[]): Music<T> {
  return { kind: 'par', parts }
}

export function repeat<T>(times: number, body: Music<T>): Music<T> {
  if (!Number.isInteger(times) || times < 0) throw new RangeError(`Bad repeat count: ${times}`)
  return { kind: 'repeat', times, body }
}

/** Transposition as a node: applied when performed, so the written tree stays as written. */
export function transpose<T>(interval: Interval, body: Music<T>): Music<T> {
  return { kind: 'modify', control: { kind: 'transpose', interval }, body }
}

/** A named section (verse, chorus): loop regions take their bounds from marks. */
export function mark<T>(sectionId: string, body: Music<T>): Music<T> {
  return { kind: 'modify', control: { kind: 'mark', sectionId }, body }
}

function assertDuration(dur: Ticks): void {
  if (!Number.isInteger(dur) || dur < 0) throw new RangeError(`Bad duration: ${dur} ticks`)
}

/** Total length: `seq` sums, `par` takes the longest, `repeat` multiplies. */
export function duration<T>(music: Music<T>): Ticks {
  switch (music.kind) {
    case 'note':
    case 'rest':
      return music.dur
    case 'seq':
      return music.parts.reduce((sum, part) => sum + duration(part), 0)
    case 'par':
      return music.parts.reduce((longest, part) => Math.max(longest, duration(part)), 0)
    case 'repeat':
      return music.times * duration(music.body)
    case 'modify':
      return duration(music.body)
  }
}

/** Maps note contents; structure, durations and controls stay. */
export function mapMusic<A, B>(music: Music<A>, f: (value: A) => B): Music<B> {
  switch (music.kind) {
    case 'note':
      return { kind: 'note', dur: music.dur, value: f(music.value) }
    case 'rest':
      return { kind: 'rest', dur: music.dur }
    case 'seq':
      return { kind: 'seq', parts: music.parts.map((part) => mapMusic(part, f)) }
    case 'par':
      return { kind: 'par', parts: music.parts.map((part) => mapMusic(part, f)) }
    case 'repeat':
      return { kind: 'repeat', times: music.times, body: mapMusic(music.body, f) }
    case 'modify':
      return { kind: 'modify', control: music.control, body: mapMusic(music.body, f) }
  }
}
