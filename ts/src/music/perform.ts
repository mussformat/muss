import type { Interval } from '../theory/interval'
import { addIntervals, UNISON } from '../theory/interval'
import type { Ticks } from '../time/ticks'
import type { Music } from './music'

/**
 * A flat event: what sound, the loop region and annotation layers work on.
 * `id` is stable for the same tree: a path of child indices and repeat passes (`1.0*2.3`), so
 * annotations keyed by id survive a re-perform.
 */
export interface MusicEvent<T> {
  readonly id: string
  readonly tick: Ticks
  readonly dur: Ticks
  readonly value: T
}

/** A marked section and the ticks it spans, `[start, end)`. */
export interface Section {
  readonly sectionId: string
  readonly start: Ticks
  readonly end: Ticks
}

export interface Performance<T> {
  /** Sorted by tick; at the same tick in tree order (voice 2 before voice 10). */
  readonly events: readonly MusicEvent<T>[]
  readonly sections: readonly Section[]
}

/** How to transpose a note's content; needed only if the tree has transpose nodes. */
export type Transposer<T> = (value: T, interval: Interval) => T

export interface PerformOptions<T> {
  readonly transpose?: Transposer<T>
}

export function perform<T>(music: Music<T>, options: PerformOptions<T> = {}): Performance<T> {
  const events: MusicEvent<T>[] = []
  const sections: Section[] = []
  walk(music, 0, UNISON, '', { events, sections, transpose: options.transpose })
  // Stable sort: equal ticks keep the depth-first order of the tree, not the text order of ids.
  events.sort((a, b) => a.tick - b.tick)
  // Stable sort by start; at the same start the pre-order keeps the enclosing section first.
  sections.sort((a, b) => a.start - b.start)
  return { events, sections }
}

interface Sink<T> {
  readonly events: MusicEvent<T>[]
  readonly sections: Section[]
  readonly transpose: Transposer<T> | undefined
}

/** Returns the end tick of the node. */
function walk<T>(music: Music<T>, start: Ticks, iv: Interval, path: string, sink: Sink<T>): Ticks {
  switch (music.kind) {
    case 'note': {
      const value =
        iv.degrees === 0 && iv.semitones === 0 ? music.value : transposeValue(music.value, iv, sink)
      sink.events.push({ id: path || '0', tick: start, dur: music.dur, value })
      return start + music.dur
    }
    case 'rest':
      return start + music.dur
    case 'seq': {
      let tick = start
      music.parts.forEach((part, index) => {
        tick = walk(part, tick, iv, join(path, String(index)), sink)
      })
      return tick
    }
    case 'par': {
      let end = start
      music.parts.forEach((part, index) => {
        end = Math.max(end, walk(part, start, iv, join(path, String(index)), sink))
      })
      return end
    }
    case 'repeat': {
      let tick = start
      for (let pass = 0; pass < music.times; pass++) {
        tick = walk(music.body, tick, iv, `${path}*${pass}`, sink)
      }
      return tick
    }
    case 'modify': {
      if (music.control.kind === 'transpose') {
        return walk(music.body, start, addIntervals(iv, music.control.interval), path, sink)
      }
      // Registered before the body: outer sections precede inner ones (pre-order).
      const index =
        sink.sections.push({ sectionId: music.control.sectionId, start, end: start }) - 1
      const end = walk(music.body, start, iv, path, sink)
      sink.sections[index] = { sectionId: music.control.sectionId, start, end }
      return end
    }
  }
}

function transposeValue<T>(value: T, iv: Interval, sink: Sink<T>): T {
  if (!sink.transpose)
    throw new Error('The music has a transpose node: pass `transpose` to perform')
  return sink.transpose(value, iv)
}

function join(path: string, segment: string): string {
  return path === '' ? segment : `${path}.${segment}`
}
