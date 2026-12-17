import type { ConcatError } from './algebra'
import { concatAll, sameTrack, slice } from './algebra'
import { arrangement, skeletonRev } from './project'
import type { SongDoc, SongRef, TabNote, WorkDoc } from './types'

/**
 * A song of a work with some sections taken from other arrangements:
 * `mix(work, 'melody', { chorus: 'full' })` plays the form of `melody`, its choruses from `full`.
 *
 * Law W4 is the definition: the form of `base` cut into runs of entries that come from one
 * arrangement, each run `slice`d from that arrangement's projection, the pieces `concat`enated. So
 * sections keep where they came from in `origin`, and the
 * arrangements must be aligned (equal skeleton `rev`, otherwise `unaligned`), of one instrument and
 * notation (`incompatible-*`, as `concat`). An error names the section or arrangement in `at`.
 */

export type MixError = ConcatError | 'unaligned' | 'unknown-arrangement' | 'unknown-section'

export type MixResult =
  | { readonly ok: true; readonly value: SongDoc }
  | { readonly ok: false; readonly code: MixError; readonly at: string }
  | { readonly ok: false; readonly code: ConcatError }

/**
 * Which arrangement plays a section: pairs `[section, arrangement]` (or a `Map`), checked in their
 * order, the last pair of a section wins; or a record — its own keys, in JavaScript's key order
 * (integer-like keys first), so pairs are what keeps the caller's order.
 */
export type MixChoice = Iterable<readonly [string, string]> | Readonly<Record<string, string>>

/** The algebra is on fretted songs; a work of opaque notes is not mixed yet. */
export function mix(work: WorkDoc<TabNote>, base: string, bySection: MixChoice): MixResult {
  const lead = arrangement(work, base)
  if (!lead) return { ok: false, code: 'unknown-arrangement', at: base }
  const rev = skeletonRev(lead)
  const pairs: readonly (readonly [string, string])[] =
    Symbol.iterator in bySection
      ? [...(bySection as Iterable<readonly [string, string]>)]
      : Object.entries(bySection as Readonly<Record<string, string>>)
  // A map, not a record: a section id is the author's text (`constructor` is not a key here).
  const chosen = new Map(pairs)
  const songs = new Map<string, SongDoc>([[base, lead]])
  for (const [section, id] of pairs) {
    if (!lead.sections.some((s) => s.id === section))
      return { ok: false, code: 'unknown-section', at: section }
    if (songs.has(id)) continue
    const song = arrangement(work, id)
    if (!song) return { ok: false, code: 'unknown-arrangement', at: id }
    if (skeletonRev(song) !== rev) return { ok: false, code: 'unaligned', at: id }
    if (song.notation !== lead.notation) return { ok: false, code: 'incompatible-notation', at: id }
    if (!sameTrack(song.track, lead.track)) return { ok: false, code: 'incompatible-track', at: id }
    songs.set(id, song)
  }

  const pick = (at: number) => chosen.get(lead.form[at]!) ?? base
  const pieces: SongDoc[] = []
  for (let from = 0; from < lead.form.length;) {
    const id = pick(from)
    let to = from + 1
    while (to < lead.form.length && pick(to) === id) to++
    const ref: SongRef = { song: work.id, arrangement: id, rev }
    const span = { from: { at: from, bar: 0, pass: 1 }, to: { at: to, bar: 0, pass: 1 } }
    pieces.push(slice(songs.get(id)!, span, ref))
    from = to
  }
  const [first, ...rest] = pieces
  // Aligned, one instrument and notation: the concatenation holds (its error stays in the type).
  return first ? concatAll(first, ...rest) : { ok: true, value: lead }
}
