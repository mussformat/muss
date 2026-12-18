import type { Ticks } from '../time/ticks'
import { FRETTED } from './families/fretted'
import { pitchOf } from './families/fretted-pitch'
import { KEYBOARD, keyPitchOf } from './families/keyboard'
import type { SongFamily } from './family'
import { opaqueFamily } from './family'
import { voiceOf } from './form-music'
import type { SongTimeline } from './timeline'
import { songTimeline } from './timeline'
import type { NoteRef } from './to-music'
import type { KeyNote, SongDoc, TabNote } from './types'

/**
 * The notes in ticks of a song of ANY family, opaque ones (drums, winds) included: every atom
 * struck, flat, with its onset and duration in performance ticks, its voice, its techniques as
 * written, and its sounding pitch where the family gives one.
 */

/** One atom struck: what `atomMusic` gives. */
export interface AtomNote {
  /** The onset in performance ticks (from the first entry of the form). */
  readonly onset: Ticks
  /** The duration of its beat. */
  readonly dur: Ticks
  /** The voice: its label's place in the track's `voices:`, else its place in the bar. */
  readonly voice: number
  /** The atom as the family prints it, without techniques: `5.3`, `F#4`, `sn`. */
  readonly atom: string
  /** The note's techniques as written, each a name and its numbers (`b 1`, `pm`, `t`). */
  readonly effects?: readonly string[]
  /** The techniques of its beat as written (`bd`, `roll`; an opaque family's beat techniques). */
  readonly beatEffects?: readonly string[]
  /** The sounding pitch (MIDI; a bend included) where the family gives one: `fretted` and
   * `keyboard`; absent for an opaque family. */
  readonly pitch?: number
  /** Tied to the previous note of its voice (no new onset; families with a module only). */
  readonly tie?: true
  /** Where it is written. */
  readonly at: NoteRef
}

/** `5.3{b 1 pm}` → `5.3` and `b 1`, `pm`: a technique is a name and the numbers after it. */
export function splitPrint(text: string): [atom: string, effects: string[]] {
  const brace = text.indexOf('{')
  if (brace === -1) return [text, []]
  const effects: string[] = []
  for (const word of text.slice(brace + 1, -1).split(' '))
    if (effects.length > 0 && /^[0-9]/.test(word)) effects[effects.length - 1] += ` ${word}`
    else effects.push(word)
  return [text.slice(0, brace), effects]
}

/**
 * Every atom of `doc` in ticks, for any family: the played bars in play order (repeats and voltas
 * unrolled), in each the voices as written, their beats, the notes of each beat. Rests are left
 * out; a tied note is kept with `tie`. A chart has no atoms. Throws only when `doc` has no timeline;
 * a played bar of `t` that `doc` does not have (a timeline of another song) is left out.
 * `toMusic` and `keyboardMusic` stay the music of their families; this is the common view.
 */
export function atomMusic(doc: SongDoc<unknown>, t: SongTimeline = songTimeline(doc)): AtomNote[] {
  const kind = doc.track.family
  const family = (
    kind === 'fretted' ? FRETTED : kind === 'keyboard' ? KEYBOARD : opaqueFamily(kind)
  ) as SongFamily<unknown, unknown>
  const facts = family.facts(doc.track)
  const out: AtomNote[] = []
  for (const b of t.bars) {
    // A timeline of another song: a played bar this one does not have is left out.
    const bar = doc.sections[b.section]?.bars[b.bar]
    if (bar === undefined) continue
    bar.voices.forEach((voice, vi) => {
      let onset = b.start
      voice.forEach((beat, ki) => {
        const beatEffects = family.printBeatEffects(beat)
        beat.notes.forEach((n, ni) => {
          const [atom, effects] = splitPrint(family.printNote(n, facts, []))
          const pitch =
            kind === 'fretted'
              ? pitchOf(n as TabNote, doc.track)
              : kind === 'keyboard'
                ? keyPitchOf(n as KeyNote)
                : undefined
          const tie = kind !== 'fretted' && kind !== 'keyboard' ? false : (n as TabNote | KeyNote).tie === true
          out.push({
            onset,
            dur: beat.dur,
            voice: voiceOf(doc.track, bar, vi),
            atom,
            ...(effects.length ? { effects } : {}),
            ...(beatEffects.length ? { beatEffects } : {}),
            ...(pitch === undefined ? {} : { pitch }),
            ...(tie ? { tie: true as const } : {}),
            at: { section: b.section, bar: b.bar, voice: vi, beat: ki, note: ni },
          })
        })
        onset += beat.dur
      })
    })
  }
  return out
}
