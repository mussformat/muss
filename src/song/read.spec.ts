import { describe, expect, it } from 'vitest'

import { CORE_FAMILIES } from './families/core'
import { KEYBOARD } from './families/keyboard'
import { parseWork } from './parse-work'
import { mussText } from './muss.spec-helpers'
import { printWork } from './print-work'

const codesOf = (text: string): string[] => {
  const r = parseWork(text)
  return (r.ok ? r.warnings : r.issues).map((i) => i.code)
}
const META = mussText().split('\n').slice(2, 10).join('\n')
const TRACK = mussText().split('\n').slice(11, 15).join('\n')
const ARR = 'arrangement tab\n  track: guitar\nsection a\n| :1 0.6\nform a'

describe('muss reader: blocks', () => {
  it.each([
    [
      'a section before any arrangement',
      { tracks: `${TRACK}\nsection a\n| :1 0.6` },
      ['block-order', 'bar-outside-section'],
    ],
    [
      'a form before any section',
      { arrangements: 'arrangement tab\n  track: guitar\nform a' },
      ['missing-block', 'block-order'],
    ],
    ['two forms', { arrangements: `${ARR}\nform a` }, ['duplicate-block']],
    ['a section after the form', { arrangements: `${ARR}\nsection b\n| :1 0.6` }, ['block-order']],
    ['a bar outside a section', { arrangements: `| :1 0.6\n${ARR}` }, ['bar-outside-section']],
    [
      'a track after the arrangements',
      { tail: `\n${TRACK.replace('guitar', 'bass')}` },
      ['block-order'],
    ],
    ['meta twice in order', { meta: `${META}\nmeta` }, ['duplicate-block']],
    ['text after meta', { meta: META.replace('meta', 'meta now') }, ['unexpected-text']],
    [
      'a bad track id',
      { tracks: 'track Guitar\n  family: fretted\n  instrument: g\n  tuning: E2 A2' },
      ['bad-id', 'unknown-track'],
    ],
    [
      'a bad arrangement header',
      { arrangements: ARR.replace('arrangement tab', 'arrangement Tab') },
      ['bad-id'],
    ],
    [
      'an empty arrangement name',
      { arrangements: ARR.replace('arrangement tab', 'arrangement tab ""') },
      ['empty-value'],
    ],
    ['a signature without an algorithm', { tail: '\nsignature' }, ['empty-value']],
    ['a misspelled keyword', { tail: '\narangement x' }, ['misspelled-block']],
    [
      'an indented stray word',
      { arrangements: `${ARR.replace('section a', 'section a\n  oops')}` },
      ['unexpected-line'],
    ],
    [
      'a key line in a section',
      { arrangements: ARR.replace('| :1 0.6', '| :1 0.6\n  level: 2') },
      ['misplaced-key'],
    ],
    [
      'no meta, track or arrangement',
      { meta: '', tracks: '', arrangements: '' },
      ['missing-block', 'missing-block', 'missing-block'],
    ],
  ])('%s', (_, parts, codes) => {
    expect(codesOf(mussText(parts))).toEqual(codes)
  })

  it.each([
    [
      'a key line with no block',
      { tracks: `${TRACK}\nsection a\n  x: 1` },
      ['block-order', 'unexpected-line'],
    ],
    ['a stray indented word in meta', { meta: `${META}\n  oops` }, ['unexpected-line']],
    [
      'an arrangement with only a name',
      { arrangements: ARR.replace('arrangement tab', 'arrangement "Tab"') },
      ['bad-id'],
    ],
    [
      'no meter: sections start in 4/4',
      { meta: META.replace('\n  meter: 4/4', '') },
      ['missing-meta'],
    ],
    [
      'a feature that is not implemented',
      { meta: `${META}\n  requires: tracks pickup` },
      ['unsupported-feature', 'unsupported-feature'],
    ],
    [
      'a label missing in the second voice',
      {
        tracks: `${TRACK}\n  voices: hi lo`,
        arrangements: ARR.replace('| :1 0.6', '| hi: :1 0.6 & :1 0.5'),
      },
      ['missing-voice-label'],
    ],
  ])('%s', (_, parts, codes) => {
    expect(codesOf(mussText(parts))).toEqual(codes)
  })

  it('keeps section origins and unknown section attributes', () => {
    const r = parseWork(
      mussText({
        arrangements: ARR.replace('section a', 'section a origin=s~tab@1:v#1/0 x=1 x-acme=2'),
      }),
    )
    expect(r.ok && r.warnings.map((w) => w.code)).toEqual(['unknown-attribute'])
    expect(r.ok && r.work.arrangements[0]!.sections[0]).toMatchObject({
      origin: { song: 's', arrangement: 'tab', rev: '1', section: 'v', occurrence: 1, bar: 0 },
      extra: { x: '1', 'x-acme': '2' },
    })
  })

  it('keeps an unknown block without a head and its lines at column 1 that are not words', () => {
    const r = parseWork(mussText({ tracks: `${TRACK}\n\nnotes\n* first\n  second` }))
    expect(r.ok && r.work.extraBlocks).toEqual([
      { word: 'notes', head: '', lines: ['* first', 'second'] },
    ])
    expect(r.ok && printWork(r.work)).toContain('\nnotes\n  * first\n  second\n')
  })

  it('keeps an unknown block with its indented lines and prints it after the tracks', () => {
    const text = mussText({
      tracks: `${mussText().split('\n').slice(11, 15).join('\n')}\n\nnotes theme\n  la la\n  la`,
    })
    const r = parseWork(text)
    expect(r.ok && r.warnings.map((w) => w.code)).toEqual(['unknown-block'])
    expect(r.ok && r.work.extraBlocks).toEqual([
      { word: 'notes', head: 'theme', lines: ['la la', 'la'] },
    ])
    expect(r.ok && printWork(r.work)).toContain('notes theme\n  la la\n  la\n')
  })
})

describe('muss reader: meta, tracks, arrangements', () => {
  it.each([
    [
      'a duplicate and an empty key',
      { meta: `${META}\n  title: Again\n  tool:` },
      ['duplicate-key', 'empty-value'],
    ],
    [
      'no composer nor artist',
      { meta: META.replace('  composer: Traditional\n', '') },
      ['missing-meta'],
    ],
    ['no license', { meta: META.replace('  license: CC0-1.0\n', '') }, ['missing-meta']],
    [
      'an unknown meta key (x-… is silent)',
      { meta: `${META}\n  album: X\n  x-acme-id: 7` },
      ['unknown-meta'],
    ],
    [
      'bad values',
      { meta: META.replace('id: case', 'id: Case').replace('100', 'fast') },
      ['bad-id', 'bad-tempo'],
    ],
    [
      'a bad source kind and a bad hash',
      { meta: `${META}\n  source-kind: tape\n  source-hash: abc` },
      ['bad-list-value', 'bad-hash'],
    ],
    [
      'a track without family and instrument',
      { tracks: 'track guitar\n  tuning: E2 A2 D3 G3 B3 E4' },
      ['missing-track-key', 'missing-track-key'],
    ],
    [
      'a fretted track without tuning',
      { tracks: 'track guitar\n  family: fretted\n  instrument: g' },
      ['missing-track-key'],
    ],
    [
      'an unknown fretted key (x-… silent)',
      {
        tracks: `${mussText().split('\n').slice(11, 15).join('\n')}\n  strings-x: nylon\n  x-acme: 1`,
      },
      ['unknown-track-key'],
    ],
    [
      'bad tuning, capo, frets',
      {
        tracks:
          'track guitar\n  family: fretted\n  instrument: g\n  tuning: E2 H2\n  capo: 30\n  frets: 0',
      },
      ['bad-pitch', 'bad-capo', 'bad-frets'],
    ],
    [
      'a one-string tuning',
      { tracks: 'track guitar\n  family: fretted\n  instrument: g\n  tuning: E2' },
      ['bad-tuning'],
    ],
    [
      'an unknown arrangement key (x-… silent)',
      {
        arrangements: ARR.replace('  track: guitar', '  track: guitar\n  mood: calm\n  x-acme: 1'),
      },
      ['unknown-meta'],
    ],
    [
      'bad status and from',
      {
        arrangements: ARR.replace(
          '  track: guitar',
          '  track: guitar\n  status: final\n  from: Other',
        ),
      },
      ['bad-status', 'bad-id'],
    ],
    [
      'a bad absent aspect',
      { arrangements: ARR.replace('  track: guitar', '  track: guitar\n  absent: smell') },
      ['bad-list-value'],
    ],
    [
      'a bad follows id',
      {
        arrangements: `${ARR}\n\narrangement b\n  track: guitar\n  follows: Tab\nsection a\n| :1 0.5`,
      },
      ['bad-id'],
    ],
    [
      'tempo and meter of a follower',
      {
        arrangements: `${ARR}\n\narrangement b\n  track: guitar\n  follows: tab\n  tempo: 90\n  meter: 4/4\nsection a\n| :1 0.5`,
      },
      ['misplaced-attribute', 'misplaced-attribute'],
    ],
    [
      'name and role of a follower section',
      {
        arrangements: `${ARR}\n\narrangement b\n  track: guitar\n  follows: tab\nsection a "A" role=verse\n| :1 0.5`,
      },
      ['misplaced-attribute', 'misplaced-attribute'],
    ],
    ['an empty section', { arrangements: ARR.replace('| :1 0.6\n', '') }, ['empty-section']],
  ])('%s', (_, parts, codes) => {
    expect(codesOf(mussText(parts))).toEqual(codes)
  })

  it('reads overrides, provenance and the meter in effect of every section', () => {
    const r = parseWork(
      mussText({
        arrangements: [
          'arrangement tab "Tab"',
          '  track: guitar',
          '  level: 2',
          '  key: A minor',
          '  tempo: 90',
          '  meter: 3/4',
          '  arranger: Example Arranger',
          '  status: draft',
          '  review: reviewed',
          'section a',
          '| :2. 0.6',
          '| meter=2/4 :2 0.6',
          '| [Am]',
          'form a',
          '',
          'arrangement chords',
          '  track: guitar',
          '  notation: chart',
          '  follows: tab',
          'section a strum=D-D',
          '| [Am]',
          '| meter=2/4 [Am]',
          '| [Am]',
        ].join('\n'),
      }),
    )
    // The third bar of `tab` is a chord slot in a notes arrangement: checked by checkSong.
    expect(!r.ok && r.issues.map((i) => i.code)).toEqual(['missing-beats'])
  })
})

describe('parseWork: the header and the lexis', () => {
  it.each([
    ['muss 2', ['unsupported-version']],
    ['muss', ['bad-header']],
    ['MUSS 1', ['bad-header']],
  ])('%s', (head, codes) => {
    expect(codesOf(mussText({ head }))).toEqual(codes)
  })

  it('takes a BOM and CR LF, refuses a too large text', () => {
    expect(parseWork(`﻿${mussText().replace(/\n/g, '\r\n')}`).ok).toBe(true)
    expect(codesOf(`muss 1\n${'#'.repeat(600 * 1024)}`)).toEqual(['too-large'])
  })

  it('checks the file hash against the head and the arrangement hashes', () => {
    const zeros = `sha256-${'0'.repeat(64)}`
    const end = (hash: string) => mussText({ tail: `\n\nend\n  hash: ${hash}` })
    expect(codesOf(end(zeros))).toEqual(['hash-mismatch'])
    // An unknown algorithm is reported by the reader and not checked.
    expect(codesOf(end(`blake3-${'0'.repeat(64)}`))).toEqual(['unsupported-hash'])
  })

  it('reads `end` last: its hash only, then blank lines and comments', () => {
    const r = parseWork(mussText({ tail: '\n\nend\n\n# done\n' }))
    expect(r.ok && r.work.end).toEqual({})
    // The comment after `end` is kept, at the end of the file.
    expect(r.ok && printWork(r.work).endsWith('form a\n\nend\n# done\n')).toBe(true)
    const zeros = { ...(r.ok ? r.work : undefined)!, end: { hash: `sha256-${'0'.repeat(64)}` } }
    expect(printWork(zeros, { hashes: false }).endsWith('form a\n\nend\n# done\n')).toBe(true)
    expect(codesOf(mussText({ tail: '\n\nend now\n  x-acme: 1' }))).toEqual([
      'unexpected-text',
      'misplaced-key',
    ])
    expect(codesOf(mussText({ tail: '\n\nend\n  stray line' }))).toEqual(['content-after-end'])
    // `muss : 1` is a key line, not a header; a header after `end` is the next work.
    expect(codesOf(mussText({ meta: `${META}\n  muss : 1` }))).toEqual(['unknown-meta'])
    expect(codesOf(mussText({ tail: '\n\nend\nmuss 1' }))).toEqual(['misplaced-header'])
  })
})

describe('parseWork: the skeleton of a follower', () => {
  const LEAD = [
    'arrangement tab',
    '  track: guitar',
    'section a swing=0.6',
    '|: ending=1 tempo=90 swing=0.6 meter=2/4 :2 0.6 :|',
    '| ending=2 meter=2/4 :2 0.6',
    'form a',
  ].join('\n')
  const follower = (bars: string, header = 'section a') =>
    `${LEAD}\n\narrangement b\n  track: guitar\n  follows: tab\n${header}\n${bars}`
  it.each([
    ['repeat-end', '|: ending=1 tempo=90 swing=0.6 meter=2/4 :2 0.5 :|x3'],
    ['ending', '|: ending=2 tempo=90 swing=0.6 meter=2/4 :2 0.5 :|'],
    ['tempo', '|: ending=1 tempo=80 swing=0.6 meter=2/4 :2 0.5 :|'],
    ['swing', '|: ending=1 tempo=90 swing=0.7 meter=2/4 :2 0.5 :|'],
    ['meter', '|: ending=1 tempo=90 swing=0.6 meter=4/4 :1 0.5 :|'],
  ])('a different %s is skeleton-frame', (attr, first) => {
    const r = parseWork(
      mussText({ arrangements: follower(`${first}\n| ending=2 meter=2/4 :2 0.5`) }),
    )
    expect(!r.ok && r.issues.map((i) => [i.code, i.args?.attr])).toEqual([['skeleton-frame', attr]])
  })

  it('the swing of a section is skeleton too', () => {
    const r = parseWork(
      mussText({
        arrangements: follower(
          '|: ending=1 tempo=90 swing=0.6 meter=2/4 :2 0.5 :|\n| ending=2 meter=2/4 :2 0.5',
          'section a swing=0.7',
        ),
      }),
    )
    expect(!r.ok && r.issues.map((i) => [i.code, i.args?.attr])).toEqual([
      ['skeleton-frame', 'swing'],
    ])
  })

  it('reports a problem of an inherited section once, where it is written', () => {
    const r = parseWork(
      mussText({
        arrangements: [
          'arrangement tab',
          '  track: guitar',
          'section a',
          '| :1 0.6{bd}',
          'section b',
          '| :1 0.5',
          'form a b',
          '',
          'arrangement b',
          '  track: guitar',
          '  follows: tab',
          'section b',
          '| :1 0.4',
        ].join('\n'),
      }),
    )
    expect(r.ok && r.warnings.map((w) => `${w.line} ${w.code}`)).toEqual([
      '20 brush-on-single-note',
    ])
  })
})

describe('muss reader: recovery without cascades', () => {
  const ARR = 'arrangement tab\n  track: guitar\nsection a\n| :1 0.6\nform a'

  it('a misspelled `arrangement` does not hand its sections to the previous arrangement', () => {
    const codes = codesOf(
      mussText({
        arrangements: `${ARR}\n\narangement solo\n  track: guitar\nsection a\n| :1 0.5\nform a`,
      }),
    )
    expect(codes).toContain('misspelled-block')
    expect(codes).toContain('block-order')
    expect(codes).not.toContain('duplicate-section')
    expect(codes).not.toContain('duplicate-block')
  })

  it('a misspelled `section` spares only its own arrangement the cascade', () => {
    const codes = codesOf(
      mussText({
        arrangements: `arrangement tab\n  track: guitar\nsecton a\n| :1 0.6\nform a\n\narrangement two\n  track: guitar\nform a`,
      }),
    )
    expect(codes.sort()).toEqual(['block-order', 'missing-block', 'misspelled-block'])
  })

  it('a key without its colon is named once: composer, and `track` (a keyword too)', () => {
    const meta = mussText().split('\n').slice(2, 10).join('\n').replace('composer:', 'composer')
    expect(codesOf(mussText({ meta }))).toEqual(['bad-key-line'])
    expect(
      codesOf(
        mussText({ arrangements: 'arrangement tab\n  track guitar\nsection a\n| :1 0.6\nform a' }),
      ),
    ).toEqual(['bad-key-line'])
  })

  it('a key of another family is no key of this track', () => {
    const tracks =
      'track piano\n  family: keyboard\n  instrument: piano-88\n  voices: rh lh\n  tuning E2'
    const r = parseWork(
      mussText({
        tracks,
        arrangements:
          'arrangement keys\n  track: piano\nsection a\n| rh: :1 C4 & lh: :1 C3\nform a',
      }),
      { families: CORE_FAMILIES },
    )
    expect(r.ok ? [] : r.issues.map((i) => i.code)).toEqual(['unexpected-line'])
  })

  it('a fretted track needs its tuning even when no module reads its atoms', () => {
    const tracks = 'track guitar\n  family: fretted\n  instrument: guitar-6-std'
    const r = parseWork(mussText({ tracks }), { families: { keyboard: KEYBOARD } })
    expect(r.ok ? [] : r.issues.map((i) => i.code)).toContain('missing-track-key')
  })
})

describe('muss reader: a section header names what is broken', () => {
  const codes = (header: string) =>
    codesOf(
      mussText({ arrangements: `arrangement tab\n  track: guitar\n${header}\n| :1 0.6\nform a` }),
    )
  it('an attribute twice, an empty value, a known attribute without its value', () => {
    expect(codes('section a ring ring')).toEqual(['duplicate-attribute'])
    expect(codes('section a role=')).toEqual(['empty-value'])
    expect(codes('section a swing')).toEqual(['empty-value'])
    expect(codes('section a ring=1')).toEqual(['bad-section-header'])
  })

  it('a name: closed, followed by a blank, not empty', () => {
    expect(codes('section a "Verse')).toEqual(['bad-section-header'])
    expect(codes('section a "Verse"x')).toEqual(['bad-section-header'])
    expect(codes('section a ""')).toEqual(['empty-value'])
    expect(codes('section a "Ver\\')).toEqual(['bad-section-header'])
  })

  it('an id: present, a slug; an origin that reads', () => {
    expect(codes('section')).toEqual(['bad-section-header'])
    expect(codes('section A')).toContain('bad-id')
    expect(codes('section a origin=nope')).toEqual(['bad-origin'])
  })

  it('a form names sections by id', () => {
    expect(
      codesOf(
        mussText({
          arrangements: 'arrangement tab\n  track: guitar\nsection a\n| :1 0.6\nform a B',
        }),
      ),
    ).toEqual(['bad-id'])
  })
})

describe('muss reader: the family name', () => {
  const family = (name: string) => {
    const r = parseWork(
      `muss 1\n\n${META}\n\n${TRACK.replace('family: fretted', `family: ${name}`)}\n\n${ARR}\n`,
    )
    return r.ok ? r.warnings : r.issues
  }
  it.each([
    ['freted', 'fretted'],
    ['keybord', 'keyboard'],
    ['guitar', 'fretted'],
    ['piano', 'keyboard'],
    ['drums', 'percussion'],
  ])('%s is a mistake: an error that names %s', (name, meant) => {
    const [issue] = family(name)
    expect(issue).toMatchObject({ code: 'unknown-family', args: { family: name }, hint: meant })
  })

  it('a name that is not a slug is an error without a hint', () => {
    const [issue] = family('Ab%')
    expect(issue?.code).toBe('unknown-family')
    expect(issue?.hint).toBeUndefined()
  })

  it('any other slug is a family this reader does not know: opaque, a warning', () => {
    expect(family('harp').map((i) => i.code)).toEqual(['opaque-family'])
    expect(family('constructor').map((i) => i.code)).toEqual(['opaque-family'])
  })
})
