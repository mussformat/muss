import { describe, expect, it } from 'vitest'

import { parseWork, withHashes } from './parse-work'
import { printWork } from './print-work'
import { arrangement, chainOf, embed, skeletonRev } from './project'
import { mussText } from './muss.spec-helpers'
import type { WorkDoc } from './types'

const FILES = Object.entries(
  import.meta.glob<string>('../../../corpus/valid/*.muss', {
    eager: true,
    import: 'default',
    query: '?raw',
  }),
).filter(([path]) => !path.endsWith('.expected.muss'))

const works: [string, WorkDoc][] = FILES.map(([path, text]) => {
  const r = parseWork(text)
  if (!r.ok) throw new Error(path)
  return [path.replace(/^.*\//, ''), r.work]
})

describe('work and arrangement', () => {
  it.each(works)('%s: W1 — an arrangement embedded and projected back is itself', (_, work) => {
    for (const a of work.arrangements) {
      const song = arrangement(work, a.id)!
      expect(arrangement(embed(song), a.id)).toStrictEqual(song)
      // W2: the embedded song prints as a file that reads back to the same work.
      const again = parseWork(printWork(embed(song)))
      expect(again.ok && again.work).toStrictEqual(embed(song))
    }
  })

  it.each(works)('%s: W3 — a follower has the rev of its leader', (_, work) => {
    for (const a of work.arrangements)
      if (a.follows)
        expect(skeletonRev(arrangement(work, a.id)!)).toBe(
          skeletonRev(arrangement(work, a.follows)!),
        )
  })

  it('W5: a skipped section of a follower is the section of its leader', () => {
    const r = parseWork(
      mussText({
        arrangements: [
          'arrangement tab',
          '  track: guitar',
          'section a "A" role=verse swing=0.6',
          '| :1 0.6',
          'section b',
          '| :1 0.5',
          'form a b a',
          '',
          'arrangement more',
          '  track: guitar',
          '  follows: tab',
          '  key: E minor',
          '  status: draft',
          'section b ring origin=s~tab@1:v#1/0 x=1',
          '| :2 0.5 0.4',
        ].join('\n'),
      }),
    )
    if (!r.ok) throw new Error(r.issues.map((i) => i.code).join())
    const lead = arrangement(r.work, 'tab')!
    const more = arrangement(r.work, 'more')!
    expect(more.sections[0]).toBe(lead.sections[0])
    expect(more.sections[1]).toMatchObject({ id: 'b', ring: true, extra: { x: '1' } })
    expect(more.meta.status).toBe('draft')
    expect(arrangement(embed(more), 'more')).toStrictEqual(more)
    expect(more.form).toEqual(['a', 'b', 'a'])
    expect(more.key).toEqual({ tonic: { step: 'E', alter: 0 }, mode: 'minor' })
    expect(chainOf(r.work, 'more').map((a) => a.id)).toEqual(['more', 'tab'])
    expect(arrangement(r.work, 'none')).toBeUndefined()
    expect(chainOf(r.work, 'none')).toEqual([])
  })

  it('the rev ignores notes, key and notation, and changes with the frame', () => {
    const [, work] = works.find(([n]) => n === 'guitar-levels-and-chords.muss')!
    const melody = arrangement(work, 'melody')!
    const strum = arrangement(work, 'strum')!
    expect(strum.notation).toBe('chart')
    expect(skeletonRev(strum)).toBe(skeletonRev(melody))
    const bars = melody.sections[0]!.bars
    const repeated = {
      ...melody,
      sections: [
        {
          ...melody.sections[0]!,
          bars: [{ ...bars[0]!, repeatStart: true as const }, ...bars.slice(1)],
        },
      ],
    }
    expect(skeletonRev(repeated)).not.toBe(skeletonRev(melody))
    expect(skeletonRev(melody)).toMatch(/^[0-9a-f]{16}$/)
  })

  it('prints the reserved signature block and the meta of a converted file', () => {
    const r = parseWork(
      mussText({
        meta: [
          'meta',
          '  id: case',
          '  title: Case',
          '  title-en-us: A Case',
          '  title-en-gb: The Case',
          '  artist: Somebody',
          '  license: CC0-1.0',
          '  source: own',
          '  tempo: 100',
          '  meter: 4/4',
          '  key: D major',
          '  origin: other~tab@1a2b',
          '  source-license: CC-BY-4.0',
          `  source-hash: sha256-${'a'.repeat(64)}`,
        ].join('\n'),
        tail: '\nsignature ml-dsa-65\n  value: AAAA\n  key: publisher',
      }),
    )
    expect(r.ok && r.warnings.map((w) => w.code)).toEqual(['unsupported-signature'])
    const text = r.ok ? printWork(r.work) : ''
    // `title-<lang>` in code-point order of the tags.
    expect(text).toContain(
      '  title: Case\n  title-en-gb: The Case\n  title-en-us: A Case\n  artist: Somebody\n',
    )
    expect(text).toContain('  origin: other~tab@1a2b\n')
    const song = r.ok ? arrangement(r.work, 'tab')! : undefined
    expect(song && arrangement(embed(song), 'tab')).toStrictEqual(song)
    expect(text.endsWith('signature ml-dsa-65\n  key: publisher\n  value: AAAA\n')).toBe(true)
  })
})

describe('withHashes: the generator stamps the hashes, the reader checks them', () => {
  it.each(works)(
    '%s: a stamped work reads back to itself; a changed note breaks its hash',
    (_, work) => {
      const stamped = withHashes(work)
      const text = printWork(stamped)
      const r = parseWork(text)
      if (!r.ok) throw new Error(r.issues.map((i) => i.code).join(', '))
      expect(r.work).toStrictEqual(stamped)
      expect(stamped.end?.hash).toMatch(/^sha256-[0-9a-f]{64}$/)
      const broken = text.replace(/^\| (.*)$/m, (line) =>
        line.replace(/ \d{1,2}\.([1-6])(?=[ {)]|$)/, ' 9.$1'),
      )
      if (broken === text) return
      const b = parseWork(broken)
      expect(b.ok ? [] : b.issues.map((i) => i.code)).toContain('hash-mismatch')
    },
  )
})
