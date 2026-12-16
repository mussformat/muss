import { printMeter } from './values'
import { sha256 } from './sha256'
import type {
  Arrangement,
  SongBar,
  SongDoc,
  SongMeta,
  SongSection,
  WorkDoc,
  WorkMeta,
} from './types'

/**
 * Between the file and the playable song: `arrangement(work, id)` projects
 * one arrangement to a `SongDoc` — the defaults of the work resolved, a follower's skipped sections,
 * names and roles taken along `follows`, the form of the leader; `embed(song)` is the work of that
 * one arrangement, so a fragment prints as a file. Law W1: `arrangement(embed(s), s.arrangement)`
 * equals `s`. Unknown keys and blocks of the file (`x-…`, an old reader's leftovers) go with the
 * song and back; an arrangement's own unknown keys stay in the work. The song algebra stays
 * on `SongDoc`.
 */

/** `a` and the arrangements it follows, nearest first (the reader guarantees: earlier, no cycle). */
export function chainOf<N>(work: WorkDoc<N>, id: string): Arrangement<N>[] {
  const chain: Arrangement<N>[] = []
  for (let a = work.arrangements.find((x) => x.id === id); a;) {
    chain.push(a)
    const lead = a.follows
    a = lead === undefined ? undefined : work.arrangements.find((x) => x.id === lead)
  }
  return chain
}

/** The arrangement `id` as a song, or `undefined` when the work has no such arrangement. */
export function arrangement<N>(work: WorkDoc<N>, id: string): SongDoc<N> | undefined {
  const chain = chainOf(work, id)
  const self = chain[0]
  const root = chain.at(-1)
  if (!self || !root) return undefined
  const sections = root.sections.map((rs): SongSection<N> => {
    const own = chain.map((a) => a.sections.find((s) => s.id === rs.id)).find((s) => s)!
    if (own === rs) return rs
    // A written section of a follower: name, role and swing (skeleton) are the leader's.
    return {
      id: own.id,
      ...(rs.name === undefined ? {} : { name: rs.name }),
      ...(rs.role === undefined ? {} : { role: rs.role }),
      ...(own.ring ? { ring: true as const } : {}),
      ...(own.strum === undefined ? {} : { strum: own.strum }),
      ...(rs.swing === undefined ? {} : { swing: rs.swing }),
      ...(own.origin === undefined ? {} : { origin: own.origin }),
      bars: own.bars,
      ...(own.extra === undefined ? {} : { extra: own.extra }),
    }
  })
  const m = work.meta
  const meta: SongMeta = {
    title: m.title,
    ...(m.titles === undefined ? {} : { titles: m.titles }),
    ...(m.composer === undefined ? {} : { composer: m.composer }),
    ...(m.artist === undefined ? {} : { artist: m.artist }),
    ...(self.name === undefined ? {} : { name: self.name }),
    ...(self.review === undefined ? {} : { review: self.review }),
    ...(self.arranger === undefined ? {} : { arranger: self.arranger }),
    license: m.license,
    source: m.source,
    ...(self.status === undefined ? {} : { status: self.status }),
    ...(self.level === undefined ? {} : { level: self.level }),
    ...(m.levelScale === undefined ? {} : { levelScale: m.levelScale }),
    ...(m.origin === undefined ? {} : { origin: m.origin }),
    ...(m.extra === undefined ? {} : { extra: m.extra }),
  }
  const key = self.key ?? work.key
  return {
    formatVersion: work.formatVersion,
    id: work.id,
    arrangement: self.id,
    notation: self.notation,
    meta,
    tempo: root.tempo ?? work.tempo,
    meter: root.meter ?? work.meter,
    ...(key === undefined ? {} : { key }),
    track: work.tracks.find((t) => t.id === self.track)!,
    sections,
    form: root.form!,
    ...(work.extraBlocks === undefined ? {} : { extraBlocks: work.extraBlocks }),
    ...(work.lyrics === undefined ? {} : { lyrics: work.lyrics }),
  }
}

/** The work of one arrangement: how a song (a fragment) is written as a file. */
export function embed<N>(song: SongDoc<N>): WorkDoc<N> {
  const m = song.meta
  const meta: WorkMeta = {
    title: m.title,
    ...(m.titles === undefined ? {} : { titles: m.titles }),
    ...(m.composer === undefined ? {} : { composer: m.composer }),
    ...(m.artist === undefined ? {} : { artist: m.artist }),
    license: m.license,
    source: m.source,
    ...(m.origin === undefined ? {} : { origin: m.origin }),
    ...(m.levelScale === undefined ? {} : { levelScale: m.levelScale }),
    ...(m.extra === undefined ? {} : { extra: m.extra }),
  }
  const a: Arrangement<N> = {
    id: song.arrangement,
    ...(m.name === undefined ? {} : { name: m.name }),
    track: song.track.id,
    notation: song.notation,
    ...(m.level === undefined ? {} : { level: m.level }),
    ...(m.arranger === undefined ? {} : { arranger: m.arranger }),
    ...(m.status === undefined ? {} : { status: m.status }),
    ...(m.review === undefined ? {} : { review: m.review }),
    sections: song.sections,
    form: song.form,
  }
  return {
    formatVersion: song.formatVersion,
    id: song.id,
    meta,
    tempo: song.tempo,
    meter: song.meter,
    ...(song.key === undefined ? {} : { key: song.key }),
    tracks: [song.track],
    ...(song.extraBlocks === undefined ? {} : { extraBlocks: song.extraBlocks }),
    ...(song.lyrics === undefined ? {} : { lyrics: song.lyrics }),
    arrangements: [a],
  }
}

/** The frame of a bar: what alignment keeps — repeats, voltas, meter, tempo, swing. */
export function frameOf(b: SongBar<unknown>): string {
  return [
    b.repeatStart ? '|:' : '|',
    b.ending?.join(',') ?? '',
    b.meter ? printMeter(b.meter) : '',
    b.tempo ?? '',
    b.swing ?? '',
    b.repeatEnd ?? '',
  ].join(' ')
}

/**
 * The skeleton fingerprint of a song: 16 hex digits of SHA-256 over the
 * meter, tempo, form and, per section, its id, swing and bar frames. Notes, chords, techniques, key,
 * instrument and notation do not enter: equal `rev` — loops, cursor and selection carry over.
 */
export function skeletonRev(song: SongDoc<unknown>): string {
  const lines = [
    printMeter(song.meter),
    String(song.tempo),
    song.form.join(' '),
    ...song.sections.map((s) => `${s.id} ${s.swing ?? ''}: ${s.bars.map(frameOf).join(' ; ')}`),
  ]
  return sha256(lines.join('\n')).slice(0, 16)
}
