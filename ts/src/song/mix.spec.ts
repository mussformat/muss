import { describe, expect, it } from 'vitest'

import { concatAll, slice } from './algebra'
import { mix } from './mix'
import { originOf, spanOfOrigin } from './origin'
import { mussText } from './muss.spec-helpers'
import { parseWork } from './parse-work'
import { arrangement, skeletonRev } from './project'
import { meaning } from './same-music.spec-helpers'
import { songTimeline } from './timeline'
import type { SongDoc, SongRef, TabNote, WorkDoc } from './types'

const TRACKS = [
  'track guitar',
  '  family: fretted',
  '  instrument: guitar-6-std',
  '  tuning: E2 A2 D3 G3 B3 E4',
  '',
  'track low',
  '  family: fretted',
  '  instrument: guitar-6-std',
  '  tuning: D2 A2 D3 G3 B3 E4',
].join('\n')

const ARRANGEMENTS = [
  'arrangement melody',
  '  track: guitar',
  'section a',
  '| :2 0.1 2.1',
  'section b',
  '| :2 3.1 0.1',
  'form a b a',
  '',
  'arrangement full',
  '  track: guitar',
  '  follows: melody',
  'section a',
  '| :2 0.1 (2.1 0.4)',
  'section b',
  '| :2 0.4 3.1',
  '',
  'arrangement strum',
  '  track: guitar',
  '  notation: chart',
  '  follows: melody',
  'section a strum=>D-D-',
  '| [Am]',
  'section b strum=>D-D-',
  '| [C]',
  '',
  'arrangement drop',
  '  track: low',
  '  follows: melody',
  'section a',
  '| :2 0.1 2.1',
  'section b',
  '| :2 3.1 0.1',
  '',
  'arrangement other',
  '  track: guitar',
  'section a',
  '| :1 0.6',
  '| :1 0.6',
  'form a',
].join('\n')

const read = parseWork(mussText({ tracks: TRACKS, arrangements: ARRANGEMENTS }))
if (!read.ok) throw new Error(read.issues.map((i) => i.code).join())
// Every track is fretted: the notes are tab notes.
const work = read.work as WorkDoc<TabNote>
const song = (id: string) => arrangement(work, id)!

describe('mix', () => {
  it('W4: the mix is the concatenation of the slices of the form runs', () => {
    const r = mix(work, 'melody', { b: 'full' })
    if (!r.ok) throw new Error(r.code)
    const rev = skeletonRev(song('melody'))
    const ref = (arr: string) => ({ song: 'case', arrangement: arr, rev })
    const run = (doc: SongDoc, at: number, to: number, arr: string) =>
      slice(doc, { from: { at, bar: 0, pass: 1 }, to: { at: to, bar: 0, pass: 1 } }, ref(arr))
    const glued = concatAll(
      run(song('melody'), 0, 1, 'melody'),
      run(song('full'), 1, 2, 'full'),
      run(song('melody'), 2, 3, 'melody'),
    )
    expect(glued.ok && glued.value).toStrictEqual(r.value)
    expect(r.value.sections.map((s) => s.origin?.arrangement)).toEqual(['melody', 'full', 'melody'])
    expect(r.value.meta.origin).toEqual([ref('melody'), ref('full')])
  })

  it('a run of entries from one arrangement is one slice; no choice is the base in one piece', () => {
    const whole = mix(work, 'full', {})
    expect(whole.ok && meaning(whole.value)).toEqual(meaning(song('full')))
    const all = mix(work, 'melody', { a: 'full', b: 'full' })
    expect(all.ok && all.value.form).toEqual(['a', 'b', 'a-2'])
    expect(all.ok && meaning(all.value)).toEqual(meaning(song('full')))
  })

  it('names what does not mix', () => {
    expect(mix(work, 'none', {})).toEqual({ ok: false, code: 'unknown-arrangement', at: 'none' })
    expect(mix(work, 'melody', { c: 'full' })).toEqual({
      ok: false,
      code: 'unknown-section',
      at: 'c',
    })
    expect(mix(work, 'melody', { a: 'gone' })).toEqual({
      ok: false,
      code: 'unknown-arrangement',
      at: 'gone',
    })
    expect(mix(work, 'melody', { a: 'other' })).toEqual({
      ok: false,
      code: 'unaligned',
      at: 'other',
    })
    expect(mix(work, 'melody', { a: 'strum' })).toEqual({
      ok: false,
      code: 'incompatible-notation',
      at: 'strum',
    })
    expect(mix(work, 'melody', { a: 'drop' })).toEqual({
      ok: false,
      code: 'incompatible-track',
      at: 'drop',
    })
  })

  it('pairs keep the order of the caller and the last choice of a section wins, as a Map does', () => {
    const pairs: [string, string][] = [
      ['a', 'full'],
      ['b', 'full'],
      ['a', 'melody'],
    ]
    const r = mix(work, 'melody', pairs)
    expect(r.ok && r.value.sections.map((s) => s.origin?.arrangement)).toEqual([
      'melody',
      'full',
      'melody',
    ])
    expect(mix(work, 'melody', new Map(pairs))).toEqual(r)
    // Checked in order: the first bad pair is named.
    expect(
      mix(work, 'melody', [
        ['b', 'other'],
        ['c', 'full'],
      ]),
    ).toEqual({ ok: false, code: 'unaligned', at: 'other' })
    expect(
      mix(work, 'melody', [
        ['c', 'full'],
        ['b', 'other'],
      ]),
    ).toEqual({ ok: false, code: 'unknown-section', at: 'c' })
  })

  it('a section named `constructor` mixes like any other', () => {
    const renamed = parseWork(
      mussText({
        tracks: TRACKS,
        arrangements: ARRANGEMENTS.replace(/\ba\b/g, 'constructor'),
      }),
    )
    if (!renamed.ok) throw new Error(renamed.issues.map((i) => i.code).join())
    const w = renamed.work as WorkDoc<TabNote>
    const r = mix(w, 'melody', { b: 'full' })
    expect(r.ok && r.value.sections.map((s) => s.origin?.arrangement)).toEqual([
      'melody',
      'full',
      'melody',
    ])
    const all = mix(w, 'melody', { constructor: 'full' })
    expect(all.ok && all.value.sections.map((s) => s.origin?.arrangement)).toEqual([
      'full',
      'melody',
      'full',
    ])
  })

  it('an empty form mixes to the base itself', () => {
    const [melody, ...rest] = work.arrangements
    const empty = { ...work, arrangements: [{ ...melody!, form: [] }, ...rest] }
    expect(mix(empty, 'melody', {})).toEqual({ ok: true, value: arrangement(empty, 'melody') })
  })
})

describe('the origins of a mix', () => {
  it('a source is asked once per song, arrangement and rev: aligned arrangements share a rev', () => {
    const r = mix(work, 'melody', { b: 'full' })
    if (!r.ok) throw new Error(r.code)
    const asked: (string | undefined)[] = []
    // Only the melody is at hand: the bars from `full` have no reachable origin.
    const melodyOnly = (q: SongRef) => {
      asked.push(q.arrangement)
      return q.arrangement === 'melody' ? song('melody') : undefined
    }
    expect(spanOfOrigin(r.value, melodyOnly)).toBeUndefined()
    expect(asked).toEqual(['melody', 'full'])
    const t = songTimeline(r.value)
    const places = t.bars.map((b) => originOf(r.value, b.start, melodyOnly, t)?.arrangement)
    expect(places).toEqual(['melody', undefined, 'melody'])
    const both = (q: SongRef) => (q.arrangement === undefined ? undefined : song(q.arrangement))
    expect(spanOfOrigin(r.value, both)?.map((o) => o.ref.arrangement)).toEqual([
      'melody',
      'full',
      'melody',
    ])
  })
})
