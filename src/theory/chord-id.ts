import type { Chord } from './chord'
import { isSpellable } from './chord'
import { isChordTypeId } from './chord-types'
import type { Alter, PitchClass, Step } from './pitch'

/**
 * ASCII id of a chord for ids and URLs:
 *
 *     id    := root ( '-' typeId )? ( '_' root )?
 *     root  := [A-G] ( 'sharp' | 'sharpsharp' | 'b' | 'bb' )?
 *
 * `C#m7/G#` → `Csharp-m7_Gsharp`, `Bb7` → `Bb-7`, `C` → `C`. Reversible through the model, not
 * character by character: the type is a table key, so `sus` never turns into `#u#`. Roots are
 * always international letters (never `H`); a sharp is `sharp`, not `s`, because `As`/`Es` read as
 * A♭/E♭ to German and Russian classical readers.
 *
 * Canonical ids stay unique after lowercasing (files on macOS and Windows). The decoder is strict:
 * anything that is not exactly a canonical id gives `null` — no guessing; so does an unspellable
 * chord (`Cb-dim7`).
 */
export function chordToId(chord: Chord): string {
  const type = chord.type === 'maj' ? '' : `-${chord.type}`
  const bass = chord.bass === undefined ? '' : `_${rootToId(chord.bass)}`
  return rootToId(chord.root) + type + bass
}

export function chordFromId(id: string): Chord | null {
  const match = ID.exec(id)
  if (!match) return null
  const [, rootStep, rootAcc, type, bassStep, bassAcc] = match
  if (type === 'maj') return null
  const typeId = type ?? 'maj'
  if (!isChordTypeId(typeId)) return null
  const root = pitchClass(rootStep as Step, rootAcc)
  const chord: Chord =
    bassStep === undefined
      ? { root, type: typeId }
      : { root, type: typeId, bass: pitchClass(bassStep as Step, bassAcc) }
  return isSpellable(chord) ? chord : null
}

const ACCIDENTAL = '(sharpsharp|sharp|bb|b)?'
const ID = new RegExp(`^([A-G])${ACCIDENTAL}(?:-([a-z0-9]+))?(?:_([A-G])${ACCIDENTAL})?$`)

const ACCIDENTAL_IDS: Readonly<Record<string, Alter>> = { sharpsharp: 2, sharp: 1, b: -1, bb: -2 }

function pitchClass(step: Step, accidental: string | undefined): PitchClass {
  return { step, alter: accidental === undefined ? 0 : (ACCIDENTAL_IDS[accidental] as Alter) }
}

export function rootToId(pc: PitchClass): string {
  const sign = pc.alter > 0 ? 'sharp' : 'b'
  return pc.step + sign.repeat(Math.abs(pc.alter))
}
