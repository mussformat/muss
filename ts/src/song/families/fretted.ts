import type { AtomScan, FamilyIssues, NoteStrength, RawEffect, SongFamily } from '../family'
import { printStrength, readStrength, STRENGTH_KEYS } from '../family'
import type { SongBeat, TabEffect, TabNote } from '../types'
import { TAB_EFFECT_ORDER } from '../types'

/**
 * The `fretted` family: the atom is a POSITION — `fret.string` or `x.string` (a dead
 * note), the tab label 1 is the highest string; the pitch follows from the tuning and the capo, so
 * there is one source of truth for it. Note techniques `h sl b br v nh pm lr t x g`; beat techniques
 * `bd bu sd su` (brush and pick strokes).
 */

/** What the atom needs from the track. */
export interface FrettedTrack {
  readonly strings: number
}

/** Tab label (1 = highest string) → physical index (0 = bass), and back: the ONE pair. */
export function stringIndex(label: number, strings: number): number {
  return strings - label
}
export function stringLabelOf(index: number, strings: number): number {
  return strings - index
}

/** Frequent slips → what was probably meant. */
// Maps, not records: an effect key is the author's text (`{constructor}` is not a key here).
const EFFECT_HINTS: ReadonlyMap<string, string> = new Map([
  ['p', 'h'],
  ['ho', 'h'],
  ['po', 'h'],
  ['s', 'sl'],
  ['bend', 'b'],
  ['vib', 'v'],
  ['PM', 'pm'],
  ['harm', 'nh'],
  ['let', 'lr'],
])
const NOTE_KEYS: ReadonlyMap<string, TabEffect['kind']> = new Map([
  ['h', 'legato'],
  ['sl', 'slide'],
  ['v', 'vibrato'],
  ['nh', 'harmonic'],
  ['pm', 'palmMute'],
  ['lr', 'letRing'],
])
const KIND_KEYS: ReadonlyMap<TabEffect['kind'], string> = new Map(
  [...NOTE_KEYS].map(([k, v]) => [v, k]),
)
const BEAT_KEYS: ReadonlySet<string> = new Set(['bd', 'bu', 'sd', 'su'])
const ALL_KEYS = [
  'h',
  'sl',
  'b',
  'br',
  'v',
  'pm',
  'lr',
  'nh',
  't',
  'x',
  'g',
  'acc',
  'vel',
  'bd',
  'bu',
  'sd',
  'su',
]

/** A known key one edit away (`pmm` → `pm`). */
function nearKey(key: string): string | undefined {
  const near = (a: string, b: string) => {
    if (Math.abs(a.length - b.length) > 1) return false
    let i = 0
    while (i < a.length && a[i] === b[i]) i++
    return (
      a.slice(i + 1) === b.slice(i + 1) ||
      a.slice(i + 1) === b.slice(i) ||
      a.slice(i) === b.slice(i + 1)
    )
  }
  return ALL_KEYS.find((k) => k.length > 1 && near(key, k))
}

const isDigit = (c: string | undefined): boolean => c !== undefined && c >= '0' && c <= '9'

/** Canonical rank of an effect: the modelled order, unknown ones last. */
export function effectRank(e: TabEffect): number {
  const i = TAB_EFFECT_ORDER.indexOf(e.kind)
  return i === -1 ? TAB_EFFECT_ORDER.length : i
}

export function compareEffects(a: TabEffect, b: TabEffect): number {
  const r = effectRank(a) - effectRank(b)
  if (r !== 0 || a.kind !== 'unknown' || b.kind !== 'unknown') return r
  return a.text < b.text ? -1 : a.text > b.text ? 1 : 0
}

function readNote(
  scan: AtomScan,
  strings: number,
  io: FamilyIssues,
): { note: TabNote; beatEffects: RawEffect[] } {
  const { text: t, at, end, effects: fx } = scan
  let i = at
  let fret: number
  let dead = false
  if (t[i] === 'x') {
    dead = true
    fret = 0
    i++
  } else {
    if (!isDigit(t[i])) io.fail('bad-note', at)
    const s = i
    while (isDigit(t[i])) i++
    const digits = t.slice(s, i)
    fret = Number(digits)
    if (digits.length > 2) io.fail('bad-fret', at, i, { limit: 99 })
  }
  if (t[i] !== '.') io.fail('bad-note', at, i + 1, undefined, `${fret}.1`)
  i++
  const ls = i
  while (isDigit(t[i])) i++
  if (i === ls) io.fail('bad-note', at, i + 1)
  // At most two digits: every number of the format fits any reader's integers.
  if (i - ls > 2) io.fail('bad-note', at, i)
  const label = Number(t.slice(ls, i))
  if (label < 1 || label > strings) io.fail('no-such-string', ls, i, { string: label, strings })
  if (i < end) io.fail('unexpected-char', i)
  let tie = false
  let ghost = false
  const effects: TabEffect[] = []
  const beatEffects: RawEffect[] = []
  const seen = new Set<string>()
  let strength: NoteStrength = {}
  for (const f of fx) {
    if (seen.has(f.key)) io.fail('duplicate-effect', f.at, f.end, { effect: f.key })
    seen.add(f.key)
    if (BEAT_KEYS.has(f.key)) {
      beatEffects.push(f)
      continue
    }
    if (STRENGTH_KEYS.has(f.key)) {
      strength = { ...strength, ...readStrength(f, io) }
      continue
    }
    const kind = NOTE_KEYS.get(f.key)
    const known = kind !== undefined || ['t', 'x', 'g', 'b', 'br'].includes(f.key)
    if (known && f.key !== 'b' && f.key !== 'br' && f.args.length > 0)
      io.fail('bad-effect', f.at, f.end, { effect: f.key })
    switch (f.key) {
      case 't':
        tie = true
        continue
      case 'x':
        if (dead) io.fail('duplicate-effect', f.at, f.end, { effect: 'x' })
        dead = true
        continue
      case 'g':
        ghost = true
        continue
      case 'b':
      case 'br': {
        const n = f.args[0]
        if (f.args.length !== 1 || n === undefined || !(n > 0 && n <= 4) || (n * 2) % 1 !== 0)
          io.fail('bad-bend', f.at, f.end, undefined, `${f.key} 1`)
        effects.push({
          kind: 'bend',
          semitones: n,
          ...(f.key === 'br' ? { release: true as const } : {}),
        })
        continue
      }
    }
    if (kind !== undefined) {
      effects.push({ kind } as TabEffect)
      continue
    }
    // `x-…` is an extension: kept silently; anything else unknown is warned.
    if (!f.key.startsWith('x-'))
      io.warn(
        'unknown-effect',
        f.at,
        f.end,
        { effect: f.key },
        EFFECT_HINTS.get(f.key) ?? nearKey(f.key),
      )
    effects.push({ kind: 'unknown', text: [f.key, ...f.args].join(' ') })
  }
  if (effects.filter((e) => e.kind === 'bend').length > 1)
    io.fail('duplicate-effect', at, scan.after, { effect: 'b' })
  effects.sort(compareEffects)
  const note: TabNote = {
    string: stringIndex(label, strings),
    fret,
    ...(tie ? { tie: true as const } : {}),
    ...(dead ? { dead: true as const } : {}),
    ...(ghost ? { ghost: true as const } : {}),
    ...strength,
    ...(effects.length > 0 ? { effects } : {}),
  }
  return { note, beatEffects }
}

function noteEffects(n: TabNote): string[] {
  const fx: string[] = []
  if (n.tie) fx.push('t')
  if (n.dead && n.fret !== 0) fx.push('x')
  if (n.ghost) fx.push('g')
  fx.push(...printStrength(n))
  for (const e of n.effects ?? []) {
    if (e.kind === 'bend') fx.push(`${e.release ? 'br' : 'b'} ${e.semitones}`)
    else if (e.kind === 'unknown') fx.push(e.text)
    else fx.push(KIND_KEYS.get(e.kind)!)
  }
  return fx
}

export const FRETTED: SongFamily<TabNote, FrettedTrack> = {
  id: 'fretted',
  facts: (track) => ({ strings: track.tuning.length > 0 ? track.tuning.length : 6 }),
  trackKeys: ['tuning', 'capo', 'frets'],
  startsNote: (t, at) => isDigit(t[at]) || (t[at] === 'x' && t[at + 1] === '.'),
  note: (scan, track, io) => readNote(scan, track.strings, io),
  isBeatEffect: (key) => BEAT_KEYS.has(key),
  beat(notes, effects, [at, end], track, io) {
    notes.sort((a, b) => a.string - b.string)
    for (let k = 1; k < notes.length; k++)
      if (notes[k]!.string === notes[k - 1]!.string)
        io.fail('string-twice', at, end, {
          string: stringLabelOf(notes[k]!.string, track.strings),
        })
    let brush: 'down' | 'up' | undefined
    let pick: 'down' | 'up' | undefined
    for (const f of effects) {
      if (f.args.length > 0) io.fail('bad-effect', f.at, f.end, { effect: f.key })
      if (f.key === 'bd' || f.key === 'bu') {
        if (brush) io.fail('duplicate-effect', f.at, f.end, { effect: f.key })
        brush = f.key === 'bd' ? 'down' : 'up'
      } else {
        if (pick) io.fail('duplicate-effect', f.at, f.end, { effect: f.key })
        pick = f.key === 'sd' ? 'down' : 'up'
      }
    }
    return { notes, ...(brush ? { brush } : {}), ...(pick ? { pick } : {}) }
  },
  printNote(n, track, beatEffects) {
    const fx = [...noteEffects(n), ...beatEffects]
    const fret = n.dead && n.fret === 0 ? 'x' : String(n.fret)
    return `${fret}.${stringLabelOf(n.string, track.strings)}${fx.length > 0 ? `{${fx.join(' ')}}` : ''}`
  },
  continues: (n, p) => p.string === n.string && p.fret === n.fret,
  noteArgs: (n, track) => ({ string: stringLabelOf(n.string, track.tuning.length), fret: n.fret }),
  printBeatEffects(beat: SongBeat<TabNote>) {
    const fx: string[] = []
    if (beat.brush) fx.push(beat.brush === 'down' ? 'bd' : 'bu')
    if (beat.pick) fx.push(beat.pick === 'down' ? 'sd' : 'su')
    return fx
  },
}
