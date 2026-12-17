import type { Ticks } from '../time/ticks'
import type { Span } from './span'
import { spotAt } from './span'
import type { SongTimeline } from './timeline'
import { playedBarAt, songTimeline } from './timeline'
import type { SongDoc, SongRef } from './types'

/**
 * Where a fragment came from: every section of a slice records its `origin` — the
 * source song revision, the section, its occurrence in the source form and the bar (and pass) it
 * starts at. A section of a fragment is a run of the source's PLAY order, so its k-th played bar is
 * the source's k-th from that start; a cut repeat is unrolled, so the written bars of the fragment
 * map back only through the source's own repeats — the source is needed, and is asked for by `ref`
 * (the page has the song it cut from; a missing or changed song gives `undefined`).
 */

/** Finds a source song by its revision; `undefined` — not available. */
export type SongSource = (ref: SongRef) => SongDoc | undefined

/** A played bar of a source song. */
export interface SongPlace extends SongRef {
  readonly section: string
  /** Occurrence of the section in the source form, from 1. */
  readonly occurrence: number
  /** The source form entry (from 0), written bar and pass: a `Spot` of the source. */
  readonly at: number
  readonly bar: number
  readonly pass: number
}

interface Mapped {
  readonly place: SongPlace
  readonly ref: SongRef
  /** The played bar in the source timeline. */
  readonly index: number
  readonly source: SongTimeline
}

function mapper(fragment: SongDoc, t: SongTimeline, source: SongSource) {
  // One lookup per song revision — song, arrangement and rev, the whole ref: a source may build a
  // new `SongDoc` on every call.
  const timelines = new Map<string, SongTimeline | undefined>()
  return (i: number): Mapped | undefined => {
    const b = t.bars[i]!
    const o = fragment.sections[b.section]!.origin
    if (!o) return undefined
    const key = JSON.stringify([o.song, o.arrangement ?? null, o.rev])
    if (!timelines.has(key)) {
      const doc = source(o)
      timelines.set(key, doc && songTimeline(doc))
    }
    const st = timelines.get(key)
    if (!st) return undefined
    const entry = st.sections.find(
      (s) => s.sectionId === o.section && s.occurrence === o.occurrence,
    )
    if (!entry) return undefined
    let start = -1
    for (let x = entry.first; x <= entry.last && start < 0; x++)
      if (st.bars[x]!.bar === o.bar && st.bars[x]!.pass === (o.pass ?? 1)) start = x
    const index = start + (i - t.sections[b.form]!.first)
    if (start < 0 || index > entry.last) return undefined
    const sb = st.bars[index]!
    const ref: SongRef = {
      song: o.song,
      ...(o.arrangement === undefined ? {} : { arrangement: o.arrangement }),
      rev: o.rev,
    }
    return {
      place: {
        ...ref,
        section: o.section,
        occurrence: o.occurrence,
        at: entry.form,
        bar: sb.bar,
        pass: sb.pass,
      },
      ref,
      index,
      source: st,
    }
  }
}

/** The source bar the fragment plays at performance tick `tick` (the fragment's cursor → the song's). */
export function originOf(
  fragment: SongDoc,
  tick: Ticks,
  source: SongSource,
  timeline: SongTimeline = songTimeline(fragment),
): SongPlace | undefined {
  if (timeline.bars.length === 0) return undefined
  return mapper(fragment, timeline, source)(playedBarAt(timeline, tick))?.place
}

const sameRef = (a: SongRef, b: SongRef) =>
  a.song === b.song && a.arrangement === b.arrangement && a.rev === b.rev

/** One run of a fragment that is one run of a source song's play order. */
export interface OriginSpan {
  readonly ref: SongRef
  readonly span: Span
}

/**
 * The source spans a fragment plays, in its order (the journal's key): a slice gives one, a
 * concatenation one per contiguous piece. `undefined` when a bar has no reachable origin.
 */
export function spanOfOrigin(fragment: SongDoc, source: SongSource): OriginSpan[] | undefined {
  const t = songTimeline(fragment)
  const map = mapper(fragment, t, source)
  const runs: { m: Mapped; end: number }[] = []
  for (let i = 0; i < t.bars.length; i++) {
    const m = map(i)
    if (!m) return undefined
    const last = runs.at(-1)
    if (last && sameRef(last.m.ref, m.ref) && last.end === m.index) last.end++
    else runs.push({ m, end: m.index + 1 })
  }
  return runs.map(({ m, end }) => ({
    ref: m.ref,
    span: { from: spotAt(m.source, m.index), to: spotAt(m.source, end) },
  }))
}
