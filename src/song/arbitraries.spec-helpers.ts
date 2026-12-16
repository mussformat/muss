import fc from 'fast-check'

import type { Chord } from '../theory/chord'
import { chordArb } from '../theory/arbitraries.spec-helpers'
import type { Key } from '../theory/key'
import type { Step } from '../theory/pitch'
import type { Meter } from '../time/meter'
import { barTicks } from '../time/meter'
import { embed } from './project'
import type {
  ChordMark,
  SongBar,
  SongBeat,
  SongDoc,
  SongExtraBlock,
  SongMeta,
  SongSection,
  TabEffect,
  TabNote,
  WorkDoc,
} from './types'
import { DYNAMICS, HAIRPINS } from './types'

/** The 24 keys, one spelling each (as in the drills' `KEYS`): a file's `key:` is any of them. */
const KEYS: readonly Key[] = (['major', 'minor'] as const).flatMap((mode) =>
  (mode === 'major'
    ? ['C', 'Db', 'D', 'Eb', 'E', 'F', 'Gb', 'G', 'Ab', 'A', 'Bb', 'B']
    : ['C', 'C#', 'D', 'Eb', 'E', 'F', 'F#', 'G', 'G#', 'A', 'Bb', 'B']
  ).map((t): Key => ({
    tonic: { step: t[0] as Step, alter: t[1] === 'b' ? -1 : t[1] === '#' ? 1 : 0 },
    mode,
  })),
)

/**
 * A random VALID `SongDoc` for the properties:
 * tab and chart, seven meters, meter/tempo/strum/swing changes (also on a section's first bar — the
 * shape of a fragment), one or two voices, triplet groups, every effect, unknown effects, brush and
 * pick, ties (also over a bar line), chords (any spellable symbol, `N.C.`), repeats (whole section,
 * in the middle, `:|xN`) and voltas, multi-bar strums, a form that repeats sections, every new meta
 * key, section attributes, unknown keys, attributes and blocks, names with `"` `\` `#` and emoji.
 * Not a spec: no tests here.
 */

const METERS: readonly Meter[] = [
  { num: 4, den: 4 },
  { num: 3, den: 4 },
  { num: 6, den: 8 },
  { num: 2, den: 4 },
  { num: 5, den: 4 },
  { num: 7, den: 8 },
  { num: 12, den: 8 },
]
/** Units that fill any bar of n·480 ticks: plain, dotted, whole triplet groups. */
const UNITS: readonly (readonly number[])[] = [
  [3840],
  [1920],
  [960],
  [480],
  [240],
  [120],
  [60],
  [1440],
  [720],
  [360],
  [320, 320, 320],
  [160, 160, 160],
  [640, 320],
  [1680],
  [840],
]
const STRUMS: Readonly<Record<string, readonly string[]>> = {
  '4/4': ['D-DU-UDU', '>DDDD', 'pimamima', 'D-DU-UDU|DUDUDUDU'],
  '3/4': ['DDU', 'p-i-m-', 'DDU|D-U|x-x'],
  '6/8': ['pimami', 'D-UD-U', 'pimami|D-UD-U'],
  '2/4': ['DU', 'D-DU'],
  '5/4': ['DDDDD'],
  '7/8': ['DUDUDUD'],
  '12/8': ['DUUDUUDUUDUU'],
}
const SWINGS = [0.5, 0.6, 0.67, 0.75]
const ROLES = ['verse', 'chorus', 'intro', 'riff', 'mystery']
const EFFECTS: readonly TabEffect[] = [
  { kind: 'legato' },
  { kind: 'slide' },
  { kind: 'bend', semitones: 0.5 },
  { kind: 'bend', semitones: 2, release: true },
  { kind: 'vibrato' },
  { kind: 'harmonic' },
  { kind: 'palmMute' },
  { kind: 'letRing' },
]

/** A deterministic pool of spellable chords (any type, roots with up to two accidentals). */
const CHORDS: readonly Chord[] = JSON.parse(
  JSON.stringify(fc.sample(chordArb(), { numRuns: 300, seed: 11 })),
) as Chord[]

const text = fc
  .string({
    unit: fc.constantFrom('a', 'Z', ' ', '#', '/', '"', '\\', 'é', '♯', ':', '=', '|', '{', '😀'),
    minLength: 1,
    maxLength: 12,
  })
  .map((s) => s.trim())
  .filter((s) => s.length > 0)

/** A line of an unknown block: never a comment, never a keyword line. */
const blockLine = text.filter((s) => !s.startsWith('#'))

interface Params {
  readonly seed: number
  readonly kind: 'tab' | 'chart'
  readonly meter: Meter
  readonly tempo: number
  readonly title: string
  readonly source: string
  readonly name?: string | undefined
  readonly extraKey?: string | undefined
  readonly extraVal: string
  readonly blocks: readonly SongExtraBlock[]
}

export const songParamsArb: fc.Arbitrary<Params> = fc.record({
  seed: fc.integer(),
  kind: fc.constantFrom('tab' as const, 'chart' as const),
  meter: fc.constantFrom(...METERS),
  tempo: fc.integer({ min: 20, max: 400 }),
  title: text,
  source: text,
  name: fc.option(text, { nil: undefined }),
  extraKey: fc.option(fc.constantFrom('difficulty', 'album', 'year-x'), { nil: undefined }),
  extraVal: text,
  blocks: fc.array(
    fc.record({
      word: fc.constantFrom('words', 'fingerings', 'notes-x'),
      head: fc.option(text, { nil: '' }),
      lines: fc.array(blockLine, { maxLength: 3 }),
    }),
    { maxLength: 2 },
  ),
})

function fill(total: number, pick: (n: number) => number): number[] {
  const out: number[] = []
  let left = total
  while (left > 0) {
    const fits = UNITS.filter((u) => u.reduce((a, b) => a + b, 0) <= left)
    const u = fits[pick(fits.length)]!
    out.push(...u)
    left -= u.reduce((a, b) => a + b, 0)
  }
  return out
}

const key = (m: Meter) => `${m.num}/${m.den}`

export function buildSong(p: Params): SongDoc {
  let s = p.seed >>> 0
  const rnd = () => {
    s = (s + 0x6d2b79f5) | 0
    let t = Math.imul(s ^ (s >>> 15), 1 | s)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const pick = (n: number) => Math.floor(rnd() * n)
  const chance = (q: number) => rnd() < q
  const chord = (): Chord | null => (chance(0.1) ? null : CHORDS[pick(CHORDS.length)]!)
  const sections: SongSection[] = []
  const nSec = 1 + pick(3)
  for (let si = 0; si < nSec; si++) {
    let meter: Meter = p.meter
    const nBars = 1 + pick(6)
    const bars: SongBar[] = []
    // 0 plain, 1 the whole section repeats, 2 voltas at the end, 3 a repeat in the middle,
    // 4 two repeats without `|:` (the second starts right after the first).
    const shape = pick(5)
    const times = 2 + pick(3)
    const r = pick(nBars)
    const e = r + pick(nBars - r)
    const voltas = shape === 3 && e > r && e + 1 < nBars && chance(0.5)
    const k = Math.max(1, r)
    /** A bar a repeat can jump back to without `|:` (no tie may lead into it). */
    const impliedStart = (bi: number) => shape === 4 && nBars >= 2 && bi === k
    const flags = (bi: number): Partial<SongBar> => {
      if (shape === 4 && nBars >= 2)
        return bi === k - 1 ? { repeatEnd: times } : bi === nBars - 1 ? { repeatEnd: 2 } : {}
      if (shape === 1)
        return {
          ...(bi === 0 ? { repeatStart: true } : {}),
          ...(bi === nBars - 1 ? { repeatEnd: times } : {}),
        }
      if (shape === 2 && nBars >= 3)
        return bi === 0
          ? { repeatStart: true }
          : bi === nBars - 2
            ? { ending: [1], repeatEnd: 2 }
            : bi === nBars - 1
              ? { ending: [2] }
              : {}
      if (shape !== 3) return {}
      const inside = Array.from({ length: times - 1 }, (_, k) => k + 1)
      return {
        ...(bi === r ? { repeatStart: true } : {}),
        ...(voltas && bi === e ? { ending: inside } : {}),
        ...(bi === e ? { repeatEnd: times } : {}),
        ...(voltas && bi === e + 1 ? { ending: [times] } : {}),
      }
    }
    const sectionStrum = p.kind === 'chart' && chance(0.7)
    let carried: SongBeat | undefined
    for (let bi = 0; bi < nBars; bi++) {
      const flag = flags(bi)
      // Explicit attributes, also on the first bar (a fragment carries the ones in effect there).
      let barMeter: Meter | undefined
      if (chance(bi === 0 ? 0.2 : 0.15)) barMeter = METERS[pick(METERS.length)]!
      if (barMeter) meter = barMeter
      const total = barTicks(meter)
      const tempo = chance(0.1) ? 20 + pick(381) : undefined
      const swing = chance(0.1) ? SWINGS[pick(SWINGS.length)] : undefined
      const extra = chance(0.05) ? { cue: 'up' } : undefined
      // A change of key, a dynamic, a hairpin — by the positional rule like the tempo.
      const marks = {
        ...(chance(0.08)
          ? { key: chance(0.2) ? ('none' as const) : KEYS[pick(KEYS.length)]! }
          : {}),
        ...(chance(0.15) ? { dyn: DYNAMICS[pick(DYNAMICS.length)]! } : {}),
        ...(chance(0.1) ? { hairpin: HAIRPINS[pick(HAIRPINS.length)]! } : {}),
      }
      let bar: SongBar
      if (p.kind === 'chart') {
        const slots = [1, 2, 3, 4, 6].filter((n) => total % n === 0)
        const n = slots[pick(slots.length)]!
        const chords: ChordMark[] = Array.from({ length: n }, (_, k) => k)
          .filter((k) => k === 0 || chance(0.5))
          .filter((k) => k > 0 || bi === 0 || chance(0.8))
          .map((k) => ({ at: (k * total) / n, chord: chord() }))
        const needStrum = barMeter !== undefined || (bi === 0 && !sectionStrum)
        const strum =
          needStrum || chance(0.1)
            ? STRUMS[key(meter)]![pick(STRUMS[key(meter)]!.length)]
            : undefined
        bar = {
          ...flag,
          ...(barMeter ? { meter: barMeter } : {}),
          ...(tempo ? { tempo } : {}),
          ...(strum ? { strum } : {}),
          ...(swing === undefined ? {} : { swing }),
          ...marks,
          ...(chords.length > 0 ? { chords } : {}),
          voices: [],
          ...(extra ? { extra } : {}),
        }
      } else {
        const nVoices = chance(0.2) ? 2 : 1
        const voices: SongBeat[][] = []
        const chords: ChordMark[] = []
        for (let v = 0; v < nVoices; v++) {
          const durs = fill(total, pick)
          let onset = 0
          // A tie over the bar line: voice 1, never into a bar a repeat or volta can jump to.
          let prev: SongBeat | undefined =
            v === 0 && !flag.repeatStart && !flag.ending && !impliedStart(bi) ? carried : undefined
          voices.push(
            durs.map((dur) => {
              const nNotes = chance(0.1) ? 0 : chance(0.2) ? 2 + pick(2) : 1
              const strings = new Set<number>()
              while (strings.size < nNotes) strings.add(pick(6))
              let notes: TabNote[] = [...strings]
                .sort((a, b) => a - b)
                .map((string) => {
                  const dead = chance(0.05)
                  const fx: TabEffect[] = []
                  if (chance(0.3))
                    for (const e of EFFECTS)
                      if (chance(0.25) && !(e.kind === 'bend' && fx.some((f) => f.kind === 'bend')))
                        fx.push(e)
                  if (chance(0.03)) fx.push({ kind: 'unknown', text: 'tap' })
                  if (chance(0.03)) fx.push({ kind: 'unknown', text: 'zz 3' })
                  return {
                    string,
                    fret: dead && chance(0.5) ? 0 : pick(23),
                    ...(dead ? { dead: true as const } : {}),
                    ...(chance(0.05) ? { ghost: true as const } : {}),
                    ...(chance(0.05) ? { accent: true as const } : {}),
                    ...(chance(0.05) ? { velocity: 1 + pick(127) } : {}),
                    ...(fx.length > 0 ? { effects: fx } : {}),
                  }
                })
              // A tie continues the same note of the previous beat.
              const held = prev?.notes[0]
              if (held && chance(0.15))
                notes = [{ string: held.string, fret: held.fret, tie: true }]
              const brush =
                notes.length > 1 && chance(0.2)
                  ? chance(0.5)
                    ? ('down' as const)
                    : ('up' as const)
                  : undefined
              const pk = notes.length > 0 && chance(0.1) ? ('up' as const) : undefined
              if (v === 0 && chance(0.15) && !chords.some((c) => c.at === onset))
                chords.push({ at: onset, chord: chord() })
              onset += dur
              const beat: SongBeat = {
                dur,
                notes,
                ...(brush ? { brush } : {}),
                ...(pk ? { pick: pk } : {}),
              }
              prev = beat
              return beat
            }),
          )
          if (v === 0) carried = prev
        }
        bar = {
          ...flag,
          ...(barMeter ? { meter: barMeter } : {}),
          ...(tempo ? { tempo } : {}),
          ...(swing === undefined ? {} : { swing }),
          ...marks,
          ...(chords.length > 0 ? { chords: chords.sort((a, b) => a.at - b.at) } : {}),
          voices,
          ...(extra ? { extra } : {}),
        }
      }
      bars.push(bar)
    }
    sections.push({
      id: `s${si}`,
      ...(p.name === undefined ? {} : { name: p.name }),
      ...(chance(0.3) ? { role: ROLES[pick(ROLES.length)]! } : {}),
      ...(chance(0.2) ? { ring: true as const } : {}),
      ...(sectionStrum ? { strum: STRUMS[key(p.meter)]![0]! } : {}),
      ...(chance(0.2) ? { swing: SWINGS[pick(SWINGS.length)]! } : {}),
      ...(chance(0.2)
        ? {
            origin: {
              song: 'other-song',
              rev: 'abc123',
              section: 'verse',
              occurrence: 1 + pick(3),
              bar: pick(8),
            },
          }
        : {}),
      bars,
      ...(chance(0.1) ? { extra: chance(0.5) ? { mood: 'calm' } : { loud: '' } } : {}),
    })
  }
  const meta: SongMeta = {
    title: p.title,
    ...(chance(0.3)
      ? { titles: { 'en-gb': 'The House of the Rising Sun', 'en-us': 'Rising Sun' } }
      : {}),
    ...(chance(0.7) ? { composer: 'X' } : { artist: 'Y' }),
    ...(chance(0.5) ? { arranger: 'Example Arranger' } : {}),
    license: 'CC0-1.0',
    source: p.source,
    ...(chance(0.3) ? { status: chance(0.5) ? ('draft' as const) : ('published' as const) } : {}),
    ...(chance(0.3) ? { level: 1 + pick(3) } : {}),
    ...(chance(0.2)
      ? {
          origin: [
            { song: 'a-song', rev: 'ff00' },
            { song: 'b', rev: '1' },
          ].slice(0, 1 + pick(2)),
        }
      : {}),
    ...(p.extraKey ? { extra: { [p.extraKey]: p.extraVal } } : {}),
  }
  return {
    formatVersion: 1,
    id: 'prop-song',
    arrangement: p.kind === 'chart' ? 'chords' : 'tab',
    notation: p.kind === 'chart' ? 'chart' : 'notes',
    meta,
    tempo: p.tempo,
    meter: p.meter,
    ...(chance(0.5) ? { key: KEYS[pick(KEYS.length)]! } : {}),
    track: {
      id: 'guitar',
      family: 'fretted',
      instrument: 'guitar-6-std',
      tuning: [
        { step: 'E', alter: 0, octave: 2 },
        { step: 'A', alter: 0, octave: 2 },
        { step: 'D', alter: 0, octave: 3 },
        { step: 'G', alter: 0, octave: 3 },
        { step: 'B', alter: 0, octave: 3 },
        { step: 'E', alter: 0, octave: 4 },
      ],
      capo: 0,
      frets: 22,
      ...(chance(0.1) ? { extra: { gauge: '10-46' } } : {}),
    },
    sections,
    // Sections come back in the form (a refrain), up to two more entries.
    form: [
      ...sections.map((x) => x.id),
      ...Array.from(
        { length: chance(0.3) ? 1 + pick(2) : 0 },
        () => sections[pick(sections.length)]!.id,
      ),
    ],
    ...(p.blocks.length > 0
      ? { extraBlocks: p.blocks.map((b) => ({ word: b.word, head: b.head, lines: [...b.lines] })) }
      : {}),
  }
}

/** Arbitrary valid songs (as `muss` has them: `mussSong`). */
export const songArb: fc.Arbitrary<SongDoc> = songParamsArb.map((p) => mussSong(buildSong(p)))

/** A follower of the generated work: which sections it writes, and whom it follows. */
interface FollowerParams {
  /** Per section of the leader (cycled): written (`true`) or inherited. */
  readonly writes: readonly boolean[]
  /** Follows the previous follower (a chain) rather than the base. */
  readonly chain: boolean
}

/** A generated song as `muss` has it: origins name an arrangement. */
export function mussSong(song: SongDoc): SongDoc {
  const meta = song.meta
  const arr = <R extends { readonly arrangement?: string }>(r: R): R => ({
    ...r,
    arrangement: r.arrangement ?? 'tab',
  })
  return {
    ...song,
    meta: { ...meta, ...(meta.origin ? { origin: meta.origin.map(arr) } : {}) },
    sections: song.sections.map((x) => (x.origin ? { ...x, origin: arr(x.origin) } : x)),
  }
}

/**
 * A random VALID `WorkDoc`: a generated song as the base arrangement and up to three
 * followers on its skeleton — each writes some sections (the notes moved a fret down, the frames
 * kept: alignment) and inherits the rest along `follows`, the leader of a chain or the base.
 * Not a spec: no tests here.
 */
export function buildWork(song: SongDoc, followers: readonly FollowerParams[]): WorkDoc<TabNote> {
  const base = embed(song)
  const lower = (n: TabNote): TabNote => ({ ...n, fret: n.fret === 0 ? 0 : n.fret - 1 })
  const arrangements = [...base.arrangements]
  followers.forEach((f, i) => {
    const leader = f.chain ? arrangements.at(-1)! : arrangements[0]!
    let sections = song.sections.filter((_, si) => f.writes[si % f.writes.length])
    if (sections.length === 0) sections = song.sections.slice(0, 1)
    arrangements.push({
      id: `f${i + 1}`,
      track: song.track.id,
      notation: song.notation,
      follows: leader.id,
      sections: sections.map((s): SongSection => ({
        id: s.id,
        ...(s.ring ? { ring: true as const } : {}),
        ...(s.strum === undefined ? {} : { strum: s.strum }),
        bars: s.bars.map((b) => ({
          ...b,
          voices: b.voices.map((v) => v.map((beat) => ({ ...beat, notes: beat.notes.map(lower) }))),
        })),
      })),
    })
  })
  return { ...base, arrangements }
}

export const workArb: fc.Arbitrary<WorkDoc<TabNote>> = fc
  .tuple(
    songArb,
    fc.array(
      fc.record({
        writes: fc.array(fc.boolean(), { minLength: 1, maxLength: 3 }),
        chain: fc.boolean(),
      }),
      { maxLength: 3 },
    ),
  )
  .map(([song, followers]) => buildWork(song, followers))
