import { describe, expect, it } from 'vitest'

import { KEYBOARD } from './families/keyboard'
import { issueLine, issuesOf } from './fixtures.spec-helpers'
import { mussText } from './muss.spec-helpers'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import type { SongTrack } from './types'

/**
 * The names a JavaScript object has without owning them (`constructor`, `toString`, …) are the
 * author's text like any other: a table of the reader must not find them (corpus:
 * `valid/prototype-names`, `invalid/unsupported-hash/prototype-name`).
 */

const ARR = (section: string, bar: string) =>
  ['arrangement tab', '  track: guitar', section, bar, 'form a'].join('\n')
const lines = (arrangements: string) => issuesOf(mussText({ arrangements })).map(issueLine)

describe('names of Object.prototype', () => {
  it('`constructor=` of a section and of a bar is an unknown attribute, not a duplicate', () => {
    expect(lines(ARR('section a constructor=1', '| constructor=2 :1 0.6'))).toEqual([
      '19:11:11 warning unknown-attribute key=constructor',
      '20:3:11 warning unknown-attribute key=constructor',
    ])
  })

  it.each([
    'constructor',
    'toString',
    'valueOf',
    'hasOwnProperty',
    'isPrototypeOf',
    'propertyIsEnumerable',
    'toLocaleString',
  ])('the effect {%s} is unknown, kept and printed back', (key) => {
    const text = mussText({ arrangements: ARR('section a', `| :1 0.6{${key}}`) })
    const r = parseWork(text)
    if (!r.ok) throw new Error(r.issues.map(issueLine).join('\n'))
    expect(r.warnings.map(issueLine)).toEqual([
      `20:10:${key.length} warning unknown-effect effect=${key}`,
    ])
    expect(printWork(r.work)).toContain(`| :1 0.6{${key}}\n`)
  })

  it('`hash: constructor-…` is an unsupported algorithm, not a bad hash', () => {
    const arrangements = ARR('section a', '| :1 0.6').replace(
      '  track: guitar',
      '  track: guitar\n  hash: constructor-abc',
    )
    expect(lines(arrangements)).toEqual(['19:9:15 error unsupported-hash alg=constructor'])
  })

  it('an instrument named `constructor` has no known range', () => {
    const track = { family: 'keyboard', instrument: 'constructor' } as unknown as SongTrack
    expect(KEYBOARD.facts(track)).toEqual({})
    expect(KEYBOARD.facts({ ...track, instrument: 'piano-88' })).toEqual({ range: [21, 108] })
  })
})
