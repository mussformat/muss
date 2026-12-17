import { describe, expect, it } from 'vitest'

import { duration } from '../music/music'
import { perform } from '../music/perform'
import { songText } from './fixtures.spec-helpers'
import { docOf, sample } from './samples.spec-helpers'
import { songTimeline } from './timeline'
import { chartBars, chartMusic, tabMusic, toMusic } from './to-music'
import type { SongDoc, TabNote } from './types'

const chart = (body: string, form = 'a') => docOf(songText({ kind: 'chart', body, form }))

describe('toMusic: tab', () => {
  it('form → mark → played bars → voices → beats; a note knows where it is written', () => {
    const doc = docOf(
      songText({
        body: ['section a', '|: :2 (0.6 2.5){bd} r & :1 x.1{g}', '| :2 5.3{pm} 5.3{t} :|'].join(
          '\n',
        ),
        form: 'a a',
      }),
    )
    const m = toMusic(doc)
    expect(m.kind).toBe('tab')
    if (m.kind !== 'tab') return
    expect(duration(m.notes)).toBe(2 * 4 * 3840)
    const { events, sections } = perform(m.notes)
    expect(sections.map((s) => [s.sectionId, s.start, s.end])).toEqual([
      ['a', 0, 15360],
      ['a', 15360, 30720],
    ])
    expect(events.slice(0, 5).map((e) => [e.tick, e.dur, e.value])).toEqual([
      [
        0,
        1920,
        {
          string: 0,
          fret: 0,
          voice: 0,
          brush: 'down',
          at: { section: 0, bar: 0, voice: 0, beat: 0, note: 0 },
        },
      ],
      [
        0,
        1920,
        {
          string: 1,
          fret: 2,
          voice: 0,
          brush: 'down',
          at: { section: 0, bar: 0, voice: 0, beat: 0, note: 1 },
        },
      ],
      [
        0,
        3840,
        {
          string: 5,
          fret: 0,
          voice: 1,
          dead: true,
          ghost: true,
          at: { section: 0, bar: 0, voice: 1, beat: 0, note: 0 },
        },
      ],
      [
        3840,
        1920,
        {
          string: 3,
          fret: 5,
          voice: 0,
          effects: [{ kind: 'palmMute' }],
          at: { section: 0, bar: 1, voice: 0, beat: 0, note: 0 },
        },
      ],
      [
        5760,
        1920,
        {
          string: 3,
          fret: 5,
          voice: 0,
          tie: true,
          at: { section: 0, bar: 1, voice: 0, beat: 1, note: 0 },
        },
      ],
    ])
    expect(events.filter((e) => e.value.at.bar === 0)).toHaveLength(2 * 2 * 3)
  })

  it('notes of another family have no string and fret: they are skipped, a beat of none rests', () => {
    const tab = docOf(songText({ body: ['section a', '| :2 (0.6 2.5) 3.1'].join('\n') }))
    const bar = tab.sections[0]!.bars[0]!
    const [chord, single] = bar.voices[0]!
    const key = { pitch: { step: 'C', alter: 0, octave: 4 } } as unknown as TabNote
    // A key note among tab notes keeps the place of each (`note` is its index in the beat).
    const mixed = {
      ...tab,
      sections: [
        {
          ...tab.sections[0]!,
          bars: [
            {
              ...bar,
              voices: [
                [
                  { ...chord!, notes: [key, ...chord!.notes] },
                  { ...single!, notes: [key] },
                ],
              ],
            },
          ],
        },
      ],
    } as SongDoc
    const t = songTimeline(mixed)
    const m = tabMusic(mixed, t)
    expect(duration(m)).toBe(t.ticks)
    expect(
      perform(m).events.map((e) => [e.tick, e.value.string, e.value.fret, e.value.at.note]),
    ).toEqual([
      [0, 0, 0, 1],
      [0, 1, 2, 2],
    ])
  })

  it('a bar without voices rests (a chart read as tab)', () => {
    const doc = sample('house-of-the-rising-sun-chart')
    const t = songTimeline(doc)
    const m = tabMusic(doc, t)
    expect(duration(m)).toBe(t.ticks)
    expect(perform(m).events).toEqual([])
  })
})

describe('toMusic: chart', () => {
  it('chords hold to the next mark across bar lines; N.C. is a chord of silence', () => {
    const doc = chart(['section a strum=DDDD', '| [Am] - [C] -', '| - [N.C.]', '| [E]'].join('\n'))
    const m = toMusic(doc)
    if (m.kind !== 'chart') throw new Error('chart')
    const chords = perform(m.chords).events.map((e) => [
      e.tick,
      e.dur,
      e.value.chord && e.value.chord.root.step,
      e.value.at && `${e.value.at.bar}/${e.value.at.mark}`,
    ])
    expect(chords).toEqual([
      [0, 1920, 'A', '0/0'],
      [1920, 1920, 'C', '0/1'],
      [3840, 1920, 'C', '0/1'],
      [5760, 1920, null, '1/0'],
      [7680, 3840, 'E', '2/0'],
    ])
  })

  it("a bar plays bar k mod n of its strum, k counted from the form entry's first played bar", () => {
    const doc = chart(
      ['section a strum=D-DU-UDU|DDDD', '|: [Am]', '| [C] :|x3', '| strum=DUDUDUDU [E]'].join('\n'),
      'a a',
    )
    const t = songTimeline(doc)
    const m = chartMusic(doc, t)
    const perBar = t.bars.map(
      (b) =>
        perform(m.strokes).events.filter((e) => e.tick >= b.start && e.tick < b.start + b.dur)
          .length,
    )
    expect(perBar).toEqual([8, 4, 8, 4, 8, 4, 8, 8, 4, 8, 4, 8, 4, 8])
    expect(chartBars(t).map((b) => b.unit)).toEqual(Array(14).fill(480))
  })

  it('a bar without a readable strum rests (not a valid chart)', () => {
    const doc = chart(['section a strum=DDDD', '| [Am]', '| [C]'].join('\n'))
    const broken: SongDoc = {
      ...doc,
      sections: [{ ...doc.sections[0]!, strum: 'Q', bars: doc.sections[0]!.bars }],
    }
    const t = songTimeline(broken)
    expect(chartBars(t)).toEqual([
      { strokes: { kind: 'rest', dur: 3840 }, unit: 3840 },
      { strokes: { kind: 'rest', dur: 3840 }, unit: 3840 },
    ])
    const tt = songTimeline(sample('in-the-hall-of-the-mountain-king'))
    expect(chartBars(tt).every((b) => b.strokes.kind === 'rest')).toBe(true)
  })
})
