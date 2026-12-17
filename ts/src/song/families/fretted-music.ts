import type { Stroke } from '../../fretted/stroke'
import type { Music } from '../../music/music'
import { note, par, rest, seq } from '../../music/music'
import type { Pattern } from '../../patterns/notation'
import { parsePattern } from '../../patterns/notation'
import type { Meter } from '../../time/meter'
import type { Ticks } from '../../time/ticks'
import { formMusic, voiceOf } from '../form-music'
import type { SongTimeline } from '../timeline'
import type { SongChord, SongNote } from '../to-music'
import type { SongDoc, TabNote, WorkNote } from '../types'

/**
 * A `fretted` song as `Music`: a tab is positions on the strings, a chart
 * is chords and right-hand strokes. The sound (`fretted-sound.ts`) is not imported here: the page
 * draws the music without loading the sound engine.
 */

/** A chart song: chords and right-hand strokes on the same skeleton (`realizeOver` plays them). */
export interface ChartMusic {
  readonly chords: Music<SongChord>
  readonly strokes: Music<Stroke>
}

type Seq<T> = Extract<Music<T>, { kind: 'seq' }>

/** The right hand of one played chart bar: a bar of its strum and the unit swing pairs. */
export interface ChartBar {
  readonly strokes: Music<Stroke>
  /** The pendulum (or the cell) of that pattern bar; swing pairs this unit. */
  readonly unit: Ticks
}

/**
 * Bar `k mod n` of the bar's strum pattern (`n` bars), where `k` counts the played bars from the
 * start of the form entry: a two-bar pattern alternates through a section, repeats included. A bar
 * without a readable strum (not in a valid chart) rests.
 */
export function chartBars(t: SongTimeline): ChartBar[] {
  const patterns = new Map<string, Pattern | undefined>()
  const patternOf = (strum: string, meter: Meter) => {
    const key = `${strum} ${meter.num}/${meter.den}`
    if (!patterns.has(key)) {
      const p = parsePattern(strum, meter)
      patterns.set(key, p.ok ? p.value : undefined)
    }
    return patterns.get(key)
  }
  const out: ChartBar[] = []
  for (const s of t.sections)
    for (let i = s.first; i <= s.last; i++) {
      const b = t.bars[i]!
      const pattern = b.strum === undefined ? undefined : patternOf(b.strum, b.meter)
      if (!pattern) {
        out.push({ strokes: rest(b.dur), unit: b.dur })
        continue
      }
      const k = (i - s.first) % pattern.bars.length
      const grid = pattern.bars[k]!
      out.push({
        // One bar is the bar's music; more are a `seq` of bars.
        strokes:
          pattern.bars.length === 1 ? pattern.music : (pattern.music as Seq<Stroke>).parts[k]!,
        unit: grid.pendulum ?? grid.cell,
      })
    }
  return out
}

export function chartMusic(doc: SongDoc, t: SongTimeline): ChartMusic {
  const right = chartBars(t)
  let held: SongChord = { chord: null }
  let entry = -1
  const chords = formMusic(t, (b): Music<SongChord> => {
    // A section is self-contained: nothing holds over from the previous form entry.
    if (b.form !== entry) {
      entry = b.form
      held = { chord: null }
    }
    const marks = doc.sections[b.section]!.bars[b.bar]!.chords ?? []
    const parts: Music<SongChord>[] = []
    let at = 0
    marks.forEach((m, mi) => {
      if (m.at > at) parts.push(note(m.at - at, held))
      held = { chord: m.chord, at: { section: b.section, bar: b.bar, mark: mi } }
      at = m.at
    })
    parts.push(note(b.dur - at, held))
    return seq(...parts)
  })
  return { chords, strokes: formMusic(t, (_, i) => right[i]!.strokes) }
}

export function tabMusic(doc: SongDoc, t: SongTimeline): Music<SongNote> {
  return formMusic(t, (b) => {
    const bar = doc.sections[b.section]!.bars[b.bar]!
    if (bar.voices.length === 0) return rest(b.dur)
    return par(
      ...bar.voices.map((voice, vi) =>
        seq(
          ...voice.map((beat, ki): Music<SongNote> => {
            // Tab notes only: a note of another family has no string and fret (a rest if none).
            const notes = beat.notes.flatMap((n, ni) =>
              !isTabNote(n)
                ? []
                : note<SongNote>(beat.dur, {
                    string: n.string,
                    fret: n.fret,
                    voice: voiceOf(doc.track, bar, vi),
                    ...(n.tie ? { tie: true as const } : {}),
                    ...(n.dead ? { dead: true as const } : {}),
                    ...(n.ghost ? { ghost: true as const } : {}),
                    ...(n.accent ? { accent: true as const } : {}),
                    ...(n.velocity === undefined ? {} : { velocity: n.velocity }),
                    ...(n.effects ? { effects: n.effects } : {}),
                    ...(beat.brush ? { brush: beat.brush } : {}),
                    at: { section: b.section, bar: b.bar, voice: vi, beat: ki, note: ni },
                  }),
            )
            if (notes.length === 0) return rest(beat.dur)
            return notes.length === 1 ? notes[0]! : par(...notes)
          }),
        ),
      ),
    )
  })
}

const isTabNote = (n: WorkNote): n is TabNote =>
  typeof (n as Partial<TabNote>).string === 'number' &&
  typeof (n as Partial<TabNote>).fret === 'number'
