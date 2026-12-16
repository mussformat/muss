import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { songArb, workArb } from './arbitraries.spec-helpers'
import { checkSong } from './check'
import { SONG_ISSUE_TABLE } from './codes'
import { describeIssue } from './describe'
import { mix } from './mix'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import { arrangement, chainOf, embed, skeletonRev } from './project'
import { meaning } from './same-music.spec-helpers'
import { songTimeline } from './timeline'
import type { SongDoc, TabNote, WorkDoc } from './types'

/**
 * The laws of a work on arbitrary works: a generated
 * song as the base arrangement and followers on its skeleton (`workArb`). The laws (1)–(6) of the
 * song algebra run on arbitrary songs in `algebra.spec.ts`.
 */

const RUNS = { numRuns: 1000 }
const project = (w: WorkDoc<TabNote>, id: string) => arrangement(w, id) as SongDoc

/** The timeline without the right hand: what alignment keeps. */
const skeleton = (s: SongDoc) => songTimeline(s).bars.map((b) => ({ ...b, strum: undefined }))

describe('work laws on arbitrary works', () => {
  it('W1: an arrangement embedded and projected back is itself', () => {
    fc.assert(
      fc.property(songArb, (s) => {
        expect(arrangement(embed(s), s.arrangement)).toStrictEqual(s)
      }),
      RUNS,
    )
  })

  it('W2: every projection of a valid work is a valid song, and prints as a file of itself', () => {
    fc.assert(
      fc.property(workArb, (w) => {
        for (const a of w.arrangements) {
          const s = project(w, a.id)
          const errors = checkSong(s).filter((p) => SONG_ISSUE_TABLE[p.code].severity === 'error')
          expect(errors).toEqual([])
          const again = parseWork(printWork(embed(s)))
          if (!again.ok) throw new Error(again.issues.map(describeIssue).join('\n'))
          expect(again.work).toStrictEqual(embed(s))
        }
      }),
      RUNS,
    )
  }, 60_000)

  it('W3: a follower has the rev and the timeline of its leader (the strum apart)', () => {
    fc.assert(
      fc.property(workArb, (w) => {
        const base = project(w, w.arrangements[0]!.id)
        for (const a of w.arrangements.slice(1)) {
          const s = project(w, a.id)
          expect(skeletonRev(s)).toBe(skeletonRev(base))
          expect(skeleton(s)).toEqual(skeleton(base))
        }
      }),
      RUNS,
    )
  }, 60_000)

  it('W4: a mix plays every form entry as the arrangement chosen for its section', () => {
    fc.assert(
      fc.property(
        workArb,
        fc.array(fc.nat(), { maxLength: 3 }),
        fc.array(fc.nat(), { maxLength: 3 }),
        (w, sectionPicks, arrangementPicks) => {
          const baseId = w.arrangements[0]!.id
          const base = project(w, baseId)
          const bySection: Record<string, string> = {}
          sectionPicks.forEach((p, i) => {
            const id = w.arrangements[(arrangementPicks[i] ?? 0) % w.arrangements.length]!.id
            bySection[base.sections[p % base.sections.length]!.id] = id
          })
          const r = mix(w, baseId, bySection)
          if (!r.ok) throw new Error(r.code)
          const t = songTimeline(base)
          t.bars.forEach((b, i) => {
            const id = bySection[base.form[b.form]!] ?? baseId
            const window = { from: i, to: i + 1, ties: 'ignore' as const }
            expect(meaning(r.value, window)).toEqual(meaning(project(w, id), window))
          })
        },
      ),
      RUNS,
    )
  }, 60_000)

  it('W5: a section a follower skips is the section of the arrangement it follows', () => {
    fc.assert(
      fc.property(workArb, (w) => {
        for (const a of w.arrangements.slice(1)) {
          const s = project(w, a.id)
          const lead = project(w, a.follows!)
          for (const section of s.sections)
            if (!chainOf(w, a.id)[0]!.sections.some((x) => x.id === section.id))
              expect(section).toStrictEqual(lead.sections.find((x) => x.id === section.id))
        }
      }),
      RUNS,
    )
  })

  it('W6: parse ∘ print is the identity on works; print is a fixed point', () => {
    fc.assert(
      fc.property(workArb, (w) => {
        const text = printWork(w)
        const r = parseWork(text)
        if (!r.ok) throw new Error(`${r.issues.map(describeIssue).join('\n')}\n${text}`)
        expect(r.work).toStrictEqual(w)
        expect(printWork(r.work)).toBe(text)
      }),
      RUNS,
    )
  }, 60_000)
})
