import { describe, expect, it } from 'vitest'

import type { BarReadContext } from './bar'
import { parseBar, printBar } from './bar'
import type { SongIssue } from './codes'
import type { OpaqueNote } from './family'
import { atomEnd, opaqueFamily } from './family'
import { issueLine } from './fixtures.spec-helpers'

const drums = opaqueFamily('percussion')
const ctx: BarReadContext<OpaqueNote, unknown> = {
  line: 1,
  meter: { num: 4, den: 4 },
  family: drums,
  track: undefined,
}
const read = (text: string) => {
  const issues: SongIssue[] = []
  const r = parseBar(text, ctx, issues)
  return { bar: r?.bar, issues: issues.map(issueLine) }
}

describe('family seam: where an atom ends', () => {
  it('stops at blanks, brackets, braces, bars, voices, colons and `=`', () => {
    for (const [text, end] of [
      ['hh rest', 2],
      ['F#4{t}', 3],
      ['sn)', 2],
      ['a=b', 1],
      ['rh:', 2],
      ['x&', 1],
      ['', 0],
    ] as const)
      expect(atomEnd(text, 0)).toBe(end)
  })
})

describe('an opaque family (no module): atoms and techniques are kept as text', () => {
  it('reads atoms, groups and techniques of any kind and prints them back as written', () => {
    const line = '| :8 hh (hh sn){x-acme-flam 2 roll} hh hh{ac} :2 wobble{x-acme-glide 3 ac}'
    const { bar, issues } = read(line)
    expect(issues).toEqual([])
    expect(bar!.voices[0]).toEqual([
      { dur: 480, notes: [{ atom: 'hh' }] },
      {
        dur: 480,
        notes: [{ atom: 'hh' }, { atom: 'sn' }],
        effects: ['x-acme-flam 2', 'roll'],
      },
      { dur: 480, notes: [{ atom: 'hh' }] },
      { dur: 480, notes: [{ atom: 'hh', effects: ['ac'] }] },
      { dur: 1920, notes: [{ atom: 'wobble', effects: ['x-acme-glide 3', 'ac'] }] },
    ])
    expect(printBar(bar!, { family: drums, track: undefined }, ctx.meter)).toBe(line)
  })

  it('prints a group of one note with beat techniques as a group: in the braces they would be the note\'s', () => {
    const line = '| :4 (hh){roll} (sn{ac}){x-acme-flam 2 roll} (bd) hh{roll}'
    const { bar, issues } = read(line)
    expect(issues).toEqual([])
    expect(bar!.voices[0]).toEqual([
      { dur: 960, notes: [{ atom: 'hh' }], effects: ['roll'] },
      { dur: 960, notes: [{ atom: 'sn', effects: ['ac'] }], effects: ['x-acme-flam 2', 'roll'] },
      { dur: 960, notes: [{ atom: 'bd' }] },
      { dur: 960, notes: [{ atom: 'hh', effects: ['roll'] }] },
    ])
    const printed = printBar(bar!, { family: drums, track: undefined }, ctx.meter)
    expect(printed).toBe('| :4 (hh){roll} (sn{ac}){x-acme-flam 2 roll} bd hh{roll}')
    expect(read(printed).bar).toEqual(bar)
  })

  it('does not take an attribute, a label or a comment for an atom', () => {
    expect(drums.startsNote('cue=up', 0)).toBe(false)
    expect(drums.startsNote('rh: C4', 0)).toBe(false)
    expect(drums.startsNote('#x', 0)).toBe(false)
    expect(drums.startsNote(' ', 0)).toBe(false)
    expect(read('| cue=up :1 hh').bar!.extra).toEqual({ cue: 'up' })
  })

  it('an atom that starts with `r` is an atom; `r` alone is the rest', () => {
    const { bar, issues } = read('| :4 ride r rock rh')
    expect(issues).toEqual([])
    expect(bar!.voices[0]).toEqual([
      { dur: 960, notes: [{ atom: 'ride' }] },
      { dur: 960, notes: [] },
      { dur: 960, notes: [{ atom: 'rock' }] },
      { dur: 960, notes: [{ atom: 'rh' }] },
    ])
  })

  it('keeps an extension attribute of a bar silently', () => {
    const { bar, issues } = read('| x-acme-cue=go cue=up :1 hh')
    expect(bar!.extra).toEqual({ 'x-acme-cue': 'go', cue: 'up' })
    expect(issues.map((i) => i.split(' ')[2])).toEqual(['unknown-attribute'])
  })
})
