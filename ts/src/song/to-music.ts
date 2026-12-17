import type { Music } from '../music/music'
import type { Chord } from '../theory/chord'
import type { ChartMusic } from './families/fretted-music'
import { chartMusic, tabMusic } from './families/fretted-music'
import type { SongTimeline } from './timeline'
import { songTimeline } from './timeline'
import type { SongDoc, TabEffect } from './types'

export type { ChartBar, ChartMusic } from './families/fretted-music'
export { chartBars, chartMusic, tabMusic } from './families/fretted-music'

/**
 * A song as `Music`: form → `mark(sectionId)` → played bars (repeats
 * unrolled by the timeline: voltas have no `Music` node, and the page draws the `SongDoc`, not the
 * tree) → voices → beats. Event ids are tree paths: stable for the same text, good for noise seeds,
 * not for the journal. Pure; the doc passes `checkSong`.
 */

/** Where a note is written: section index, written bar, voice, beat, note of the beat. */
export interface NoteRef {
  readonly section: number
  readonly bar: number
  readonly voice: number
  readonly beat: number
  readonly note: number
}

/** A tab note as music content: the written note, its beat's brush and where it is written. */
export interface SongNote {
  readonly string: number
  readonly fret: number
  /** The voice: its label's place in the track's `voices:`, else its place in the bar. */
  readonly voice: number
  readonly tie?: true
  readonly dead?: true
  readonly ghost?: true
  readonly accent?: true
  readonly velocity?: number
  readonly effects?: readonly TabEffect[]
  readonly brush?: 'down' | 'up'
  readonly at: NoteRef
}

/** Where a chord symbol is written: section index, written bar, index in the bar's `chords`. */
export interface ChordRef {
  readonly section: number
  readonly bar: number
  readonly mark: number
}

/**
 * A chord sounding over a stretch of a bar: the written chord (`null` — N.C.) and the mark it comes
 * from (a chord holds to the next mark, across bar lines; absent only before any mark).
 */
export interface SongChord {
  readonly chord: Chord | null
  readonly at?: ChordRef
}

export type SongMusic =
  | { readonly kind: 'tab'; readonly notes: Music<SongNote> }
  | ({ readonly kind: 'chart' } & ChartMusic)

export function toMusic(doc: SongDoc, timeline: SongTimeline = songTimeline(doc)): SongMusic {
  return doc.notation === 'notes'
    ? { kind: 'tab', notes: tabMusic(doc, timeline) }
    : { kind: 'chart', ...chartMusic(doc, timeline) }
}
