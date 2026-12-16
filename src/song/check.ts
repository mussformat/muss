import { parsePattern } from '../patterns/notation'
import type { Meter } from '../time/meter'
import { barTicks, sameMeter } from '../time/meter'
import { FRETTED } from './families/fretted'
import type { SongFamily } from './family'
import type { SongIssueArgs, SongIssueCode, SongSeverity } from './codes'
import { severityOf } from './codes'
import { durationSpelling, spellingTicks, TUPLETS } from './durations'
import type { PlayStep } from './timeline'
import { unroll } from './timeline'
import type { SongBar, SongBeat, SongDoc, SongSection, TabNote } from './types'
import { SONG_LIMITS } from './types'

/**
 * The musical rules of a song — on the MODEL, so they hold for any `SongDoc`, a parsed
 * text or a fragment built by the song algebra. A problem points at a model path; `parseWork`
 * turns the path into a line and a column (`locate`).
 */

/** A place in the model. `attr` names an attribute of the section or bar line, or a track key. */
export interface SongPath {
  readonly section?: number
  readonly bar?: number
  readonly voice?: number
  readonly beat?: number
  readonly attr?: string
  readonly track?: string
  /** An entry of `form`, or `'line'` — the form line itself. */
  readonly form?: number | 'line'
}

export interface SongProblem {
  readonly severity: SongSeverity
  readonly code: SongIssueCode
  readonly at: SongPath
  readonly args?: SongIssueArgs
}

/** Frets a natural harmonic sounds on. */
const HARMONIC_NODES: ReadonlySet<number> = new Set([3, 4, 5, 7, 9, 12, 16, 19, 24])

type TieNote = { readonly tie?: true }

/**
 * `family`: the module of the track's family, for the rules on its notes (ties); by default
 * `fretted` for a `fretted` track.
 */
export function checkSong<N>(
  doc: SongDoc<N>,
  family: SongFamily<N, unknown> | undefined = doc.track.family === 'fretted'
    ? (FRETTED as unknown as SongFamily<N, unknown>)
    : undefined,
): readonly SongProblem[] {
  const out: SongProblem[] = []
  const add = (code: SongIssueCode, at: SongPath, args?: SongIssueArgs) =>
    out.push({ severity: severityOf(code), code, at, ...(args ? { args } : {}) })
  const { capo, frets } = doc.track
  if (capo > frets) add('capo-out-of-range', { track: 'capo' }, { capo, frets })

  const ids = new Map<string, number>()
  doc.sections.forEach((s, si) => {
    if (ids.has(s.id)) add('duplicate-section', { section: si }, { section: s.id })
    else ids.set(s.id, si)
  })
  doc.form.forEach((id, fi) => {
    if (!ids.has(id)) add('unknown-section', { form: fi }, { section: id })
  })
  for (const [id, si] of ids)
    if (!doc.form.includes(id)) add('unused-section', { section: si }, { section: id })

  const played = new Map<string, number>()
  doc.sections.forEach((section, si) => {
    checkSection(doc, section, si, add)
    const order = checkRepeats(section.bars, si, add)
    // A tie continues a note of the family's: same position, same pitch.
    if (order && family?.continues)
      checkTies(
        doc as SongDoc<TieNote>,
        family as SongFamily<TieNote, unknown>,
        section as SongSection<TieNote>,
        si,
        order,
        add,
      )
    if (!played.has(section.id)) played.set(section.id, order ? order.length : section.bars.length)
  })
  const bars = doc.form.reduce((sum, id) => sum + (played.get(id) ?? 0), 0)
  if (bars > SONG_LIMITS.playedBars)
    add('song-too-long', { form: 'line' }, { bars, limit: SONG_LIMITS.playedBars })
  return out
}

type Add = (code: SongIssueCode, at: SongPath, args?: SongIssueArgs) => void

function checkSection<N>(doc: SongDoc<N>, section: SongSection<N>, si: number, add: Add): void {
  const { capo, frets } = doc.track
  const fretted = doc.track.family === 'fretted'
  if (doc.notation === 'notes' && section.strum !== undefined)
    add('strum-in-tab', { section: si, attr: 'strum' })
  let meter: Meter = doc.meter
  let strum = section.strum
  let missingStrum = false
  section.bars.forEach((bar, bi) => {
    const where = { section: si, bar: bi }
    const meterChanged = bar.meter !== undefined && !sameMeter(bar.meter, meter)
    meter = bar.meter ?? meter
    const total = barTicks(meter)
    if (doc.notation === 'chart') {
      if (bar.voices.length > 0) add('beats-in-chart', where)
      if (bi === 0 && bar.chords?.[0]?.at !== 0) add('chart-section-without-chord', where)
      const strumChanged = bar.strum !== undefined && bar.strum !== strum
      strum = bar.strum ?? strum
      if (strum === undefined) {
        if (!missingStrum) add('missing-strum', where)
        missingStrum = true
      } else if (bi === 0 || strumChanged || meterChanged) {
        const at =
          bar.strum !== undefined
            ? { ...where, attr: 'strum' }
            : bar.meter !== undefined
              ? { ...where, attr: 'meter' }
              : { section: si, attr: 'strum' }
        const p = parsePattern(strum, meter)
        if (!p.ok) add('bad-strum', at, { reason: p.error.code, offset: p.error.offset })
        else
          for (const issue of p.value.issues)
            add('against-pendulum', at, { offset: issue.offset, expected: issue.expected })
      }
    } else {
      if (bar.voices.length === 0) add('missing-beats', where)
      if (bar.strum !== undefined) add('strum-in-tab', { ...where, attr: 'strum' })
    }
    bar.voices.forEach((voice, vi) => {
      let sum = 0
      voice.forEach((beat, ki) => {
        const at = { ...where, voice: vi, beat: ki }
        sum += beat.dur
        if (beat.brush && beat.notes.length < 2) add('brush-on-single-note', at)
        if (fretted)
          for (const n of beat.notes as readonly unknown[] as readonly TabNote[]) {
            if (capo <= frets && n.fret + capo > frets)
              add('fret-out-of-range', at, { fret: n.fret, capo, frets })
            if (n.effects?.some((e) => e.kind === 'harmonic') && !HARMONIC_NODES.has(n.fret))
              add('harmonic-off-node', at, { fret: n.fret })
          }
      })
      if (sum !== total)
        add('bad-bar-length', { ...where, voice: vi, beat: 0 }, { actual: sum, expected: total })
      checkTuplets(
        voice.map((b) => b.dur),
        (ki, tuplet) => add('incomplete-tuplet', { ...where, voice: vi, beat: ki }, { tuplet }),
      )
    })
  })
}

/**
 * Tuplets come in whole groups: a run of beats with the same tuplet must fill a whole number of
 * `m` plain values of its shortest note (three triplet eighths = one quarter), or the renderer has
 * no bracket to draw. The first incomplete run of a voice is reported.
 */
function checkTuplets(durs: readonly number[], report: (beat: number, tuplet: number) => void) {
  let k = 0
  while (k < durs.length) {
    const s = durationSpelling(durs[k]!)
    if (s?.tuplet === undefined) {
      k++
      continue
    }
    const tuplet = s.tuplet
    const first = k
    let total = 0
    let base = Infinity
    while (k < durs.length) {
      const sk = durationSpelling(durs[k]!)
      if (sk?.tuplet !== tuplet) break
      total += durs[k]!
      base = Math.min(base, spellingTicks({ value: sk.value, dots: sk.dots })!)
      k++
    }
    if (total % (TUPLETS[tuplet]! * base) !== 0) {
      report(first, tuplet)
      return
    }
  }
}

/**
 * Repeats and voltas: repeats are flat; inside a repeat, ONE group of endings with the
 * same passes runs up to `:|`; the last ending follows `:|` and includes the last pass; together
 * they cover passes 1…n once each. One problem per repeat group. Returns the play order (`unroll`,
 * the one source of truth) when the layout is valid.
 */
function checkRepeats(
  bars: readonly SongBar<unknown>[],
  si: number,
  add: Add,
): PlayStep[] | undefined {
  const consumed = new Set<number>()
  let ok = true
  let open = -1
  let start = 0
  let i = 0
  const fail = (code: SongIssueCode, bar: number, args?: SongIssueArgs) => {
    add(code, { section: si, bar }, args)
    ok = false
  }
  while (i < bars.length) {
    const b = bars[i]!
    if (b.repeatStart) {
      if (open !== -1) {
        fail('nested-repeat', i)
        return undefined
      }
      open = i
      start = i
    }
    if (b.repeatEnd === undefined) {
      i++
      continue
    }
    const times = b.repeatEnd
    let after = i + 1
    const error = group(bars, start, i, times, consumed, (a) => (after = a))
    if (error) {
      fail(error.code, error.bar, error.args)
      for (let k = start; k < after; k++) consumed.add(k)
    }
    open = -1
    start = after
    i = after
  }
  if (open !== -1) {
    fail('unclosed-repeat', open)
    for (let k = open; k < bars.length; k++) consumed.add(k)
  }
  bars.forEach((b, k) => {
    if (b.ending && !consumed.has(k) && !(k > 0 && bars[k - 1]!.ending && !consumed.has(k - 1)))
      fail('ending-outside-repeat', k)
  })
  return ok ? unroll({ bars }) : undefined
}

function group(
  bars: readonly SongBar<unknown>[],
  start: number,
  end: number,
  times: number,
  consumed: Set<number>,
  setAfter: (after: number) => void,
): { code: SongIssueCode; bar: number; args?: SongIssueArgs } | undefined {
  let after = end + 1
  while (after < bars.length && bars[after]!.ending) consumed.add(after++)
  setAfter(after)
  let first = -1
  for (let k = end; k >= start && bars[k]!.ending; k--) first = k
  for (let k = start; k < (first === -1 ? end + 1 : first); k++)
    if (bars[k]!.ending) {
      while (bars[k]!.ending) k++
      return { code: 'bar-between-endings', bar: k }
    }
  if (first === -1)
    return after > end + 1 ? { code: 'ending-outside-repeat', bar: end + 1 } : undefined
  for (let k = first; k <= end; k++) consumed.add(k)
  const inside = bars[first]!.ending!
  for (let k = first + 1; k <= end; k++)
    if (bars[k]!.ending!.join() !== inside.join()) return { code: 'ending-layout', bar: k }
  if (after === end + 1) return { code: 'last-ending-pass', bar: end, args: { pass: times } }
  const last = bars[end + 1]!.ending!
  for (let k = end + 1; k < after; k++) {
    const b = bars[k]!
    if (b.ending!.join() !== last.join() || b.repeatStart || b.repeatEnd !== undefined)
      return { code: 'ending-layout', bar: k }
  }
  if (!last.includes(times))
    return { code: 'last-ending-pass', bar: end + 1, args: { pass: times } }
  const passes = [...inside, ...last].sort((x, y) => x - y)
  if (passes.length !== times || passes.some((p, k) => p !== k + 1))
    return { code: 'bad-endings', bar: first, args: { times } }
  return undefined
}

/**
 * A tie continues a note of the previous beat of its voice — the same one by the family's
 * `continues`: string and fret, sounding pitch… — in PLAY order (through a repeat, from every bar
 * that can precede it); never across a section boundary. A labelled voice is its label (a hand), not
 * its place in the bar: `lh:` may come first in one bar and second in the next.
 */
function checkTies<N extends { readonly tie?: true }>(
  doc: SongDoc<N>,
  family: SongFamily<N, unknown>,
  section: SongSection<N>,
  si: number,
  order: readonly PlayStep[],
  add: Add,
): void {
  const reported = new Set<string>()
  // Voice (its label, else its index) → its last beat; a voice the bar does not play is dropped.
  let last = new Map<string, SongBeat<N>>()
  for (const step of order) {
    const bar = section.bars[step.bar]!
    const next = new Map<string, SongBeat<N>>()
    bar.voices.forEach((voice, v) => {
      const slot = bar.labels?.[v] ?? String(v)
      let prev = last.get(slot)
      voice.forEach((beat, k) => {
        beat.notes.forEach((n, ni) => {
          if (!n.tie) return
          if (prev?.notes.some((p) => family.continues!(n, p))) return
          const key = `${step.bar}/${v}/${k}/${ni}`
          if (reported.has(key)) return
          reported.add(key)
          add(
            'tie-without-origin',
            { section: si, bar: step.bar, voice: v, beat: k },
            family.noteArgs?.(n, doc.track),
          )
        })
        prev = beat
      })
      if (prev) next.set(slot, prev)
    })
    last = next
  }
}
