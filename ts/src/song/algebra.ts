import { sameKey } from '../theory/key'
import { sameMeter } from '../time/meter'
import type { Span } from './span'
import { spotIndex } from './span'
import type { BarContext, PlayStep } from './timeline'
import { barContexts, repeatGroups, songTimeline, unroll } from './timeline'
import type {
  ChordMark,
  Dynamic,
  Hairpin,
  SongBar,
  SongDoc,
  SongRef,
  SongSection,
  SongTrack,
  TabNote,
} from './types'
import { printSongRef } from './values'

/**
 * The algebra of songs: a piece of a song is a
 * `SongDoc`, and so is a concatenation — printed, parsed, checked, unrolled, played and drawn by the
 * same functions as a whole song. Pure functions; errors are data. The laws are properties in
 * `algebra.spec.ts`: `slice(d, whole(d)) ≡ d`; `concat` is associative with `empty` as identity; a
 * cut at any `y` in `[x, z)` gives `slice(d, [x, z))` back; durations add up; a slice prints as a
 * valid text; `toMusic(slice(d, s))` is `d`'s music in `s` shifted to 0. `≡` — the same timeline and
 * the same notes; the one difference a cut makes: a tie whose origin is cut off is struck.
 */

/** A song with no sections: the identity of `concat` (its track and notation still count). */
export function empty(like: SongDoc): SongDoc {
  return { ...like, sections: [], form: [] }
}

/**
 * The played bars `span` of `doc` as a song. Every form entry the span touches becomes a section of
 * its own (a repeated occurrence is renamed `verse-2`, … — ids stay unique), whole when the entry is
 * whole, else cut by played bars: a repeat group wholly inside the cut keeps its notation, a cut one
 * is unrolled into exactly the bars that sound. The meaning is kept: the meter, tempo, strum and
 * swing in effect are stamped where the new place would change them (the first bar of a cut section,
 * the return of an unrolled repeat); a chart strum keeps its bar of the pattern (rotated by the cut);
 * a chart section starts with the chord sounding there; a tie whose origin is cut off is struck.
 *
 * With `ref` (the song revision `doc` is — the caller knows its `rev`), every section records
 * its `origin` and `meta.origin` is `[ref]`; without it, only whole entries keep the origin they had.
 */
export function slice(doc: SongDoc, span: Span, ref?: SongRef): SongDoc {
  const t = songTimeline(doc)
  const from = spotIndex(t, span.from)
  const to = spotIndex(t, span.to)
  if (from > to) throw new RangeError('A span ends before it starts')
  const used = new Set<string>()
  const sections: SongSection[] = []
  for (const entry of t.sections) {
    const a = Math.max(from, entry.first) - entry.first
    const b = Math.min(to, entry.last + 1) - entry.first
    if (a >= b) continue
    const source = doc.sections[entry.section]!
    const steps = unroll(source)
    const wholeEntry = a === 0 && b === steps.length
    const { origin, ...rest } = wholeEntry ? source : cut(doc, source, steps, a, b)
    const first = steps[a]!
    sections.push({
      ...rest,
      id: freeId(source.id, used),
      ...(ref
        ? {
            origin: {
              ...ref,
              section: source.id,
              occurrence: entry.occurrence,
              bar: first.bar,
              ...(first.pass > 1 ? { pass: first.pass } : {}),
            },
          }
        : wholeEntry && origin
          ? { origin }
          : {}),
    })
  }
  return {
    ...doc,
    meta: ref ? { ...doc.meta, origin: [ref] } : doc.meta,
    sections,
    form: sections.map((s) => s.id),
  }
}

/** The first of `id`, `id-2`, `id-3`, … not in `used`; marks it used. */
function freeId(id: string, used: Set<string>): string {
  let out = id
  for (let n = 2; used.has(out); n++) out = `${id}-${n}`
  used.add(out)
  return out
}

/** The note struck: its tie's origin is cut off. */
function unTie(note: TabNote): TabNote {
  const out: { -readonly [K in keyof TabNote]?: TabNote[K] } = { ...note }
  delete out.tie
  return out as TabNote
}

/** A bar outside any repeat. */
function plain(bar: SongBar): SongBar {
  const out: { -readonly [K in keyof SongBar]?: SongBar[K] } = { ...bar }
  delete out.repeatStart
  delete out.repeatEnd
  delete out.ending
  return out as SongBar
}

/** Play steps `[a, b)` of a section (not all of them) as a section of their own. */
function cut(
  doc: SongDoc,
  section: SongSection,
  steps: readonly PlayStep[],
  a: number,
  b: number,
): SongSection {
  const bars = section.bars
  const chart = doc.notation === 'chart'
  const groups = repeatGroups(bars)
  const groupOf = bars.map((_, k) => groups.findIndex((g) => k >= g.start && k < g.after))
  const range = groups.map((g, gi) => {
    const first = steps.findIndex((s) => groupOf[s.bar] === gi)
    let last = first
    while (last + 1 < steps.length && groupOf[steps[last + 1]!.bar] === gi) last++
    return { first, after: last + 1 }
  })
  // The first bar leans on the bar before it (a tie, a chart chord held over the bar line): a group
  // it starts is unrolled, so that the struck tie or the stamped chord does not reach later passes.
  const head = bars[steps[a]!.bar]!
  const leans =
    a > 0 &&
    (chart ? head.chords?.[0]?.at !== 0 : head.voices.some((v) => v[0]?.notes.some((n) => n.tie)))

  const out: { bar: SongBar; source: number }[] = []
  for (let x = a; x < b;) {
    const k = steps[x]!.bar
    const gi = groupOf[k]!
    const r = range[gi]
    if (r && r.first === x && r.after <= b && !(leans && x === a)) {
      const g = groups[gi]!
      // `|:` is written: an implied start (after the previous group) may not survive the cut.
      out.push({ bar: { ...bars[g.start]!, repeatStart: true }, source: g.start })
      for (let q = g.start + 1; q < g.after; q++) out.push({ bar: bars[q]!, source: q })
      x = r.after
      continue
    }
    out.push({ bar: plain(bars[k]!), source: k })
    x++
  }

  if (a > 0) {
    const first = out[0]!
    if (chart && first.bar.chords?.[0]?.at !== 0)
      first.bar = {
        ...first.bar,
        chords: [{ at: 0, chord: heldChord(bars, steps, a) }, ...(first.bar.chords ?? [])],
      }
    if (!chart)
      first.bar = {
        ...first.bar,
        voices: first.bar.voices.map((v) =>
          v.map((beat, ki) =>
            ki === 0 && beat.notes.some((n) => n.tie)
              ? { ...beat, notes: beat.notes.map(unTie) }
              : beat,
          ),
        ),
      }
  }

  const stamped = stamp(doc, section, out, barContexts(doc, section))
  const rotate = (strum: string) => rotateStrum(strum, a)
  return {
    ...section,
    ...(section.strum === undefined ? {} : { strum: rotate(section.strum) }),
    bars: stamped.map((bar) =>
      bar.strum === undefined ? bar : { ...bar, strum: rotate(bar.strum) },
    ),
  }
}

/** The chord sounding at the end of play step `a − 1` of a chart section (its bar 0 has one at 0). */
function heldChord(
  bars: readonly SongBar[],
  steps: readonly PlayStep[],
  a: number,
): ChordMark['chord'] {
  for (let x = a - 1; ; x--) {
    const chords = bars[steps[x]!.bar]!.chords
    if (chords && chords.length > 0) return chords.at(-1)!.chord
  }
}

/**
 * Attributes where the new place would change them: the context each bar has at its own place in
 * the source (the positional rule) against the one it would get in the new section.
 */
function stamp(
  doc: SongDoc,
  section: SongSection,
  out: readonly { bar: SongBar; source: number }[],
  contexts: readonly BarContext[],
): SongBar[] {
  let meter = doc.meter
  let tempo = doc.tempo
  let strum = section.strum
  let swing = section.swing ?? 0.5
  let key = doc.key
  let dyn: Dynamic = 'mf'
  let hairpin: Hairpin = 'none'
  return out.map(({ bar, source }) => {
    const want = contexts[source]!
    const stamps: { -readonly [K in keyof SongBar]?: SongBar[K] } = {}
    if (!sameMeter(bar.meter ?? meter, want.meter)) stamps.meter = want.meter
    if ((bar.tempo ?? tempo) !== want.tempo) stamps.tempo = want.tempo
    if (want.strum !== undefined && (bar.strum ?? strum) !== want.strum) stamps.strum = want.strum
    if ((bar.swing ?? swing) !== (want.swing ?? 0.5)) stamps.swing = want.swing ?? 0.5
    // The key, the dynamic and a hairpin in effect travel the same way.
    const k = bar.key === 'none' ? undefined : (bar.key ?? key)
    if (want.key && !(k && sameKey(k, want.key))) stamps.key = want.key
    // Where the source had no key and the new place has one, the cut says so: `key=none`.
    else if (!want.key && k) stamps.key = 'none'
    if ((bar.dyn ?? dyn) !== want.dyn) stamps.dyn = want.dyn
    const h = bar.hairpin ?? (bar.dyn !== undefined || stamps.dyn !== undefined ? 'none' : hairpin)
    if (h !== want.hairpin) stamps.hairpin = want.hairpin
    meter = want.meter
    tempo = want.tempo
    strum = want.strum
    swing = want.swing ?? 0.5
    key = want.key
    dyn = want.dyn
    hairpin = want.hairpin
    return { ...bar, ...stamps }
  })
}

/**
 * A strum whose bar `k` sounds at played bar `k` of the section, after a cut of `a` played bars: the
 * pattern's bars (`|`) rotated by `a mod n`.
 */
function rotateStrum(strum: string, a: number): string {
  const bars = strum.split('|')
  const r = a % bars.length
  return r === 0 ? strum : [...bars.slice(r), ...bars.slice(0, r)].join('|')
}

export type ConcatError = 'incompatible-track' | 'incompatible-notation'

export type ConcatResult =
  | { readonly ok: true; readonly value: SongDoc }
  | { readonly ok: false; readonly code: ConcatError }

/** One instrument: the same instrument, capo and tuning (frets may differ: a cut needs fewer). */
export function sameTrack(a: SongTrack, b: SongTrack): boolean {
  return (
    a.family === b.family &&
    (a.voices ?? []).join(' ') === (b.voices ?? []).join(' ') &&
    a.instrument === b.instrument &&
    a.capo === b.capo &&
    a.tuning.length === b.tuning.length &&
    a.tuning.every(
      (p, i) =>
        p.step === b.tuning[i]!.step &&
        p.alter === b.tuning[i]!.alter &&
        p.octave === b.tuning[i]!.octave,
    )
  )
}

/**
 * `b` after `a`: the form `a.form ++ b.form`; the sections of `b` whose ids `a` has are renamed
 * (`verse-2`, …); `meta` of `a` with the origins of both. The track (instrument, tuning, capo) and
 * the kind must match. `b`'s sections keep their meaning: where `b`'s song meter or tempo differs
 * from `a`'s, it is stamped on their first bar.
 */
export function concat(a: SongDoc, b: SongDoc): ConcatResult {
  if (a.notation !== b.notation) return { ok: false, code: 'incompatible-notation' }
  if (!sameTrack(a.track, b.track)) return { ok: false, code: 'incompatible-track' }
  if (b.form.length === 0) return { ok: true, value: a }
  if (a.form.length === 0) return { ok: true, value: b }
  const used = new Set(a.sections.map((s) => s.id))
  const ids = new Map<string, string>()
  const added = b.sections.map((s): SongSection => {
    const id = freeId(s.id, used)
    ids.set(s.id, id)
    const [first, ...rest] = s.bars
    const stamps = {
      ...(first!.meter === undefined && !sameMeter(a.meter, b.meter) ? { meter: b.meter } : {}),
      ...(first!.tempo === undefined && a.tempo !== b.tempo ? { tempo: b.tempo } : {}),
      // A key is spelling only: `b`'s own is stamped where it differs; without one, `none` over `a`'s.
      ...(first!.key === undefined && b.key && !(a.key && sameKey(a.key, b.key))
        ? { key: b.key }
        : first!.key === undefined && !b.key && a.key
          ? { key: 'none' as const }
          : {}),
    }
    return { ...s, id, bars: [{ ...first!, ...stamps }, ...rest] }
  })
  const lyrics = [...(a.lyrics ?? []), ...(b.lyrics ?? [])].filter(
    (l, i, all) => all.findIndex((x) => x.id === l.id) === i,
  )
  const origins = [...(a.meta.origin ?? []), ...(b.meta.origin ?? [])].filter(
    (r, i, all) => all.findIndex((q) => printSongRef(q) === printSongRef(r)) === i,
  )
  return {
    ok: true,
    value: {
      ...a,
      meta: { ...a.meta, ...(origins.length > 0 ? { origin: origins } : {}) },
      // The layers of words of both, `a`'s first.
      ...(lyrics.length > 0 ? { lyrics } : {}),
      track: { ...a.track, frets: Math.max(a.track.frets, b.track.frets) },
      sections: [...a.sections, ...added],
      form: [...a.form, ...b.form.map((id) => ids.get(id)!)],
    },
  }
}

/** `docs` one after another (`concat` from the left). */
export function concatAll(first: SongDoc, ...rest: readonly SongDoc[]): ConcatResult {
  let out: ConcatResult = { ok: true, value: first }
  for (const doc of rest) {
    if (!out.ok) return out
    out = concat(out.value, doc)
  }
  return out
}

/** `doc` `times` times over: the form repeated (the sections and their origins stay). */
export function repeat(doc: SongDoc, times: number): SongDoc {
  if (!Number.isInteger(times) || times < 0) throw new RangeError(`Repeat ${times} times`)
  if (times === 0) return empty(doc)
  return { ...doc, form: Array.from({ length: times }, () => doc.form).flat() }
}
