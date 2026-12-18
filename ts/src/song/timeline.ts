import type { Meter, MeterMap } from '../time/meter'
import { barTicks, constantMeter, meterMap } from '../time/meter'
import type { Key } from '../theory/key'
import type { TempoMap, TempoPoint } from '../time/tempo'
import type { Ticks } from '../time/ticks'
import type { Dynamic, Hairpin, SongBar, SongDoc, SongSection } from './types'

/**
 * The song timeline: the form and the repeats unrolled into
 * PLAYED bars. Two tick systems live here and nowhere else:
 *
 * - **performance ticks** — from 0 at the first entry of `form`, bars in play order (sound, loops,
 *   `SongTransport.position()`);
 * - **document ticks** — sections laid out in `doc.sections` order, bars as written, a repeat once
 *   (what `TabView` draws; its cursor and selection).
 *
 * `toDocTick` and `toPerfTicks` translate. The context of a bar (meter, tempo, strum, swing) comes
 * from its PLACE in the document (the positional rule): a section starts from `doc.meter`,
 * `doc.tempo` and its own `strum`/`swing`; a bar attribute holds to the end of the section in written
 * order. Repeats carry no history. Pure functions over a `SongDoc` that passes `checkSong`.
 */

/** One played bar of a section: its written index and the pass of its repeat (from 1). */
export interface PlayStep {
  readonly bar: number
  readonly pass: number
}

/** A repeat group: bars `start…end` (`|:` … `:|`), `times` passes, last endings `end + 1 … after − 1`. */
export interface RepeatGroup {
  readonly start: number
  readonly end: number
  readonly times: number
  readonly after: number
}

/**
 * The repeat groups of a section with a valid layout: a group ends at `:|`, starts at its `|:` or —
 * without one — at the section start or right after the previous group; the bars with `ending`
 * that follow `:|` are its last ending.
 */
export function repeatGroups(bars: readonly SongBar<unknown>[]): RepeatGroup[] {
  const groups: RepeatGroup[] = []
  let from = 0
  for (let i = 0; i < bars.length; i++) {
    const times = bars[i]!.repeatEnd
    if (times === undefined) continue
    let start = from
    for (let k = from; k <= i; k++) if (bars[k]!.repeatStart) start = k
    let after = i + 1
    while (after < bars.length && bars[after]!.ending) after++
    groups.push({ start, end: i, times, after })
    from = after
    i = after - 1
  }
  return groups
}

/** The play order of a section's bars: repeats and voltas unrolled, with pass numbers. */
export function unroll(section: { readonly bars: readonly SongBar<unknown>[] }): PlayStep[] {
  const bars = section.bars
  const steps: PlayStep[] = []
  let next = 0
  for (const g of repeatGroups(bars)) {
    for (let k = next; k < g.start; k++) steps.push({ bar: k, pass: 1 })
    for (let pass = 1; pass <= g.times; pass++) {
      for (let k = g.start; k <= g.end; k++)
        if (bars[k]!.ending?.includes(pass) ?? true) steps.push({ bar: k, pass })
      if (pass === g.times) for (let k = g.end + 1; k < g.after; k++) steps.push({ bar: k, pass })
    }
    next = g.after
  }
  for (let k = next; k < bars.length; k++) steps.push({ bar: k, pass: 1 })
  return steps
}

/** What a written bar means by its place (the positional rule). */
export interface BarContext {
  readonly meter: Meter
  readonly tempo: number
  readonly strum?: string
  readonly swing?: number
  /** The key in effect: `doc.key`, changed by `key=`. */
  readonly key?: Key
  /** The dynamic in effect: `mf` at a section start, changed by `dyn=`. */
  readonly dyn: Dynamic
  /** A hairpin in effect: from `hairpin=` to the next `dyn=` (which ends it) or `hairpin=none`. */
  readonly hairpin: Hairpin
  /** Document ticks from the section start. */
  readonly docStart: Ticks
}

export function barContexts<N>(doc: SongDoc<N>, section: SongSection<N>): BarContext[] {
  let meter = doc.meter
  let tempo = doc.tempo
  let strum = section.strum
  let swing = section.swing
  let key = doc.key
  let dyn: Dynamic = 'mf'
  let hairpin: Hairpin = 'none'
  let at = 0
  return section.bars.map((b) => {
    meter = b.meter ?? meter
    tempo = b.tempo ?? tempo
    strum = b.strum ?? strum
    swing = b.swing ?? swing
    key = b.key === 'none' ? undefined : (b.key ?? key)
    hairpin = b.hairpin ?? (b.dyn === undefined ? hairpin : 'none')
    dyn = b.dyn ?? dyn
    const c: BarContext = {
      meter,
      tempo,
      ...(strum === undefined ? {} : { strum }),
      ...(swing === undefined ? {} : { swing }),
      ...(key ? { key } : {}),
      dyn,
      hairpin,
      docStart: at,
    }
    at += barTicks(meter)
    return c
  })
}

/**
 * What is in effect before the first bar of `section` of `doc` (the positional rule, §5.4): the
 * song's meter, tempo and key, the section's strum and swing, `mf` and no hairpin; `docStart` 0.
 * The context `barAttributes` writes a section's first bar after.
 */
export function sectionStart<N>(doc: SongDoc<N>, section: SongSection<N>): BarContext {
  return {
    meter: doc.meter,
    tempo: doc.tempo,
    ...(section.strum === undefined ? {} : { strum: section.strum }),
    ...(section.swing === undefined ? {} : { swing: section.swing }),
    ...(doc.key ? { key: doc.key } : {}),
    dyn: 'mf',
    hairpin: 'none',
    docStart: 0,
  }
}

/** The attributes a bar writes (§5.3), as the fields of a `SongBar`: what `barAttributes` gives. */
export type BarAttributes = Pick<
  SongBar<unknown>,
  'meter' | 'tempo' | 'strum' | 'swing' | 'key' | 'dyn' | 'hairpin'
>

/**
 * `bar` writing exactly `attrs`: its own `meter=`, `tempo=`, `strum=`, `swing=`, `key=`, `dyn=` and
 * `hairpin=` are replaced, the ones not given cleared. Its other attributes (`ending=`, repeats,
 * unknown ones) and its content are kept.
 */
export function applyBarAttributes<N>(bar: SongBar<N>, attrs: BarAttributes): SongBar<N> {
  const { meter, tempo, strum, swing, key, dyn, hairpin, ...rest } = bar
  void [meter, tempo, strum, swing, key, dyn, hairpin]
  return { ...rest, ...attrs }
}

const sameKeyValue = (a: Key | undefined, b: Key | undefined): boolean =>
  a === b ||
  (a !== undefined &&
    b !== undefined &&
    a.mode === b.mode &&
    a.tonic.step === b.tonic.step &&
    a.tonic.alter === b.tonic.alter)

/**
 * The fewest attributes a bar writes so that, read after `before`, it means `ctx` (the inverse of
 * `barContexts`; `docStart` is not an attribute and is not compared). Write them on a bar with
 * `applyBarAttributes`, which also clears the attributes they leave out.
 *
 * `before` is what is in effect before the bar: the context of the bar before it in the section, or
 * for a section's first bar `sectionStart`. `undefined` — nothing in effect is known — writes every
 * attribute the bar can: `meter=`, `tempo=`, `key=` (a key or `none`), `dyn=`, and `strum=`,
 * `swing=` and `hairpin=` when `ctx` has one; read after any context it means `ctx`, unless the
 * section starts a strum or a swing `ctx` has not.
 *
 * One by one: `meter=`, `tempo=`, `strum=`, `swing=` when they differ; `key=` when the key differs
 * (`key=none` when `ctx` has none); `dyn=` when the dynamic differs, with `hairpin=` when `ctx` has
 * one (a `dyn=` ends a hairpin); with the same dynamic, `hairpin=` when it differs. `undefined` when
 * no bar can follow `before` with `ctx`: a strum or a swing in effect is never unset.
 */
export function barAttributes(
  before: BarContext | undefined,
  ctx: BarContext,
): BarAttributes | undefined {
  if (before === undefined)
    return {
      meter: ctx.meter,
      tempo: ctx.tempo,
      ...(ctx.strum === undefined ? {} : { strum: ctx.strum }),
      ...(ctx.swing === undefined ? {} : { swing: ctx.swing }),
      key: ctx.key ?? 'none',
      dyn: ctx.dyn,
      ...(ctx.hairpin === 'none' ? {} : { hairpin: ctx.hairpin }),
    }
  const b = before
  if ((ctx.strum === undefined && b.strum !== undefined) || (ctx.swing === undefined && b.swing !== undefined))
    return undefined
  const dyn = ctx.dyn === b.dyn ? undefined : ctx.dyn
  const hairpin =
    dyn === undefined
      ? ctx.hairpin === b.hairpin
        ? undefined
        : ctx.hairpin
      : ctx.hairpin === 'none'
        ? undefined
        : ctx.hairpin
  return {
    ...(ctx.meter.num === b.meter.num && ctx.meter.den === b.meter.den ? {} : { meter: ctx.meter }),
    ...(ctx.tempo === b.tempo ? {} : { tempo: ctx.tempo }),
    ...(ctx.strum === b.strum ? {} : { strum: ctx.strum }),
    ...(ctx.swing === b.swing ? {} : { swing: ctx.swing }),
    ...(sameKeyValue(ctx.key, b.key) ? {} : { key: ctx.key ?? 'none' }),
    ...(dyn === undefined ? {} : { dyn }),
    ...(hairpin === undefined ? {} : { hairpin }),
  }
}

export interface PlayedBar {
  /** Index in `doc.form`. */
  readonly form: number
  /** Which entry of this section id in `form` it is, from 1. */
  readonly occurrence: number
  /** Index in `doc.sections`. */
  readonly section: number
  /** Written bar of the section, from 0. */
  readonly bar: number
  /** Repeat pass, from 1. */
  readonly pass: number
  /** Performance ticks. */
  readonly start: Ticks
  readonly dur: Ticks
  readonly meter: Meter
  readonly tempo: number
  readonly strum?: string
  readonly swing?: number
  readonly key?: Key
  readonly dyn: Dynamic
  readonly hairpin: Hairpin
  /** Document ticks. */
  readonly docStart: Ticks
}

/** One entry of the form in performance ticks; `first…last` — its played bars. */
export interface SectionSpan {
  readonly sectionId: string
  readonly section: number
  readonly occurrence: number
  readonly form: number
  readonly start: Ticks
  readonly end: Ticks
  readonly first: number
  readonly last: number
}

export interface SongTimeline {
  readonly bars: readonly PlayedBar[]
  /** One per entry of `form`. */
  readonly sections: readonly SectionSpan[]
  /** By played bar. */
  readonly meters: MeterMap
  readonly tempo: TempoMap
  /** Performance ticks of the whole song. */
  readonly ticks: Ticks
  /** Document ticks: every section once, as written. */
  readonly docTicks: Ticks
}

export function songTimeline<N>(doc: SongDoc<N>): SongTimeline {
  const byId = new Map(doc.sections.map((s, i) => [s.id, i]))
  const contexts = doc.sections.map((s) => barContexts(doc, s))
  const steps = doc.sections.map((s) => unroll(s))
  const sectionDocStart: Ticks[] = []
  let docTicks = 0
  doc.sections.forEach((_, i) => {
    sectionDocStart.push(docTicks)
    for (const c of contexts[i]!) docTicks += barTicks(c.meter)
  })

  const bars: PlayedBar[] = []
  const sections: SectionSpan[] = []
  const seen = new Map<string, number>()
  let tick = 0
  doc.form.forEach((id, form) => {
    const si = byId.get(id)
    if (si === undefined) throw new RangeError(`No section ${id}`)
    const occurrence = (seen.get(id) ?? 0) + 1
    seen.set(id, occurrence)
    const first = bars.length
    const start = tick
    for (const step of steps[si]!) {
      const c = contexts[si]!
      const { meter, tempo, strum, swing, key, dyn, hairpin, docStart } = c[step.bar]!
      const dur = barTicks(meter)
      bars.push({
        form,
        occurrence,
        section: si,
        bar: step.bar,
        pass: step.pass,
        start: tick,
        dur,
        meter,
        tempo,
        ...(strum === undefined ? {} : { strum }),
        ...(swing === undefined ? {} : { swing }),
        ...(key ? { key } : {}),
        dyn,
        hairpin,
        docStart: sectionDocStart[si]! + docStart,
      })
      tick += dur
    }
    sections.push({
      sectionId: id,
      section: si,
      occurrence,
      form,
      start,
      end: tick,
      first,
      last: bars.length - 1,
    })
  })

  const tempo: TempoPoint[] = []
  for (const b of bars)
    if (tempo.at(-1)?.bpm !== b.tempo) tempo.push({ tick: b.start, bpm: b.tempo })
  return {
    bars,
    sections,
    meters:
      bars.length === 0
        ? constantMeter(doc.meter)
        : meterMap(bars.map((b, i) => ({ bar: i, meter: b.meter }))),
    tempo: tempo.length === 0 ? [{ tick: 0, bpm: doc.tempo }] : tempo,
    ticks: tick,
    docTicks,
  }
}

/** The played bar sounding at performance tick `tick` (the last one at or past the end). */
export function playedBarAt(t: SongTimeline, tick: Ticks): number {
  let lo = 0
  let hi = t.bars.length - 1
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1
    if (t.bars[mid]!.start <= tick) lo = mid
    else hi = mid - 1
  }
  return lo
}

/** Performance tick → document tick (unique): what the tab view highlights. */
export function toDocTick(t: SongTimeline, tick: Ticks): Ticks {
  const b = t.bars[playedBarAt(t, tick)]
  return b ? b.docStart + (tick - b.start) : 0
}

/** Document tick → every performance tick that plays it (a bar in a repeat plays more than once). */
export function toPerfTicks(t: SongTimeline, docTick: Ticks): Ticks[] {
  return t.bars
    .filter((b) => docTick >= b.docStart && docTick < b.docStart + b.dur)
    .map((b) => b.start + (docTick - b.docStart))
}
