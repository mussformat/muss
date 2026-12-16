import { perform } from '../music/perform'
import { songTimeline } from './timeline'
import type { SongNote } from './to-music'
import { chartMusic, tabMusic } from './to-music'
import type { SongDoc } from './types'

/**
 * What a song means, as comparable data (not a spec: no tests here) — the `≡` of the algebra laws
 *: the played bars (ticks, meter, tempo, swing), the notes (ticks, string, fret, voice and
 * everything written on them but where they are written), for a chart the strokes and the chord in
 * effect over time. Optionally a window of played bars `[from, to)`, shifted to 0.
 *
 * `ties`: `'window'` keeps a tie only when its origin sounds inside the window (what a cut does);
 * `'ignore'` drops every tie flag (the cut law compares across the cut point).
 */
export interface Meaning {
  readonly ticks: number
  readonly bars: readonly (readonly (number | string)[])[]
  readonly notes: readonly string[]
  readonly strokes: readonly string[]
  readonly chords: readonly string[]
}

export interface MeaningOptions {
  readonly from?: number
  readonly to?: number
  readonly ties?: 'window' | 'ignore'
}

export function meaning(doc: SongDoc, o: MeaningOptions = {}): Meaning {
  const t = songTimeline(doc)
  const from = o.from ?? 0
  const to = o.to ?? t.bars.length
  const t0 = t.bars[from]?.start ?? t.ticks
  const t1 = t.bars[to]?.start ?? t.ticks
  const inside = (tick: number) => tick >= t0 && tick < t1
  const bars = t.bars.slice(from, to).map((b) => [
    b.start - t0,
    b.dur,
    b.meter.num,
    b.meter.den,
    b.tempo,
    b.swing ?? 0.5,
    // What a bar means includes its key, dynamic and hairpin (by the positional rule).
    b.key ? `${b.key.tonic.step}${b.key.tonic.alter} ${b.key.mode}` : '-',
    b.dyn,
    b.hairpin,
  ])
  let notes: string[] = []
  let strokes: string[] = []
  let chords: string[] = []
  if (doc.notation === 'notes') {
    const events = perform(tabMusic(doc, t)).events.filter((e) => inside(e.tick))
    notes = events
      .map((e) => {
        const v: { -readonly [K in keyof SongNote]?: SongNote[K] } = { ...e.value }
        delete v.at
        delete v.tie
        const tied =
          e.value.tie &&
          o.ties !== 'ignore' &&
          events.some(
            (p) =>
              p.value.voice === v.voice &&
              p.value.string === v.string &&
              p.value.fret === v.fret &&
              p.tick + p.dur === e.tick,
          )
        return JSON.stringify([e.tick - t0, e.dur, { ...v, ...(tied ? { tie: true } : {}) }])
      })
      .sort()
  } else {
    const m = chartMusic(doc, t)
    strokes = perform(m.strokes)
      .events.filter((e) => inside(e.tick))
      .map((e) => JSON.stringify([e.tick - t0, e.dur, e.value]))
    const spans: { start: number; end: number; chord: string }[] = []
    for (const e of perform(m.chords).events) {
      const start = Math.max(e.tick, t0)
      const end = Math.min(e.tick + e.dur, t1)
      if (start >= end) continue
      const chord = JSON.stringify(e.value.chord)
      const last = spans.at(-1)
      if (last && last.chord === chord && last.end === start) last.end = end
      else spans.push({ start, end, chord })
    }
    chords = spans.map((s) => `${s.start - t0}-${s.end - t0} ${s.chord}`)
  }
  return { ticks: t1 - t0, bars, notes, strokes, chords }
}
