import type { SongTimeline } from './timeline'
import type { SongDoc } from './types'

/**
 * Where a piece of a song is — data too: serializable, for the journal and
 * the address. Positions are in PLAY order: a written bar inside `|: … :|` is played more than once.
 */

/** The start of a played bar: the form entry `at` (from 0), its written `bar` (from 0), the `pass` (from 1). */
export interface Spot {
  readonly at: number
  readonly bar: number
  readonly pass: number
}

/** Played bars `[from, to)`; the end of the song is `{ at: form.length, bar: 0, pass: 1 }`. */
export interface Span {
  readonly from: Spot
  readonly to: Spot
}

/** The whole song. */
export function whole(doc: SongDoc): Span {
  return { from: { at: 0, bar: 0, pass: 1 }, to: { at: doc.form.length, bar: 0, pass: 1 } }
}

/** The index of the played bar a spot starts (`bars.length` — the end). Throws on a spot not played. */
export function spotIndex(t: SongTimeline, spot: Spot): number {
  if (spot.at === t.sections.length && spot.bar === 0 && spot.pass === 1) return t.bars.length
  const s = t.sections[spot.at]
  if (s)
    for (let i = s.first; i <= s.last; i++) {
      const b = t.bars[i]!
      if (b.bar === spot.bar && b.pass === spot.pass) return i
    }
  throw new RangeError(`No played bar at ${spot.at}/${spot.bar}*${spot.pass}`)
}

/** The spot of played bar `index` (`bars.length` — the end). */
export function spotAt(t: SongTimeline, index: number): Spot {
  const b = t.bars[index]
  if (b) return { at: b.form, bar: b.bar, pass: b.pass }
  if (index === t.bars.length) return { at: t.sections.length, bar: 0, pass: 1 }
  throw new RangeError(`No played bar ${index}`)
}

/**
 * A run of form entries `[first, last]` (chips «Verse 2 → Outro»): from the start of
 * `first` to the end of `last`, in play order.
 */
export function spanOfEntries(t: SongTimeline, first: number, last: number): Span {
  const a = t.sections[first]
  const b = t.sections[last]
  if (!a || !b || first > last) throw new RangeError(`No form entries ${first}…${last}`)
  return { from: spotAt(t, a.first), to: spotAt(t, b.last + 1) }
}

/**
 * Written bars `[fromBar, toBar]` of form entry `at` (a selection in the tab). What is
 * seen loops: with a repeat end `:|` among the bars, the repeat and its voltas play as written — from the
 * first time `fromBar` plays to the end of the last time `toBar` plays; without one, each bar plays once,
 * from the first time `fromBar` plays (bars inside a repeat body would otherwise loop the whole repeat).
 */
export function spanOfBars(
  doc: SongDoc,
  t: SongTimeline,
  at: number,
  fromBar: number,
  toBar: number,
): Span {
  const s = t.sections[at]
  if (!s || fromBar > toBar) throw new RangeError(`No bars ${fromBar}…${toBar} at ${at}`)
  let first = -1
  let last = -1
  for (let i = s.first; i <= s.last; i++) {
    const bar = t.bars[i]!.bar
    if (first < 0 && bar === fromBar) first = i
    if (bar === toBar) last = i
  }
  if (first < 0 || last < first) throw new RangeError(`No bars ${fromBar}…${toBar} at ${at}`)
  const written = doc.sections[s.section]!.bars.slice(fromBar, toBar + 1)
  if (!written.some((b) => b.repeatEnd !== undefined)) {
    last = first
    while (
      last < s.last &&
      t.bars[last + 1]!.bar === t.bars[last]!.bar + 1 &&
      t.bars[last]!.bar < toBar
    )
      last++
    // Without a repeat end the bars play in a row: a jump back, or over volta 1, is always at a `:|`.
  }
  return { from: spotAt(t, first), to: spotAt(t, last + 1) }
}
