import { midi } from '../../theory/pitch'
import type { SongTrack, TabNote } from '../types'

/** Semitones above the open string a natural harmonic sounds at, by fret. */
const HARMONIC: Readonly<Record<number, number>> = {
  3: 31,
  4: 28,
  5: 24,
  7: 19,
  9: 28,
  12: 12,
  16: 28,
  19: 19,
  24: 24,
}

/**
 * The family's `pitchOf` — in its sound module, not in its reader: the page draws without
 * it. The sounding pitch of a position: the open string with the capo, plus the fret — or the
 * harmonic's interval (`nh`), or the fret plus a bend's target (`b`, `br`: the target is held).
 */
export function pitchOf(n: TabNote, track: SongTrack): number {
  const fx = n.effects ?? []
  const bend = fx.find((f) => f.kind === 'bend')
  const harmonic = fx.some((f) => f.kind === 'harmonic') ? HARMONIC[n.fret] : undefined
  return (
    midi(track.tuning[n.string]!) + track.capo + (harmonic ?? n.fret + (bend ? bend.semitones : 0))
  )
}
