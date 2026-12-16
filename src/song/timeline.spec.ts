import { describe, expect, it } from 'vitest'

import { perform } from '../music/perform'
import { barAt, barStart } from '../time/meter'
import { secondsAt } from '../time/tempo'
import { songText } from './fixtures.spec-helpers'
import { docOf, sample, SAMPLE_NAMES } from './samples.spec-helpers'
import { playedBarAt, repeatGroups, songTimeline, toDocTick, toPerfTicks, unroll } from './timeline'
import { toMusic } from './to-music'
import type { SongBar } from './types'

const bars = (...flags: Partial<SongBar>[]): { bars: SongBar[] } => ({
  bars: flags.map((f) => ({ voices: [], ...f })),
})
const order = (section: { bars: SongBar[] }) =>
  unroll(section).map((s) => `${s.bar}${s.pass > 1 ? `*${s.pass}` : ''}`)

describe('unroll', () => {
  it('plays repeats, voltas and the bars around them', () => {
    expect(order(bars({}, {}))).toEqual(['0', '1'])
    expect(order(bars({ repeatStart: true }, { repeatEnd: 3 }))).toEqual([
      '0',
      '1',
      '0*2',
      '1*2',
      '0*3',
      '1*3',
    ])
    // Without `|:` a repeat starts at the section start or after the previous group.
    expect(order(bars({ repeatEnd: 2 }, {}, { repeatEnd: 2 }))).toEqual([
      '0',
      '0*2',
      '1',
      '2',
      '1*2',
      '2*2',
    ])
    expect(
      order(
        bars(
          {},
          { repeatStart: true },
          { ending: [1, 2] },
          { ending: [1, 2], repeatEnd: 3 },
          { ending: [3] },
          {},
        ),
      ),
    ).toEqual(['0', '1', '2', '3', '1*2', '2*2', '3*2', '1*3', '4*3', '5'])
    expect(
      repeatGroups(
        bars({}, { repeatStart: true }, { ending: [1], repeatEnd: 2 }, { ending: [2] }).bars,
      ),
    ).toEqual([{ start: 1, end: 2, times: 2, after: 4 }])
  })
})

describe('songTimeline', () => {
  it('unrolls the samples: Mountain King 18 → 21 bars, 45.5 s; Rising Sun 22 → 58, 96.7 s', () => {
    const facts = (name: string) => {
      const doc = sample(name)
      const t = songTimeline(doc)
      return {
        written: doc.sections.reduce((n, s) => n + s.bars.length, 0),
        played: t.bars.length,
        seconds: Math.round(secondsAt(t.tempo, t.ticks) * 10) / 10,
        tempo: t.tempo.length,
        meters: t.meters.length,
        sections: t.sections.map((s) => `${s.sectionId}#${s.occurrence}`).join(' '),
      }
    }
    expect(facts('in-the-hall-of-the-mountain-king')).toEqual({
      written: 18,
      played: 21,
      seconds: 45.5,
      tempo: 10,
      meters: 2,
      sections: 'intro#1 theme#1 accel#1 outro#1',
    })
    for (const name of ['house-of-the-rising-sun', 'house-of-the-rising-sun-chart'])
      expect(facts(name)).toEqual({
        written: 22,
        played: 58,
        seconds: 96.7,
        tempo: 1,
        meters: 1,
        sections: 'intro#1 verse#1 verse#2 verse#3 outro#1',
      })
  })

  it('the positional rule: a repeat comes back with the context of its place, not of the last bar', () => {
    const doc = docOf(
      songText({
        body: [
          'section a swing=0.6',
          '|: :1 0.6',
          '| tempo=50 meter=2/4 swing=0.5 :2 0.6 :|',
          '',
          'section b',
          '| :1 0.6',
        ].join('\n'),
        form: 'a b a',
      }),
    )
    const t = songTimeline(doc)
    expect(t.bars.map((b) => [b.section, b.bar, b.pass, b.tempo, b.meter.num, b.swing])).toEqual([
      [0, 0, 1, 100, 4, 0.6],
      [0, 1, 1, 50, 2, 0.5],
      [0, 0, 2, 100, 4, 0.6],
      [0, 1, 2, 50, 2, 0.5],
      [1, 0, 1, 100, 4, undefined],
      [0, 0, 1, 100, 4, 0.6],
      [0, 1, 1, 50, 2, 0.5],
      [0, 0, 2, 100, 4, 0.6],
      [0, 1, 2, 50, 2, 0.5],
    ])
    expect(t.sections.map((s) => [s.sectionId, s.occurrence, s.form, s.first, s.last])).toEqual([
      ['a', 1, 0, 0, 3],
      ['b', 1, 1, 4, 4],
      ['a', 2, 2, 5, 8],
    ])
    expect(t.tempo).toEqual([
      { tick: 0, bpm: 100 },
      { tick: 3840, bpm: 50 },
      { tick: 5760, bpm: 100 },
      { tick: 9600, bpm: 50 },
      { tick: 11520, bpm: 100 },
      { tick: 19200, bpm: 50 },
      { tick: 21120, bpm: 100 },
      { tick: 24960, bpm: 50 },
    ])
    // Document ticks: a, then b, as written.
    expect(t.docTicks).toBe(3840 + 1920 + 3840)
    expect(t.bars.map((b) => b.docStart)).toEqual([0, 3840, 0, 3840, 5760, 0, 3840, 0, 3840])
  })

  it('translates performance ↔ document ticks, and the meter map agrees with the bars', () => {
    for (const name of SAMPLE_NAMES) {
      const doc = sample(name)
      const t = songTimeline(doc)
      t.bars.forEach((b, i) => {
        expect(toDocTick(t, b.start + 1)).toBe(b.docStart + 1)
        expect(toPerfTicks(t, b.docStart + 1)).toContain(b.start + 1)
        expect(barStart(t.meters, i)).toBe(b.start)
        expect(barAt(t.meters, b.start).bar).toBe(i)
        expect(playedBarAt(t, b.start + b.dur - 1)).toBe(i)
      })
      expect(toDocTick(t, t.ticks)).toBe(t.bars.at(-1)!.docStart + t.bars.at(-1)!.dur)
      const m = toMusic(doc, t)
      const sections = (m.kind === 'tab' ? perform(m.notes) : perform(m.strokes)).sections
      expect(sections.map((s) => [s.sectionId, s.start, s.end])).toEqual(
        t.sections.map((s) => [s.sectionId, s.start, s.end]),
      )
    }
  }, 20_000) // every sample, every tick: under coverage and a loaded machine it nears 5 s

  it('an empty song has a timeline of nothing; an unknown form entry throws', () => {
    const doc = sample('fragment-one-bar')
    const t = songTimeline({ ...doc, sections: [], form: [] })
    expect(t).toMatchObject({ bars: [], sections: [], ticks: 0, docTicks: 0 })
    expect(t.tempo).toEqual([{ tick: 0, bpm: doc.tempo }])
    expect(t.meters).toEqual([{ bar: 0, tick: 0, meter: doc.meter }])
    expect(toDocTick(t, 0)).toBe(0)
    expect(toPerfTicks(t, 0)).toEqual([])
    expect(() => songTimeline({ ...doc, form: ['nope'] })).toThrow(RangeError)
  })
})
