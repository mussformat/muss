import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { secondsAt } from '../time/tempo'
import { concat, concatAll, empty, repeat, slice } from './algebra'
import { songArb } from './arbitraries.spec-helpers'
import { checkSong } from './check'
import { describeIssue } from './describe'
import { originOf, spanOfOrigin } from './origin'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import { arrangement, embed } from './project'
import { meaning } from './same-music.spec-helpers'
import type { Span } from './span'
import { spotAt, spotIndex, whole } from './span'
import { songTimeline } from './timeline'
import { songText } from './fixtures.spec-helpers'
import { docOf } from './samples.spec-helpers'
import type { SongDoc, SongRef } from './types'

/**
 * The laws of the song algebra on random valid songs: tab and chart, seven meters,
 * meter/tempo/strum/swing changes, repeats (whole, in the middle, `:|xN`) and voltas, multi-bar
 * strums, ties over bar lines, a form that comes back to a section.
 */

const REF: SongRef = { song: 'prop-song', arrangement: 'tab', rev: 'abc123' }
const RUNS = 500

interface Case {
  readonly doc: SongDoc
  /** Played-bar indices `x ≤ y ≤ z` in `0…bars`. */
  readonly x: number
  readonly y: number
  readonly z: number
}

const caseArb: fc.Arbitrary<Case> = fc
  .tuple(songArb, fc.nat(), fc.nat(), fc.nat())
  .map(([doc, p, q, r]) => {
    const n = songTimeline(doc).bars.length + 1
    const [x, y, z] = [p % n, q % n, r % n].sort((a, b) => a - b) as [number, number, number]
    return { doc, x, y, z }
  })

const spanOf = (doc: SongDoc, from: number, to: number): Span => {
  const t = songTimeline(doc)
  return { from: spotAt(t, from), to: spotAt(t, to) }
}

const ok = (r: ReturnType<typeof concat>): SongDoc => {
  if (!r.ok) throw new Error(r.code)
  return r.value
}

/** The fragment is a valid file — its work — that reads back to itself, with no errors of `checkSong`. */
function expectValidText(doc: SongDoc): void {
  const text = printWork(embed(doc))
  const r = parseWork(text)
  if (!r.ok) throw new Error(`${r.issues.map(describeIssue).join('\n')}\n${text}`)
  expect(arrangement(r.work, doc.arrangement)).toStrictEqual(doc)
  expect(checkSong(doc).filter((p) => p.severity === 'error')).toEqual([])
}

const seconds = (doc: SongDoc) => {
  const t = songTimeline(doc)
  return secondsAt(t.tempo, t.ticks)
}

describe('song algebra: laws', () => {
  it('(1) slice(d, whole(d)) ≡ d', () => {
    fc.assert(
      fc.property(songArb, (doc) => {
        const all = slice(doc, whole(doc), REF)
        expect(meaning(all)).toEqual(meaning(doc))
        expectValidText(all)
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('(2) concat is associative; empty is its identity; concat plays a, then b', () => {
    fc.assert(
      fc.property(songArb, songArb, songArb, (a, b0, c0) => {
        // The same notation: a chart and notes do not concatenate (checked below).
        const same = { notation: a.notation, arrangement: a.arrangement }
        const b = { ...b0, ...same } as SongDoc
        const c = { ...c0, ...same } as SongDoc
        if (b0.notation !== a.notation || c0.notation !== a.notation) {
          expect(concat(a, a.notation === b0.notation ? c0 : b0)).toEqual({
            ok: false,
            code: 'incompatible-notation',
          })
          return
        }
        const left = ok(concat(ok(concat(a, b)), c))
        const right = ok(concat(a, ok(concat(b, c))))
        expect(meaning(left)).toEqual(meaning(right))
        expect(concat(empty(a), b)).toEqual({ ok: true, value: b })
        expect(concat(a, empty(b))).toEqual({ ok: true, value: a })
        const ab = ok(concat(a, b))
        const ta = songTimeline(a).bars.length
        const mab = meaning(ab)
        expect(meaning(ab, { to: ta })).toEqual(meaning(a))
        expect(meaning(ab, { from: ta })).toEqual(meaning(b))
        expect(mab.ticks).toBe(meaning(a).ticks + meaning(b).ticks)
        expect(seconds(ab)).toBeCloseTo(seconds(a) + seconds(b), 6)
        expectValidText(left)
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('(3) the cut: concat(slice(d, [x, y)), slice(d, [y, z))) ≡ slice(d, [x, z)) — a tie at y is struck', () => {
    fc.assert(
      fc.property(caseArb, ({ doc, x, y, z }) => {
        const xz = slice(doc, spanOf(doc, x, z))
        const glued = ok(concat(slice(doc, spanOf(doc, x, y)), slice(doc, spanOf(doc, y, z))))
        expect(meaning(glued, { ties: 'ignore' })).toEqual(meaning(xz, { ties: 'ignore' }))
        // The only difference: ties whose origin is cut off at y.
        const t = songTimeline(doc)
        const atY = (t.bars[y]?.start ?? t.ticks) - (t.bars[x]?.start ?? t.ticks)
        const a = new Set(meaning(glued).notes)
        for (const n of meaning(xz).notes)
          if (!a.has(n))
            expect(JSON.parse(n)).toMatchObject([atY, expect.any(Number), { tie: true }])
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('(4) durations add up, in ticks and in seconds', () => {
    fc.assert(
      fc.property(caseArb, ({ doc, x, y, z }) => {
        const t = songTimeline(doc)
        const tick = (i: number) => t.bars[i]?.start ?? t.ticks
        const [xy, yz, xz] = [
          slice(doc, spanOf(doc, x, y)),
          slice(doc, spanOf(doc, y, z)),
          slice(doc, spanOf(doc, x, z)),
        ]
        const ticks = (d: SongDoc) => songTimeline(d).ticks
        expect(ticks(xy) + ticks(yz)).toBe(ticks(xz))
        expect(ticks(xz)).toBe(tick(z) - tick(x))
        expect(seconds(xy) + seconds(yz)).toBeCloseTo(seconds(xz), 6)
        expect(seconds(xz)).toBeCloseTo(
          secondsAt(t.tempo, tick(z)) - secondsAt(t.tempo, tick(x)),
          6,
        )
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('(5) a slice is a valid text: it reads back equal and passes checkSong', () => {
    fc.assert(
      fc.property(caseArb, ({ doc, x, z }) => {
        if (x === z) return
        expectValidText(slice(doc, spanOf(doc, x, z), REF))
        expectValidText(slice(doc, spanOf(doc, x, z)))
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('(6) toMusic(slice(d, s)) is the music of d in s, shifted to 0', () => {
    fc.assert(
      fc.property(caseArb, ({ doc, x, z }) => {
        expect(meaning(slice(doc, spanOf(doc, x, z)))).toEqual(meaning(doc, { from: x, to: z }))
      }),
      { numRuns: RUNS },
    )
  }, 60_000)

  it('origin: every bar of a slice leads back to the bar of the song it came from', () => {
    fc.assert(
      fc.property(caseArb, ({ doc, x, z }) => {
        const span = spanOf(doc, x, z)
        const part = slice(doc, span, REF)
        const source = (r: SongRef) => (r.song === REF.song ? doc : undefined)
        const t = songTimeline(doc)
        const ft = songTimeline(part)
        ft.bars.forEach((b, i) => {
          expect(originOf(part, b.start, source, ft)).toEqual({
            ...REF,
            section: doc.sections[t.bars[x + i]!.section]!.id,
            occurrence: t.bars[x + i]!.occurrence,
            ...spotAt(t, x + i),
          })
        })
        expect(spanOfOrigin(part, source)).toEqual(x === z ? [] : [{ ref: REF, span }])
        // A loop of the piece is still the same piece of the song.
        expect(spanOfOrigin(repeat(part, 2), source)).toEqual(
          x === z
            ? []
            : [
                { ref: REF, span },
                { ref: REF, span },
              ],
        )
      }),
      { numRuns: RUNS },
    )
  }, 60_000)
})

describe('song algebra: units', () => {
  const doc = fc.sample(songArb, { numRuns: 1, seed: 7 })[0]!

  it('a span must not run backwards; spots must be played', () => {
    const t = songTimeline(doc)
    expect(() => slice(doc, { from: spotAt(t, 1), to: spotAt(t, 0) })).toThrow(RangeError)
    expect(() => spotIndex(t, { at: 0, bar: 99, pass: 1 })).toThrow(RangeError)
    expect(() => spotIndex(t, { at: 99, bar: 0, pass: 1 })).toThrow(RangeError)
    expect(() => spotAt(t, t.bars.length + 1)).toThrow(RangeError)
  })

  it('a kept repeat whose start is implied keeps it when the group before it is unrolled', () => {
    const d = docOf(
      songText({
        body: ['section a', '| :1 0.6', '| :1 1.6 :|', '| :1 2.6', '| :1 3.6 :|'].join('\n'),
        form: 'a a',
      }),
    )
    const part = slice(d, { from: { at: 0, bar: 0, pass: 2 }, to: { at: 1, bar: 0, pass: 1 } })
    const frets = songTimeline(part).bars.map(
      (b) => part.sections[b.section]!.bars[b.bar]!.voices[0]![0]!.notes[0]!.fret,
    )
    expect(frets).toEqual([0, 1, 2, 3, 2, 3])
    expect(part.sections[0]!.bars[2]!.repeatStart).toBe(true)
  })

  it('an empty span is the empty song; with a ref it records where from', () => {
    const t = songTimeline(doc)
    const none = slice(doc, { from: spotAt(t, 0), to: spotAt(t, 0) }, REF)
    expect(none).toStrictEqual({ ...empty(doc), meta: { ...doc.meta, origin: [REF] } })
    expect(whole(empty(doc))).toEqual({
      from: { at: 0, bar: 0, pass: 1 },
      to: { at: 0, bar: 0, pass: 1 },
    })
  })

  it('concat needs the same track and kind; concatAll stops at the first error', () => {
    const other = { ...doc, track: { ...doc.track, capo: 2 } }
    expect(concat(doc, other)).toEqual({ ok: false, code: 'incompatible-track' })
    const dropD = {
      ...doc,
      track: {
        ...doc.track,
        tuning: [{ step: 'D', alter: 0, octave: 2 }, ...doc.track.tuning.slice(1)],
      },
    } as SongDoc
    expect(concat(doc, dropD)).toEqual({ ok: false, code: 'incompatible-track' })
    expect(concat(doc, { ...doc, track: { ...doc.track, instrument: 'x' } }).ok).toBe(false)
    expect(concat(doc, { ...doc, track: { ...doc.track, tuning: [] } }).ok).toBe(false)
    expect(concatAll(doc, other, doc)).toEqual({ ok: false, code: 'incompatible-track' })
    expect(concatAll(doc)).toEqual({ ok: true, value: doc })
    const three = ok(concatAll(doc, doc, doc))
    expect(meaning(three)).toEqual(meaning(repeat(doc, 3)))
    expect(three.form.length).toBe(3 * doc.form.length)
    expect(new Set(three.sections.map((s) => s.id)).size).toBe(three.sections.length)
  })

  it('concat keeps the meta of a with the origins of both, the wider neck', () => {
    const a = { ...doc, meta: { ...doc.meta, origin: [REF] } }
    const b = {
      ...doc,
      meta: { ...doc.meta, origin: [REF, { song: 'b', rev: '1' }] },
      track: { ...doc.track, frets: 24 },
    }
    const ab = ok(concat(a, b))
    expect(ab.meta.origin).toEqual([REF, { song: 'b', rev: '1' }])
    expect(ab.track.frets).toBe(24)
    const plain = { ...doc, meta: { ...doc.meta } }
    delete (plain.meta as { origin?: unknown }).origin
    expect(ok(concat(plain, plain)).meta.origin).toBeUndefined()
  })

  it('repeat: n times the form; 0 — empty; a bad count throws', () => {
    expect(repeat(doc, 0)).toStrictEqual(empty(doc))
    expect(repeat(doc, 1)).toStrictEqual(doc)
    expect(() => repeat(doc, -1)).toThrow(RangeError)
    expect(() => repeat(doc, 1.5)).toThrow(RangeError)
  })
})

describe('song algebra: the key, dynamic and hairpin of a cut', () => {
  it('a cut of an unrolled repeat writes `key=none` where the source had no key', () => {
    const doc = docOf(songText({ body: 'section a\n|: :1 0.6\n| key=D-major :1 0.5 :|' }))
    const t = songTimeline(doc)
    const span = { from: spotAt(t, 1), to: whole(doc).to }
    const piece = slice(doc, span, REF)
    const d = { tonic: { step: 'D', alter: 0 }, mode: 'major' }
    // b1 (D), the repeat's return b0 (no key there: `none`), b1 again (its own `key=`).
    expect(piece.sections[0]!.bars.map((b) => b.key)).toEqual([d, 'none', d])
    expect(meaning(piece)).toEqual(meaning(doc, { from: 1 }))
    const printed = printWork(embed(piece))
    expect(printed).toContain('| key=none :1 0.6')
    expect(parseWork(printed).ok).toBe(true)
  })
})

describe('concat needs one family', () => {
  it('a track of another family is incompatible, even with the same instrument and tuning', () => {
    const a = docOf(songText({ body: 'section a\n| :1 0.6' }))
    const b = { ...a, track: { ...a.track, family: 'x-acme-other' } }
    expect(concat(a, b)).toEqual({ ok: false, code: 'incompatible-track' })
  })
})
