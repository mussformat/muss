import { midi } from '../../theory/pitch'
import type { AtomScan, FamilyIssues, NoteStrength, RawEffect, SongFamily } from '../family'
import { printStrength, readStrength, STRENGTH_KEYS } from '../family'
import type { KeyNote, SongBeat, SongTrack } from '../types'
import { parsePitch, printPitch } from '../values'

/**
 * The `keyboard` family: the atom is the SOUNDING pitch, spelled
 * (`F#4`, `Bb2`, `C-1`: the spelling is kept, `F#4` is not `Gb4`). The voices are the hands —
 * `rh lh` and, for a second voice in a hand, `rh2 lh2`; `voices:` is required. Note techniques:
 * `t` (tie), `f N` (finger 1–5), `st` (staccato), `g` (ghost); beat technique `roll` (an arpeggiated
 * chord). Anything else — the pedal too — is an ignorable addition: kept as written, warned.
 *
 * A module of the format with its tests and corpus; `DEFAULT_FAMILIES` does not register it, so a
 * guitar-only product leaves it out of its bundle.
 */

export type { KeyNote }

/** What the atoms need from the track: the instrument's range (MIDI), when known. */
export interface KeyboardTrack {
  readonly range?: readonly [low: number, high: number]
}

/** Instruments of the content registry with a known range (MIDI): `piano-88` is A0…C8. */
const RANGES: ReadonlyMap<string, readonly [number, number]> = new Map([['piano-88', [21, 108]]])

/**
 * The range (MIDI) of an instrument whose range the reader checks (§6.2): `piano-88` is A0…C8 —
 * the only one; the registry (`instrument`) knows more, the reader does not use it.
 */
export function keyboardRange(instrument: string): readonly [number, number] | undefined {
  return RANGES.get(instrument)
}

const HANDS: readonly string[] = ['rh', 'lh', 'rh2', 'lh2']
const NOTE_KEYS: ReadonlySet<string> = new Set(['t', 'f', 'st', 'g'])

/** MIDI number → a spelling for messages (sharps). */
function nameOf(n: number): string {
  const names = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B']
  return `${names[n % 12]}${Math.floor(n / 12) - 1}`
}

function readNote(
  scan: AtomScan,
  track: KeyboardTrack,
  io: FamilyIssues,
): { note: KeyNote; beatEffects: RawEffect[] } {
  const { text, at, end } = scan
  const pitch = parsePitch(text.slice(at, end))
  if (!pitch) io.fail('bad-note', at, end, undefined, 'C4')
  const m = midi(pitch)
  if (track.range && (m < track.range[0] || m > track.range[1]))
    io.fail('pitch-out-of-range', at, end, {
      pitch: printPitch(pitch),
      low: nameOf(track.range[0]),
      high: nameOf(track.range[1]),
    })
  let tie = false
  let staccato = false
  let ghost = false
  let finger: number | undefined
  const effects: string[] = []
  const beatEffects: RawEffect[] = []
  const seen = new Set<string>()
  let strength: NoteStrength = {}
  for (const f of scan.effects) {
    if (seen.has(f.key)) io.fail('duplicate-effect', f.at, f.end, { effect: f.key })
    seen.add(f.key)
    if (f.key === 'roll') {
      beatEffects.push(f)
      continue
    }
    if (STRENGTH_KEYS.has(f.key)) {
      strength = { ...strength, ...readStrength(f, io) }
      continue
    }
    if (!NOTE_KEYS.has(f.key)) {
      // `x-…` is an extension: kept silently.
      if (!f.key.startsWith('x-')) io.warn('unknown-effect', f.at, f.end, { effect: f.key })
      effects.push([f.key, ...f.args].join(' '))
      continue
    }
    if (f.key === 'f') {
      const n = f.args[0]
      if (f.args.length !== 1 || n === undefined || !Number.isInteger(n) || n < 1 || n > 5)
        io.fail('bad-finger', f.at, f.end, { finger: f.args.join(' ') }, 'f 1')
      finger = n
      continue
    }
    if (f.args.length > 0) io.fail('bad-effect', f.at, f.end, { effect: f.key })
    if (f.key === 't') tie = true
    else if (f.key === 'st') staccato = true
    else ghost = true
  }
  const note: KeyNote = {
    pitch,
    ...(tie ? { tie: true as const } : {}),
    ...(finger === undefined ? {} : { finger }),
    ...(staccato ? { staccato: true as const } : {}),
    ...(ghost ? { ghost: true as const } : {}),
    ...strength,
    ...(effects.length > 0 ? { effects } : {}),
  }
  return { note, beatEffects }
}

function noteEffects(n: KeyNote): string[] {
  return [
    ...(n.tie ? ['t'] : []),
    ...(n.finger === undefined ? [] : [`f ${n.finger}`]),
    ...(n.staccato ? ['st'] : []),
    ...(n.ghost ? ['g'] : []),
    ...printStrength(n),
    ...(n.effects ?? []),
  ]
}

/** The sounding pitch (MIDI): the spelling apart, `B#3` sounds as `C4`. */
export function keyPitchOf(n: KeyNote): number {
  return midi(n.pitch)
}

export const KEYBOARD: SongFamily<KeyNote, KeyboardTrack> = {
  id: 'keyboard',
  facts: (track: SongTrack) => {
    const range = keyboardRange(track.instrument)
    return range ? { range } : {}
  },
  trackKeys: [],
  requiredTrackKeys: ['voices'],
  voiceLabels: HANDS,
  // A capital starts a pitch: `H4` is read and named (`bad-note`), not an unexpected character.
  startsNote: (t, at) => t[at] !== undefined && t[at] >= 'A' && t[at] <= 'Z',
  note: readNote,
  isBeatEffect: (key) => key === 'roll',
  beat(notes, effects, [at, end], _track, io) {
    // Canonical order: low to high; a pitch sounding twice is one key struck twice.
    notes.sort((a, b) => midi(a.pitch) - midi(b.pitch))
    for (let k = 1; k < notes.length; k++)
      if (midi(notes[k]!.pitch) === midi(notes[k - 1]!.pitch))
        io.fail('pitch-twice', at, end, { pitch: printPitch(notes[k]!.pitch) })
    // `roll` is the only beat technique, and the common reader refuses it twice.
    for (const f of effects)
      if (f.args.length > 0) io.fail('bad-effect', f.at, f.end, { effect: f.key })
    return { notes, ...(effects.length > 0 ? { effects: ['roll'] } : {}) }
  },
  printNote(n, _track, beatEffects) {
    const fx = [...noteEffects(n), ...beatEffects]
    return `${printPitch(n.pitch)}${fx.length > 0 ? `{${fx.join(' ')}}` : ''}`
  },
  continues: (n, p) => midi(p.pitch) === midi(n.pitch),
  noteArgs: (n) => ({ pitch: printPitch(n.pitch) }),
  printBeatEffects: (beat: SongBeat<KeyNote>) => [...(beat.effects ?? [])],
}
