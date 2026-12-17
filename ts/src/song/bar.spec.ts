import { describe, expect, it } from 'vitest'

import { frettedContext, parseBar, printBar, printBeat } from './bar'
import { compareEffects, FRETTED } from './families/fretted'
import type { SongIssue } from './codes'
import { barCodes, codesOf, issueLine, issuesOf, songText } from './fixtures.spec-helpers'
import { parseWork } from './parse-work'

const ctx = frettedContext(1, 6, { num: 4, den: 4 })
const six = { family: FRETTED, track: { strings: 6 } }
const read = (text: string) => {
  const issues: SongIssue[] = []
  const r = parseBar(text, ctx, issues)
  return { bar: r?.bar, issues: issues.map(issueLine) }
}
const hints = (...bars: string[]) =>
  issuesOf(songText({ body: ['section a', ...bars].join('\n') })).map((i) => [i.code, i.hint])

describe('bar line: reading', () => {
  it('reads a tab bar: durations hold within a voice, notes sorted bass first, chords on beats', () => {
    const { bar, issues } = read(
      '|: [Am] :8 (0.1 2.4){bu su} r [N.C.] :4. 3.6{t} & :1 0.5 :|x3 # done',
    )
    expect(issues).toEqual([])
    expect(bar).toEqual({
      repeatStart: true,
      repeatEnd: 3,
      chords: [
        { at: 0, chord: { root: { step: 'A', alter: 0 }, type: 'm' } },
        { at: 960, chord: null },
      ],
      voices: [
        [
          {
            dur: 480,
            notes: [
              { string: 2, fret: 2 },
              { string: 5, fret: 0 },
            ],
            brush: 'up',
            pick: 'up',
          },
          { dur: 480, notes: [] },
          { dur: 1440, notes: [{ string: 0, fret: 3, tie: true }] },
        ],
        [{ dur: 3840, notes: [{ string: 1, fret: 0 }] }],
      ],
    })
  })

  it('reads a chart bar: slots divide the bar equally; `-` holds', () => {
    expect(read('| [D] - [D/F#] -').bar!.chords!.map((c) => c.at)).toEqual([0, 1920])
    expect(read('| meter=6/8 [D] [G] -').bar!.chords!.map((c) => c.at)).toEqual([0, 960])
    expect(read('| -').bar).toEqual({ voices: [] })
  })

  it('reads attributes before the content and keeps unknown ones', () => {
    const { bar, issues } = read('| ending=1,3 meter=3/4 tempo=90 strum=DDU swing=0.6 cue=up [A]')
    expect(bar).toMatchObject({
      ending: [1, 3],
      meter: { num: 3, den: 4 },
      tempo: 90,
      strum: 'DDU',
      swing: 0.6,
      extra: { cue: 'up' },
    })
    expect(issues).toEqual(['1:53:3 warning unknown-attribute key=cue'])
  })

  it('rethrows what is not a line failure (a broken context is a bug, not a song error)', () => {
    expect(() => parseBar('| [A]', { ...ctx, meter: { num: 0, den: 4 } }, [])).toThrow(RangeError)
  })

  it('orders unknown effects by text after the known ones', () => {
    const u = (text: string) => ({ kind: 'unknown' as const, text })
    expect(compareEffects(u('a'), u('b'))).toBe(-1)
    expect(compareEffects(u('b'), u('a'))).toBe(1)
    expect(compareEffects(u('a'), u('a'))).toBe(0)
    expect(compareEffects({ kind: 'vibrato' }, u('a'))).toBeLessThan(0)
  })
})

describe('bar line: errors (one per line, then the next line)', () => {
  it.each([
    ['|#', 'unexpected-char'],
    ['| :4 0.6 0.5 0.4 0.3 X', 'unexpected-char'],
    ['| [Am] & :1 0.6', 'chord-without-beat'],
    ['| ring :1 0.6', 'misplaced-attribute'],
    ['| role=verse :1 0.6', 'misplaced-attribute'],
    ['| role:x :1 0.6', 'unexpected-char'],
    ['| tempo= :1 0.6', 'empty-value'],
    ['| meter=3/5 :1 0.6', 'bad-meter'],
    ['| tempo=401 :1 0.6', 'bad-tempo'],
    ['| tempo=ab :1 0.6', 'bad-tempo'],
    ['| ending=a :1 0.6', 'bad-ending'],
    ['| ending=0 :1 0.6', 'bad-ending'],
    ['| ending=1,1 :1 0.6', 'bad-ending'],
    ['| swing=0.9 :1 0.6', 'bad-swing'],
    ['| swing=0.4 :1 0.6', 'bad-swing'],
    ['| swing=x :1 0.6', 'bad-swing'],
    ['| - & -', 'empty-voice'],
    ['| & :1 0.6', 'empty-voice'],
    ['| :4', 'mixed-bar'],
    ['|', 'empty-bar'],
    ['| :4... 0.6', 'bad-duration'],
    ['| :4x 0.6', 'bad-duration'],
    ['| : 0.6', 'bad-duration'],
    ['| :1 (0.6 0.5){bd bd}', 'duplicate-effect'],
    ['| :1 0.6{bd 2}', 'bad-effect'],
    ['| :1 0.6{bd bu}', 'duplicate-effect'],
    ['| :1 0.6{sd su}', 'duplicate-effect'],
    ['| :1 0.6{pm 2}', 'bad-effect'],
    ['| :1 0.6{t 1}', 'bad-effect'],
    ['| :1 x.6{x}', 'duplicate-effect'],
    ['| :1 0.6{b 1 br 1}', 'duplicate-effect'],
    ['| :1 0.6{b 1.}', 'bad-effect'],
    ['| :1 0.6{b2}', 'bad-effect'],
    ['| :1 0.6{b 2x}', 'bad-effect'],
    ['| :1 0.6{b 1 2}', 'bad-bend'],
    ['| :1 0.6{b}', 'bad-bend'],
    ['| :1 0.6{b 1.3}', 'bad-bend'],
    ['| :1 0.6{pm)', 'bad-effect'],
    ['| :1 0.6{pm )', 'unclosed-effects'],
    ['| :1 0.6{pm', 'unclosed-effects'],
    ['| :1 0.6{', 'unclosed-effects'],
    ['| :1 (0.6x 0.5)', 'unexpected-char'],
    ['| :1 (0.6(0.5)', 'unexpected-char'],
    ['| :1 0.6)', 'unexpected-char'],
    ['| :1 .6', 'unexpected-char'],
    ['| :1 0.', 'bad-note'],
    ['| :1 0', 'bad-note'],
    ['| :1 0.0', 'no-such-string'],
    ['| :1 (0.6', 'unclosed-paren'],
    ['| [Am]x :1 0.6', 'unexpected-char'],
    ['| [Am :1 0.6', 'unclosed-chord'],
    ['| [] :1 0.6', 'bad-chord'],
    ['| [H7] :1 0.6', 'bad-chord'],
    ['| :1 0.6 :|x', 'bad-repeat-count'],
    ['| :1 0.6 :|x1', 'bad-repeat-count'],
    ['| :1 0.6 :|x', 'bad-repeat-count'],
    ['| :1 0.6 :|#', 'after-repeat-end'],
    ['| :1 0.6 :|x2#', 'after-repeat-end'],
    ['| [Am] [C] :1 0.6', 'mixed-bar'],
  ])('%s → %s', (bar, code) => {
    expect(barCodes(bar)).toEqual([code])
  })

  it('reports the place of a chord error inside the mark, by parseChord', () => {
    expect(issuesOf(songText({ body: 'section a\n| [Cxyz] :1 0.6' })).map(issueLine)).toEqual([
      '21:5:3 error bad-chord reason=unknown-quality',
    ])
  })

  it('reads the mark as the symbol exactly: whitespace other than blanks is not trimmed', () => {
    const body = 'section a\n| [\u00a0Cx] :1 0.6\n| [C\u3000] :1 0.6\n| [\ufeffC] :1 0.6'
    expect(issuesOf(songText({ body })).map(issueLine)).toEqual([
      '21:4:1 error bad-chord reason=unknown-root',
      '22:5:1 error bad-chord reason=unknown-quality',
      '23:4:1 error bad-chord reason=unknown-root',
    ])
  })

  it('offers hints for frequent slips', () => {
    expect(hints('| :1 X.6')).toEqual([['unexpected-char', 'x']])
    expect(hints('| :4 0.6 0.6 0.6 R')).toEqual([['unexpected-char', 'r']])
    expect(hints('| 0.6')).toEqual([['missing-duration', ':8']])
    expect(hints('| :1 0.6{p}')).toEqual([['unknown-effect', 'h']])
    expect(hints('| :1 0.6{pmm}')).toEqual([['unknown-effect', 'pm']])
    expect(hints('| :1 0.6{pmmmm}')).toEqual([['unknown-effect', undefined]])
    expect(hints('| :1 0.6{lrr}')).toEqual([['unknown-effect', 'lr']])
    expect(hints('| :1 0.6{ht}')).toEqual([['unknown-effect', undefined]])
  })

  it('keeps reading the next line after an error', () => {
    expect(barCodes('| :1 0.6{', '| :1 0.6 :|x99')).toEqual([
      'unclosed-effects',
      'bad-repeat-count',
    ])
  })
})

describe('bar line: printing', () => {
  it('prints chart slots at the coarsest grid of the chords', () => {
    const am = { root: { step: 'A' as const, alter: 0 as const }, type: 'm' as const }
    expect(printBar({ chords: [{ at: 0, chord: am }], voices: [] }, six, { num: 4, den: 4 })).toBe(
      '| [Am]',
    )
    expect(
      printBar({ chords: [{ at: 2880, chord: null }], voices: [] }, six, { num: 4, den: 4 }),
    ).toBe('| - - - [N.C.]')
    expect(printBar({ voices: [] }, six, { num: 3, den: 4 })).toBe('| -')
  })

  it('prints a beat: a rest, a note with its beat effects, a chord beat', () => {
    expect(printBeat({ dur: 960, notes: [] }, six)).toBe('r')
    expect(
      printBeat({ dur: 960, notes: [{ string: 0, fret: 0, dead: true }], brush: 'down' }, six),
    ).toBe('x.6{bd}')
    expect(
      printBeat(
        {
          dur: 960,
          notes: [
            { string: 0, fret: 5, dead: true },
            { string: 1, fret: 7 },
          ],
        },
        six,
      ),
    ).toBe('(5.6{x} 7.5)')
  })

  it('reads back what it prints', () => {
    const text = songText({ body: 'section a\n| :8 0.6{b 0.5} 0.6{br 4} :4 0.6 :2 0.6{zz 1.25}' })
    const r = parseWork(text)
    expect(r.ok).toBe(true)
    expect(codesOf(text)).toEqual(['unknown-effect'])
  })
})
