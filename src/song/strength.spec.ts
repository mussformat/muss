import { describe, expect, it } from 'vitest'

import { KEYBOARD } from './families/keyboard'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import { mussText } from './muss.spec-helpers'
import type { KeyNote, TabNote } from './types'

/** The first note of `bar` in a guitar tab, or the issue codes. */
function tabNote(bar: string): TabNote | string[] {
  const r = parseWork(mussText().replace('| :1 0.6', bar))
  if (!r.ok) return r.issues.map((i) => i.code)
  return r.work.arrangements[0]!.sections[0]!.bars[0]!.voices[0]![0]!.notes[0] as TabNote
}

const PIANO = 'track piano\n  family: keyboard\n  instrument: piano-88\n  voices: rh lh'
function keyNote(atom: string): KeyNote | string[] {
  const text = mussText({ tracks: PIANO }).replace(
    /arrangement tab[\s\S]*$/,
    `arrangement keys\n  track: piano\nsection a\n| rh: :1 ${atom} & lh: :1 C3\nform a\n`,
  )
  const r = parseWork(text, { families: { keyboard: KEYBOARD } })
  if (!r.ok) return r.issues.map((i) => i.code)
  expect(
    parseWork(printWork(r.work, { families: { keyboard: KEYBOARD } }), {
      families: { keyboard: KEYBOARD },
    }).ok,
  ).toBe(true)
  return r.work.arrangements[0]!.sections[0]!.bars[0]!.voices[0]![0]!.notes[0] as KeyNote
}

describe('the strength of a note', () => {
  it('fretted: `acc` and `vel N`, printed back', () => {
    expect(tabNote('| :1 0.6{acc vel 64}')).toMatchObject({ accent: true, velocity: 64 })
    expect(tabNote('| :1 0.6{acc 2}')).toEqual(['bad-effect'])
    expect(tabNote('| :1 0.6{vel}')).toEqual(['bad-effect'])
    expect(tabNote('| :1 0.6{vel 0}')).toEqual(['bad-effect'])
    expect(tabNote('| :1 0.6{vel 1.5}')).toEqual(['bad-effect'])
  })

  it('keyboard: the same techniques', () => {
    expect(keyNote('C4{acc}')).toMatchObject({ accent: true })
    expect(keyNote('C4{vel 127 g}')).toMatchObject({ velocity: 127, ghost: true })
    expect(keyNote('C4{vel 128}')).toEqual(['bad-effect'])
  })
})

describe('the dynamic and the key of a bar', () => {
  it('values outside their lists are errors', () => {
    expect(tabNote('| hairpin=up :1 0.6')).toEqual(['bad-list-value'])
    expect(tabNote('| dyn=loud :1 0.6')).toEqual(['bad-list-value'])
    expect(tabNote('| key=H-minor :1 0.6')).toEqual(['bad-key'])
    expect(tabNote('| dyn=ff hairpin=dim key=Bb-major :1 0.6')).toMatchObject({ string: 0 })
  })
})
