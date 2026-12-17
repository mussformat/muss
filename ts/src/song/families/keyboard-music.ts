import type { Music } from '../../music/music'
import { note, par, rest, seq } from '../../music/music'
import { formMusic, voiceOf } from '../form-music'
import type { SongTimeline } from '../timeline'
import type { NoteRef } from '../to-music'
import type { SongDoc, WorkNote } from '../types'
import type { KeyNote } from './keyboard'
import { keyPitchOf } from './keyboard'

/**
 * A `keyboard` song as `Music`: played bars, hands as voices, the notes with their
 * sounding pitch (`pitchOf` of the family) and techniques. The synth voice that plays them is a seam:
 * a player with keys realizes this tree with its own voice.
 */

/** A key struck: its pitch (MIDI and as written), its hand and where it is written. */
export interface KeyMusicNote {
  readonly midi: number
  readonly note: KeyNote
  /** The voice: the hand's place in the track's `voices:` (`rh lh` — `lh` is 1 in every bar). */
  readonly voice: number
  /** The hand (`rh`, `lh2`), when the track declares hands. */
  readonly hand?: string
  /** The beat is rolled (arpeggiated, low to high). */
  readonly roll?: true
  readonly at: NoteRef
}

export function keyboardMusic(doc: SongDoc<KeyNote>, t: SongTimeline): Music<KeyMusicNote> {
  return formMusic(t, (b) => {
    const bar = doc.sections[b.section]!.bars[b.bar]!
    if (bar.voices.length === 0) return rest(b.dur)
    return par(
      ...bar.voices.map((voice, vi) =>
        seq(
          ...voice.map((beat, ki): Music<KeyMusicNote> => {
            const hand = bar.labels?.[vi]
            const roll = beat.effects?.includes('roll')
            // Keys only: a note of another family has no pitch (a rest if none).
            const notes = beat.notes.flatMap((n, ni) =>
              !isKeyNote(n)
                ? []
                : note<KeyMusicNote>(beat.dur, {
                    midi: keyPitchOf(n),
                    note: n,
                    voice: voiceOf(doc.track, bar, vi),
                    ...(hand === undefined ? {} : { hand }),
                    ...(roll ? { roll: true as const } : {}),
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

const isKeyNote = (n: WorkNote): n is KeyNote =>
  typeof (n as Partial<KeyNote>).pitch === 'object' && (n as Partial<KeyNote>).pitch !== null
