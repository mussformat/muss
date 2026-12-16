import { describe, expect, it } from 'vitest'

import { concat } from './algebra'
import type { SongIssue } from './codes'
import { issueLine } from './fixtures.spec-helpers'
import { printLyricLine, readLyricLine } from './lyrics'
import { mussText } from './muss.spec-helpers'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import { arrangement, embed } from './project'
import type { SongDoc } from './types'

const read = (text: string, layers = ['main', 'gb-text']) => {
  const issues: SongIssue[] = []
  return { line: readLyricLine(text, 7, layers, issues), issues: issues.map(issueLine) }
}

describe('a lyric line: strict lexis now, meaning later', () => {
  it('reads the tag — layer, stanza, both — and keeps the tokens as written', () => {
    expect(read('" Qui- et yard, /').line).toEqual({
      layer: 'main',
      tokens: ['Qui-', 'et', 'yard,', '/'],
    })
    expect(read('  "2 some= one _ * //').line).toEqual({
      layer: 'main',
      stanza: 2,
      tokens: ['some=', 'one', '_', '*', '//'],
    })
    expect(read('"gb-text.12 a~b \\_ #1').line).toEqual({
      layer: 'gb-text',
      stanza: 12,
      tokens: ['a~b', '\\_', '#1'],
    })
    // No tokens: the layer has no words here (stops the inheritance along `follows`).
    expect(read('"gb-text').line).toEqual({ layer: 'gb-text', tokens: [] })
  })

  it('names what is broken', () => {
    for (const [text, code] of [
      ['"0 a', 'bad-lyric-tag'],
      ['"100 a', 'bad-lyric-tag'],
      ['"Ru a', 'bad-lyric-tag'],
      ['"main. a', 'bad-lyric-tag'],
      ['"en a', 'unknown-lyrics'],
      ['" a -', 'bad-lyric-token'],
      ['" a =', 'bad-lyric-token'],
      ['" :8 a', 'bad-lyric-token'],
      ['" a\\', 'bad-lyric-token'],
    ] as const) {
      const r = read(text)
      expect(r.line).toBeUndefined()
      expect(r.issues.map((i) => i.split(' ')[2])).toEqual([code])
    }
    expect(read('" a', []).issues).toEqual(['7:1:1 error unknown-lyrics layer="'])
  })

  it('prints the default layer without its id', () => {
    expect(printLyricLine({ layer: 'main', stanza: 2, tokens: ['a'] }, 'main')).toBe('"2 a')
    expect(printLyricLine({ layer: 'main', tokens: [] }, 'main')).toBe('"')
    expect(printLyricLine({ layer: 'en', stanza: 1, tokens: ['a', 'b'] }, 'main')).toBe('"en.1 a b')
    expect(printLyricLine({ layer: 'en', tokens: ['a'] }, 'main')).toBe('"en a')
  })
})

const LAYERS = [
  'lyrics main "Main"',
  '  lang: en-US',
  '  author: Somebody',
  '  license: CC0-1.0',
  '  source: own',
  '  status: draft',
  '  x-acme: 1',
  '',
  'lyrics en',
  '  lang: en',
  '  of: main',
  '  license: CC0-1.0',
  '  source: own',
].join('\n')
const TRACK = mussText().split('\n').slice(11, 15).join('\n')

describe('layers of words in a work', () => {
  const text = mussText({
    tracks: `${TRACK}\n\n${LAYERS}`,
    arrangements: [
      'arrangement tab',
      '  track: guitar',
      'section a',
      '|: :2 0.6 0.5 :|',
      '"en.2 two too',
      '# a comment does not part the words from their bar',
      '"2 two',
      '" one one',
      'form a',
    ].join('\n'),
  })

  it('reads the layers and the lines of a bar in canonical order, and prints them back', () => {
    const r = parseWork(text)
    if (!r.ok) throw new Error(r.issues.map(issueLine).join('\n'))
    expect(r.work.lyrics).toEqual([
      {
        id: 'main',
        name: 'Main',
        lang: 'en-US',
        author: 'Somebody',
        license: 'CC0-1.0',
        source: 'own',
        status: 'draft',
        extra: { 'x-acme': '1' },
      },
      { id: 'en', lang: 'en', of: 'main', license: 'CC0-1.0', source: 'own' },
    ])
    const bar = r.work.arrangements[0]!.sections[0]!.bars[0]!
    expect(bar.lyrics!.map((l) => [l.layer, l.stanza])).toEqual([
      ['main', undefined],
      ['main', 2],
      ['en', 2],
    ])
    const printed = printWork(r.work)
    // The comment stays where it was, before the words.
    expect(printed).toContain(
      '|: :2 0.6 0.5 :|\n# a comment does not part the words from their bar\n" one one\n"2 two\n"en.2 two too\nform a',
    )
    expect(printed).toContain('lyrics main "Main"\n  lang: en-US\n  author: Somebody\n')
    const again = parseWork(printed)
    expect(again.ok && again.work).toStrictEqual(r.work)
  })

  it('a piece keeps the layers: projection, embedding, concatenation', () => {
    const r = parseWork(text)
    if (!r.ok) throw new Error('no work')
    const song = arrangement(r.work, 'tab') as SongDoc
    expect(song.lyrics?.map((l) => l.id)).toEqual(['main', 'en'])
    expect(embed(song).lyrics).toBe(r.work.lyrics)
    const other: SongDoc = { ...song, lyrics: [{ ...song.lyrics![1]!, id: 'us', lang: 'en-US' }] }
    const both = concat(song, other)
    expect(both.ok && both.value.lyrics?.map((l) => l.id)).toEqual(['main', 'en', 'us'])
    const bare: SongDoc = { ...song }
    delete (bare as { lyrics?: unknown }).lyrics
    const none = concat(bare, bare)
    expect(none.ok && 'lyrics' in none.value).toBe(false)
  })

  it('names a broken layer block', () => {
    const codes = (layer: string) => {
      const r = parseWork(mussText({ tracks: `${TRACK}\n\n${layer}` }))
      return r.ok ? [] : r.issues.map((i) => i.code)
    }
    const keys = '\n  lang: en\n  license: CC0-1.0\n  source: own'
    expect(codes(`lyrics 2main${keys}`)).toEqual(['bad-id'])
    expect(codes(`lyrics main two${keys}`)).toEqual(['bad-id'])
    expect(codes(`lyrics main ""${keys}`)).toEqual(['empty-value'])
    expect(codes('lyrics main\n  lang: en\n  license: CC0-1.0')).toEqual(['missing-lyrics-key'])
    expect(codes(`lyrics main${keys}\n  status: done`)).toEqual(['bad-status'])
  })

  it('a lyric line stands under a bar or another lyric line', () => {
    const codes = (arr: string) =>
      parseWork(mussText({ tracks: `${TRACK}\n\n${LAYERS}`, arrangements: arr })).ok
    expect(codes('arrangement tab\n  track: guitar\n" a\nsection a\n| :1 0.6\nform a')).toBe(false)
    expect(codes('arrangement tab\n  track: guitar\nsection a\n| :1 0.6\nform a\n" a')).toBe(false)
  })
})
