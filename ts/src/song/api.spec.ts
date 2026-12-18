import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { instrument, instruments, midiRange, tuningOf } from '../instruments'
import { keyFromSignature, keySignature } from '../theory/key'
import type { Key } from '../theory/key'
import { midi } from '../theory/pitch'
import type { Meter } from '../time/meter'
import { atomMusic, splitPrint } from './atom-music'
import {
  ALLOWED_DURATIONS,
  checkTupletRuns,
  durationSpelling,
  NOTE_VALUES,
  SPELL_LIMIT,
  spellingTicks,
  spellTicks,
  TUPLETS,
  tupletTime,
} from './durations'
import { CORE_FAMILIES } from './families/core'
import { pitchOf } from './families/fretted-pitch'
import { keyboardRange, keyPitchOf } from './families/keyboard'
import { parseWork } from './parse-work'
import { arrangement } from './project'
import type { BarAttributes, BarContext } from './timeline'
import {
  applyBarAttributes,
  barAttributes,
  barContexts,
  sectionStart,
  songTimeline,
} from './timeline'
import type { KeyNote, SongBar, SongDoc, SongSection, TabNote, WorkDoc } from './types'
import { DYNAMICS, HAIRPINS } from './types'
import { parseKey, parsePitch, printKey, printPitch } from './values'

const OPTS = { families: CORE_FAMILIES }

/** Every valid work of the corpus and the samples, by path. */
const TEXTS: Readonly<Record<string, string>> = import.meta.glob<string>(
  ['../../../corpus/valid/*.muss', '../../../corpus/algebra/*.muss', '../../../samples/*.muss'],
  { eager: true, import: 'default', query: '?raw' },
)

const WORKS: readonly [string, WorkDoc][] = Object.entries(TEXTS)
  .filter(([path]) => !path.endsWith('.expected.muss'))
  .flatMap(([path, text]) => {
    const r = parseWork(text, OPTS)
    return r.ok ? [[path, r.work] as [string, WorkDoc]] : []
  })

const SONGS: readonly [string, SongDoc<unknown>][] = WORKS.flatMap(([path, work]) =>
  work.arrangements.flatMap((a) => {
    const doc = arrangement(work, a.id) as SongDoc<unknown> | undefined
    if (!doc) return []
    try {
      songTimeline(doc)
      return [[`${path} ${a.id}`, doc] as [string, SongDoc<unknown>]]
    } catch {
      return []
    }
  }),
)

const REGISTRY = Object.values(
  import.meta.glob<{ status: string; instruments: Record<string, unknown>[] }>(
    '../../../spec/instruments.json',
    { eager: true, import: 'default' },
  ),
)[0]!

const head = (meter = '4/4') =>
  `muss 1\n\nmeta\n  id: t\n  title: T\n  composer: Example\n  license: CC0-1.0\n  source: own\n  tempo: 120\n  meter: ${meter}\n\n`
const GUITAR = 'track g\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\n'

const isTuplet = (t: number) => durationSpelling(t)?.tuplet !== undefined

describe('spellTicks', () => {
  const s = (len: number, at = 0, unit = 0) => spellTicks(len, { at, unit })

  it('spells a length in tied durations on the grid', () => {
    expect(spellTicks(0)).toEqual([])
    expect(s(960)).toEqual([960])
    // An allowed length is one piece wherever it starts.
    expect(s(1440, 480, 960)).toEqual([1440])
    expect(s(320, 0, 960)).toEqual([320])
    // Cut at the beats it crosses.
    expect(s(2400, 480, 960)).toEqual([480, 960, 960])
    expect(s(1200, 480, 960)).toEqual([480, 720])
    // No grid: the fewest pieces, longest first.
    expect(s(2400, 480)).toEqual([1920, 480])
    expect(s(4800)).toEqual([3840, 960])
    // On the plain lattice no tuplet appears; off it, tuplets do.
    expect(s(1020)).toEqual([960, 60])
    expect(s(1600)).toEqual([1440, 160])
    expect(s(7680, 1920, 3840)).toEqual([1920, 3840, 1920])
    expect(s(SPELL_LIMIT)?.length).toBe(37)
  })

  it('refuses what has no spelling and arguments out of range', () => {
    expect(s(8)).toBeUndefined()
    expect(s(4)).toBeUndefined()
    expect(s(2)).toBeUndefined()
    expect(s(8, 960, 960)).toBeUndefined()
    expect(s(-1)).toBeUndefined()
    expect(s(960, -1)).toBeUndefined()
    expect(s(960, 0, -1)).toBeUndefined()
    expect(s(0.5)).toBeUndefined()
    expect(s(SPELL_LIMIT + 60)).toBeUndefined()
    expect(s(Number.MAX_SAFE_INTEGER, 1)).toBeUndefined()
    // The whole length is bounded, with a grid too (no piece per beat of a huge length).
    expect(s(1e15, 0, 960)).toBeUndefined()
    expect(s(SPELL_LIMIT + 960, 0, 960)).toBeUndefined()
    expect(s(1000, Number.MAX_SAFE_INTEGER)).toBeUndefined()
  })

  it('cuts every stretch into its fewest pieces (breadth-first search agrees)', () => {
    for (let len = 20; len <= 4000; len += 20) {
      if (durationSpelling(len)) continue
      const pool = ALLOWED_DURATIONS.filter((t) => len % 60 !== 0 || !isTuplet(t))
      const best: (number | undefined)[] = [0]
      for (let x = 1; x <= len; x++) {
        let b: number | undefined
        for (const t of pool) {
          const c = t <= x ? best[x - t] : undefined
          if (c !== undefined && (b === undefined || c + 1 < b)) b = c + 1
        }
        best[x] = b
      }
      expect(s(len)?.length, `${len}`).toBe(best[len])
    }
  })

  it('pieces are allowed, add up and keep to the grid', () => {
    fc.assert(
      fc.property(
        fc.integer({ min: 0, max: 12000 }),
        fc.integer({ min: 0, max: 4000 }),
        fc.constantFrom(0, 240, 480, 960, 1440, 1920, 3840),
        (len, at, unit) => {
          const pieces = s(len, at, unit)
          if (pieces === undefined) {
            expect(at % 60 !== 0 || len % 60 !== 0).toBe(true)
            return
          }
          expect(pieces.reduce((a, b) => a + b, 0)).toBe(len)
          expect(pieces.every((p) => durationSpelling(p) !== undefined)).toBe(true)
          if (pieces.length > 1 && unit > 0) {
            let x = at
            for (const p of pieces) {
              expect(Math.floor(x / unit)).toBe(Math.floor((x + p - 1) / unit))
              x += p
            }
          }
          if (pieces.length > 1 && at % 60 === 0 && len % 60 === 0)
            expect(pieces.some(isTuplet)).toBe(false)
        },
      ),
      { numRuns: 400 },
    )
  })
})

describe('checkTupletRuns', () => {
  it('finds the first run of tuplets that is not whole', () => {
    expect(checkTupletRuns([])).toBeUndefined()
    expect(checkTupletRuns([960, 480, 480])).toBeUndefined()
    expect(checkTupletRuns([320, 320, 320])).toBeUndefined()
    expect(checkTupletRuns([640, 320])).toBeUndefined()
    expect(checkTupletRuns([960, 320, 320, 960])).toEqual({ beat: 1, tuplet: 3 })
    expect(checkTupletRuns([320, 320, 320, 480, 192, 192])).toEqual({ beat: 4, tuplet: 5 })
    expect(checkTupletRuns([100, 7])).toBeUndefined()
    // Only the values and dots of the format.
    for (const bad of [
      { value: 3, dots: 0 },
      { value: 0, dots: 0 },
      { value: -4, dots: 0 },
      { value: 4.5, dots: 0 },
      { value: 128, dots: 0 },
      { value: 4, dots: 3 },
      { value: 4, dots: 0.5 },
      { value: 4, dots: -1 },
    ])
      expect(spellingTicks(bad), JSON.stringify(bad)).toBeUndefined()
    expect(spellingTicks({ value: 4, dots: 2 })).toBe(1680)
    expect(tupletTime(3)).toBe(2)
    expect(tupletTime(4)).toBeUndefined()
    expect(tupletTime(Number.NaN)).toBeUndefined()
    expect(Object.keys(TUPLETS)).toHaveLength(5)
    expect(NOTE_VALUES[0]).toBe(1)
  })

  it('no voice of the corpus has an incomplete run; the reader reports one', () => {
    for (const [name, doc] of SONGS)
      for (const sec of doc.sections)
        for (const bar of sec.bars)
          for (const voice of bar.voices)
            expect(checkTupletRuns(voice.map((b) => b.dur)), name).toBeUndefined()
    const r = parseWork(
      `${head('2/4')}${GUITAR}arrangement a\n  track: g\nsection s\n| :8/3 0.1 0.1 :4 0.1 :8/3 0.1\nform s\n`,
      OPTS,
    )
    expect(!r.ok && r.issues.some((i) => i.code === 'incomplete-tuplet')).toBe(true)
  })
})

describe('keyFromSignature', () => {
  it('gives the key of every signature, the inverse of keySignature', () => {
    for (let sharps = -7; sharps <= 7; sharps++)
      for (const minor of [false, true]) {
        const k = keyFromSignature(sharps, minor)!
        expect(keySignature(k)).toBe(sharps)
        expect(k.mode).toBe(minor ? 'minor' : 'major')
        expect(parseKey(printKey(k))).toEqual(k)
      }
    const name = (s: number, m: boolean) => printKey(keyFromSignature(s, m)!)
    expect(name(0, false)).toBe('C major')
    expect(name(0, true)).toBe('A minor')
    expect(name(-3, false)).toBe('Eb major')
    expect(name(3, true)).toBe('F# minor')
    expect(name(-7, false)).toBe('Cb major')
    expect(name(7, true)).toBe('A# minor')
    expect(keyFromSignature(8, false)).toBeUndefined()
    expect(keyFromSignature(-8, true)).toBeUndefined()
    expect(keyFromSignature(1.5, true)).toBeUndefined()
    expect(midi(parsePitch('Bb-1')!)).toBe(10)
    expect(printPitch(parsePitch('F#3')!)).toBe('F#3')
  })
})

/** `section` with `attrs` written on its bars, whatever they wrote before. */
function rewritten(section: SongSection<unknown>, attrs: readonly BarAttributes[]) {
  return {
    ...section,
    bars: section.bars.map((b, i) =>
      applyBarAttributes({ ...b, dyn: 'fff', tempo: 33 } as SongBar<unknown>, attrs[i]!),
    ),
  }
}

describe('barAttributes', () => {
  it('write back what every bar of the corpus means, no more than it wrote', () => {
    let written = 0
    for (const [name, doc] of SONGS)
      for (const section of doc.sections) {
        const ctx = barContexts(doc, section)
        const start = sectionStart(doc, section)
        const attrs = ctx.map((c, i) => barAttributes(i === 0 ? start : ctx[i - 1], c)!)
        expect(barContexts(doc, rewritten(section, attrs)), name).toEqual(ctx)
        written += attrs.filter((a) => Object.keys(a).length > 0).length
        attrs.forEach((a, i) => {
          const b = section.bars[i]!
          for (const k of ['meter', 'tempo', 'key', 'dyn'] as const)
            if (a[k] !== undefined) expect(b[k], `${name} ${k}`).toBeDefined()
        })
        if (section.strum === undefined && section.swing === undefined) {
          const full = ctx.map((c) => barAttributes(undefined, c)!)
          expect(barContexts(doc, rewritten(section, full)), name).toEqual(ctx)
        }
      }
    expect(written).toBeGreaterThan(10)
  })

  const meters: Meter[] = [
    { num: 4, den: 4 },
    { num: 3, den: 4 },
    { num: 6, den: 8 },
  ]
  const context: fc.Arbitrary<BarContext> = fc
    .record({
      meter: fc.constantFrom(...meters),
      tempo: fc.constantFrom(90, 120),
      strum: fc.option(fc.constantFrom('D-DU', 'D-D-'), { nil: undefined }),
      swing: fc.option(fc.constantFrom(0.5, 0.67), { nil: undefined }),
      k: fc.integer({ min: -2, max: 2 }),
      dyn: fc.constantFrom(...DYNAMICS),
      hairpin: fc.constantFrom(...HAIRPINS),
    })
    .map(({ k, strum, swing, ...c }) => ({
      ...c,
      ...(strum === undefined ? {} : { strum }),
      ...(swing === undefined ? {} : { swing }),
      ...(k > -2 ? { key: keyFromSignature(k, k === 0) as Key } : {}),
      docStart: 0,
    }))

  it('a bar with its attributes read after the one before means its context', () => {
    const r = parseWork(`${head()}${GUITAR}arrangement a\n  track: g\nsection s\n| :1 0.1\nform s\n`, OPTS)
    const base = arrangement((r as { work: WorkDoc }).work, 'a')!
    fc.assert(
      fc.property(context, context, context, (before, ctx, prior) => {
        const doc = { ...base, meter: before.meter, tempo: before.tempo, key: before.key }
        const lead: SongBar = {
          voices: [],
          ...(before.strum === undefined ? {} : { strum: before.strum }),
          ...(before.swing === undefined ? {} : { swing: before.swing }),
          dyn: before.dyn,
          hairpin: before.hairpin,
        }
        const read = barContexts(doc, { id: 's', bars: [lead] })[0]!
        const a = barAttributes(read, ctx)
        if (a === undefined) {
          expect(
            (ctx.strum === undefined && read.strum !== undefined) ||
              (ctx.swing === undefined && read.swing !== undefined),
          ).toBe(true)
          return
        }
        // The second bar writes some attributes already: they are all replaced.
        const second = applyBarAttributes({ voices: [] }, barAttributes(undefined, prior)!)
        const bars = [lead, applyBarAttributes(second, a)]
        const got = barContexts(doc, { id: 's', bars })[1]!
        expect({ ...got, docStart: 0 }).toEqual(ctx)
      }),
      { numRuns: 300 },
    )
  })

  it('the section start is what the song and the section give', () => {
    const [, doc] = SONGS.find(([, d]) => d.key !== undefined)!
    const start = sectionStart(doc, { id: 's', bars: [], strum: 'D-DU', swing: 0.6 })
    expect(start).toEqual({
      meter: doc.meter,
      tempo: doc.tempo,
      strum: 'D-DU',
      swing: 0.6,
      key: doc.key,
      dyn: 'mf',
      hairpin: 'none',
      docStart: 0,
    })
  })
})

describe('atomMusic', () => {
  it('gives the atoms of an opaque family in ticks', () => {
    const [, work] = WORKS.find(([p]) => p.endsWith('valid/drums-seam.muss'))!
    const atoms = atomMusic(arrangement(work, 'quarters') as SongDoc<unknown>)
    expect(atoms).toHaveLength(4 * 8 + 2)
    expect(atoms.slice(0, 8).map((a) => [a.onset, a.atom, a.voice])).toEqual([
      [0, 'hh', 0],
      [960, 'hh', 0],
      [960, 'sn', 0],
      [1920, 'hh', 0],
      [2880, 'hh', 0],
      [2880, 'sn', 0],
      [0, 'bd', 1],
      [1920, 'bd', 1],
    ])
    expect(atoms[8]!.onset).toBe(3840)
    expect(atoms.every((a) => a.pitch === undefined && !a.tie && a.dur === 960)).toBe(true)
    const accented = atomMusic(arrangement(work, 'eighths') as SongDoc<unknown>).filter(
      (a) => a.effects,
    )
    expect(accented).toHaveLength(8)
    expect(accented.every((a) => a.atom === 'sn' && a.effects?.join() === 'ac')).toBe(true)
  })

  it('agrees with the notes and the music of every family', () => {
    const families = new Set<string>()
    for (const [name, doc] of SONGS) {
      const t = songTimeline(doc)
      const atoms = atomMusic(doc, t)
      families.add(doc.track.family)
      if (doc.notation === 'chart') {
        expect(atoms, name).toEqual([])
        continue
      }
      let count = 0
      for (const b of t.bars)
        for (const v of doc.sections[b.section]!.bars[b.bar]!.voices)
          for (const beat of v) count += beat.notes.length
      expect(atoms, name).toHaveLength(count)
      const bad = atoms.filter((a) => {
        // Inside a played bar of its written bar.
        const b = t.bars.find((b) => a.onset >= b.start && a.onset < b.start + b.dur)!
        const beat = doc.sections[a.at.section]!.bars[a.at.bar]!.voices[a.at.voice]![a.at.beat]!
        const n = beat.notes[a.at.note]
        const pitch =
          doc.track.family === 'keyboard'
            ? keyPitchOf(n as KeyNote)
            : doc.track.family === 'fretted'
              ? pitchOf(n as TabNote, doc.track)
              : undefined
        return !(
          b.section === a.at.section &&
          b.bar === a.at.bar &&
          a.onset + a.dur <= b.start + b.dur &&
          a.pitch === pitch &&
          (pitch !== undefined || a.atom === (n as { atom: string }).atom) &&
          (a.tie ?? false) === ((n as { tie?: true }).tie === true)
        )
      })
      expect(bad, name).toEqual([])
    }
    expect(families.size).toBeGreaterThanOrEqual(4)
    // A timeline of another song: its bars the song does not have are left out.
    const notes = SONGS.filter(([, d]) => d.notation === 'notes')
    const [, short] = notes.find(([, d]) => songTimeline(d).bars.length === 1)!
    const t = songTimeline(notes.find(([, d]) => songTimeline(d).bars.length > 4)![1])
    const stale = atomMusic(short, t)
    expect(stale.length).toBeGreaterThan(0)
    expect(stale.every((a) => a.at.section < short.sections.length)).toBe(true)
  })

  it('splits a printed atom into the atom and its techniques', () => {
    expect(splitPrint('sn')).toEqual(['sn', []])
    expect(splitPrint('5.3{b 1.5 pm t}')).toEqual(['5.3', ['b 1.5', 'pm', 't']])
  })
})

describe('the instrument registry (non-normative)', () => {
  it('is spec/instruments.json', () => {
    expect(REGISTRY.status).toBe('non-normative')
    const table = instruments().map((i) => ({
      id: i.id,
      family: i.family,
      name: i.name,
      ...(i.strings === undefined ? {} : { strings: i.strings }),
      ...(i.frets === undefined ? {} : { frets: i.frets }),
      ...(i.tunings
        ? {
            tunings: i.tunings.map((t) => ({
              id: t.id,
              name: t.name,
              pitches: t.pitches.map(printPitch).join(' '),
            })),
          }
        : {}),
      ...(i.range ? { range: i.range.map(printPitch) } : {}),
    }))
    expect(table).toEqual(REGISTRY.instruments)
  })

  it('finds instruments, tunings and ranges', () => {
    for (const id of [
      'guitar-6-std',
      'guitar-7-std',
      'guitar-12-std',
      'bass-4-std',
      'bass-5-std',
      'bass-6-std',
      'ukulele-std',
      'piano-88',
      'piano-61',
    ])
      expect(instrument(id), id).toBeDefined()
    const bass = instrument('bass-4-std')!
    expect(tuningOf(bass)!.pitches.map(midi)).toEqual([28, 33, 38, 43])
    expect(midiRange(bass)).toBeUndefined()
    const guitar = instrument('guitar-6-std')!
    for (const t of ['drop-d', 'eb-std', 'd-std', 'drop-c', 'open-g', 'dadgad'])
      expect(tuningOf(guitar, t), t).toBeDefined()
    expect(tuningOf(guitar, 'nope')).toBeUndefined()
    expect(instrument('kazoo')).toBeUndefined()
    const piano = instrument('piano-88')!
    expect(tuningOf(piano)).toBeUndefined()
    expect(midiRange(piano)).toEqual(keyboardRange('piano-88'))
    expect(midiRange(instrument('piano-61')!)).toEqual([36, 96])
    expect(keyboardRange('piano-61')).toBeUndefined()
  })

  it('every tuning reads as a track tuning with its strings', () => {
    for (const i of instruments().filter((i) => i.family === 'fretted'))
      for (const t of i.tunings!) {
        expect(t.pitches, `${i.id} ${t.id}`).toHaveLength(i.strings!)
        const track = `track g\n  family: fretted\n  instrument: ${i.id}\n  tuning: ${t.pitches.map(printPitch).join(' ')}\n  frets: ${i.frets}\n\n`
        const r = parseWork(`${head()}${track}arrangement a\n  track: g\nsection s\n| :1 0.1\nform s\n`, OPTS)
        expect(r.ok, `${i.id} ${t.id}`).toBe(true)
      }
    for (const i of instruments().filter((i) => i.family !== 'fretted'))
      expect(i.range && !i.tunings && i.strings === undefined).toBe(true)
  })
})
