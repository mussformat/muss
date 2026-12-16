import { describe, expect, it } from 'vitest'

import { checkSong } from './check'
import { barCodes, codesOf, issueLine, issuesOf, songText } from './fixtures.spec-helpers'
import { docOf as doc } from './samples.spec-helpers'
const B = ':2 0.6 0.6' // a full bar of 4/4

describe('checkSong: repeats and voltas (one problem per repeat group)', () => {
  it.each([
    [[`|: ${B}`, `|: ${B} :|`], 'nested-repeat'],
    [[`|: ${B}`, `| ${B}`], 'unclosed-repeat'],
    [[`|: ${B} :|`, `| ending=2 ${B}`], 'ending-outside-repeat'],
    [[`| ending=1 ${B}`, `| ending=1 ${B}`], 'ending-outside-repeat'],
    [[`|: ${B}`, `| ending=1 ${B} :|`, `| ending=2 ${B}`, `| ending=3 ${B}`], 'ending-layout'],
    [[`|: ${B}`, `| ending=1 ${B} :|`, `|: ending=2 ${B}`], 'ending-layout'],
    [[`|: ${B}`, `| ending=1 ${B} :|`, `| ending=2 ${B} :|`], 'ending-layout'],
    [[`|: ${B}`, `| ending=1 ${B} :|x3`, `| ending=2 ${B}`], 'last-ending-pass'],
    [[`|: ${B}`, `| ending=1 ${B} :|x3`, `| ending=3 ${B}`], 'bad-endings'],
    [[`|: ending=1 ${B}`, `| ${B} :|`], 'bar-between-endings'],
  ])('%j → %s', (bars, code) => {
    expect(barCodes(...bars)).toEqual([code])
  })

  it('a repeat without `|:` starts at the section start or after the previous repeat', () => {
    expect(barCodes(`| ${B} :|`, `| ${B} :|x3`, `| ${B}`)).toEqual([])
  })
})

describe('checkSong: ties in play order', () => {
  it('a tie continues the same string and fret of the previous beat of its voice', () => {
    expect(barCodes('| :4 5.3 5.3{t} 5.3{t} 5.2{t}')).toEqual(['tie-without-origin'])
    expect(barCodes('| :2 5.3 r', '| :1 5.3{t}')).toEqual(['tie-without-origin'])
    expect(barCodes('| :2 5.3 5.3 & :1 0.6', '| :1 0.4 & :1 0.6{t}')).toEqual([])
    expect(barCodes('| :1 0.6 & :1 0.4', '| :1 0.4{t}', '| :1 0.4 & :1 0.4{t}')).toContain(
      'tie-without-origin',
    )
  })

  it('through a repeat: from every bar that can precede it, reported once', () => {
    expect(barCodes(`| :1 0.1`, `|: :4 0.1{t} 0.2 0.3 0.1 :|`)).toEqual([])
    expect(
      issuesOf(songText({ body: `section a\n|: :4 0.1{t} 0.2 0.3 0.4 :|x3` })).map(issueLine),
    ).toEqual(['21:7:6 error tie-without-origin fret=0 string=1'])
    // The last ending follows the bar before the repeat sign, not the first ending.
    expect(barCodes(`|: :1 0.1`, `| ending=1 :1 0.2 :|`, `| ending=2 :1 0.1{t}`)).toEqual([])
    expect(barCodes(`|: :1 0.1`, `| ending=1 :1 0.2 :|`, `| ending=2 :1 0.2{t}`)).toEqual([
      'tie-without-origin',
    ])
  })
})

describe('checkSong: bars, frets, tuplets, charts', () => {
  it('a voice fills its bar in the meter in effect (positional rule)', () => {
    expect(barCodes('| meter=3/4 :2. 0.6', '| :2. 0.6', '| meter=4/4 :1 0.6')).toEqual([])
    expect(barCodes('| meter=3/4 :2. 0.6', '| :1 0.6')).toEqual(['bad-bar-length'])
  })

  it('a fret plus the capo stays on the neck; harmonics sit on nodes', () => {
    const capo = (c: number, bar: string) =>
      codesOf(
        songText({
          track: `  tuning: E2 A2 D3 G3 B3 E4\n  capo: ${c}\n  frets: 12`,
          body: `section a\n${bar}`,
        }),
      )
    expect(capo(2, '| :1 10.6')).toEqual([])
    expect(capo(2, '| :1 11.6')).toEqual(['fret-out-of-range'])
    expect(barCodes('| :2 12.1{nh} 7.1{nh}', '| :1 6.2{nh}')).toEqual(['harmonic-off-node'])
  })

  it('tuplets come in whole groups', () => {
    expect(barCodes('| :8/3 0.6 0.6 0.6 :4/3 0.6 0.6 0.6 :16/3 0.6 0.6 0.6 0.6 0.6 0.6')).toEqual(
      [],
    )
    expect(barCodes('| :4/3 0.6 :8/3 0.6 :2 0.6 :4 0.6')).toEqual([])
    expect(barCodes('| :16/5 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 0.6 :2 0.6')).toEqual([])
    expect(barCodes('| :4/3 0.6 0.6 :8/3 0.6 0.6 :4 0.6 :8 0.6 0.6')).toEqual([])
  })

  it('chart rules: strums by place, pendulum warnings, chords first', () => {
    const chart = (body: string, meter = '4/4') => codesOf(songText({ kind: 'chart', meter, body }))
    expect(chart('section a strum=DDDD\n| [A]\n| strum=DDU meter=3/4 [D]\n| [E]')).toEqual([
      'against-pendulum',
    ])
    expect(chart('section a\n| [A]\n| strum=DDDD [D]')).toEqual(['missing-strum'])
    expect(chart('section a\n| meter=7/8 strum=DUDUDUD [A]\n| meter=3/4 [D]')).toEqual([
      'bad-strum',
    ])
    expect(chart('section a strum=DUDUDUD\n| meter=3/4 [A]')).toEqual(['bad-strum'])
    expect(chart('section a strum=DDDD\n| meter=4/4 strum=DDDD [A]')).toEqual([])
    expect(codesOf(songText({ body: 'section a strum=DDDD\n| :1 0.6' }))).toEqual(['strum-in-tab'])
  })
})

describe('checkSong on the model', () => {
  it('sections and the form: duplicates, unknown, unused, played length', () => {
    const d = doc(
      songText({ body: 'section a\n| :1 0.6 :|x16\n\nsection b\n| :1 0.6', form: 'a b' }),
    )
    const problems = checkSong({ ...d, form: Array<string>(251).fill('a') })
    expect(problems.map((p) => [p.code, p.at, p.args])).toEqual([
      ['unused-section', { section: 1 }, { section: 'b' }],
      ['song-too-long', { form: 'line' }, { bars: 4016, limit: 4000 }],
    ])
  })

  it('counts a section with a broken repeat by its written bars', () => {
    const d = doc(songText())
    const broken = {
      ...d.sections[0]!,
      bars: [{ ...d.sections[0]!.bars[0]!, repeatStart: true as const }],
    }
    const problems = checkSong({ ...d, sections: [broken], form: Array<string>(4001).fill('a') })
    expect(problems.map((p) => p.code)).toEqual(['unclosed-repeat', 'song-too-long'])
  })
})
