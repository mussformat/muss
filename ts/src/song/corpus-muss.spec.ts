import { describe, expect, it } from 'vitest'

import { slice } from './algebra'
import type { SongIssue } from './codes'
import { SONG_ISSUE_CODES, SONG_ISSUE_TABLE } from './codes'
import { SONG_ISSUE_WORDS } from './describe'
import { CORE_FAMILIES } from './families/core'
import { parseWork, workHashes } from './parse-work'
import { MUSS_INVALID_CASES } from './muss.spec-helpers'
import { printWork } from './print-work'
import { arrangement, embed, skeletonRev } from './project'
import type { Span } from './span'
import type { SongDoc, SongRef } from './types'

/**
 * The language-neutral contract of `muss` (`corpus/`): a valid file prints its `.expected.muss` with the warnings
 * of `.expected`, an invalid one gives the lines of its `.expected`, one defect per file in the
 * directory of its code; every code has a case.
 */

/** The corpus is the contract of the format: read with every family module of the core. */
const ALL = { families: CORE_FAMILIES }

const strip = (files: Record<string, string>, dir: string): Map<string, string> =>
  new Map(
    Object.entries(files).map(([path, text]) => [
      path.replace(new RegExp(`^.*/${dir}/`), ''),
      text,
    ]),
  )

const VALID = strip(
  import.meta.glob<string>('../../../corpus/valid/*', {
    eager: true,
    import: 'default',
    query: '?raw',
  }),
  'valid',
)
const INVALID = strip(
  import.meta.glob<string>('../../../corpus/invalid/*/*', {
    eager: true,
    import: 'default',
    query: '?raw',
  }),
  'invalid',
)

/** The corpus line: `LINE:COL:LEN severity code k=v …`, arguments sorted by key. */
function corpusLine(i: SongIssue): string {
  const args = Object.entries(i.args ?? {})
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([k, v]) => `${k}=${v}`)
  return [`${i.line}:${i.col}:${i.length}`, i.severity, i.code, ...args].join(' ')
}
const lines = (text: string) => text.split('\n').filter((l) => l !== '')
const issuesOf = (text: string) => {
  const r = parseWork(text, ALL)
  return r.ok ? r.warnings : r.issues
}

const validCases = [...VALID.keys()]
  .filter((k) => k.endsWith('.muss') && !k.endsWith('.expected.muss'))
  .map((k) => k.replace(/\.muss$/, ''))

/**
 * The facts of a valid work that every reader must agree on byte for byte: the
 * arrangements in file order with their skeleton `rev` and hash, and the file hash — what a reader
 * in another language checks besides the canonical print. Generated here and drift-checked:
 * `npx vitest -u --project mussformat`.
 */
function factsOf(text: string): string {
  const r = parseWork(text, ALL)
  if (!r.ok) throw new Error('not valid')
  const hashes = workHashes(r.work, CORE_FAMILIES)
  const arrangements = r.work.arrangements.map((a, i) => ({
    id: a.id,
    rev: skeletonRev(arrangement(r.work, a.id) as SongDoc<unknown>),
    hash: hashes.arrangements[i]!,
  }))
  return `${JSON.stringify({ arrangements, hash: hashes.file }, null, 2)}\n`
}
describe('muss corpus: valid', () => {
  it('has the cases', () => {
    expect(validCases.length).toBeGreaterThanOrEqual(9)
  })

  it.each(validCases)('%s', async (name) => {
    const r = parseWork(VALID.get(`${name}.muss`)!, ALL)
    if (!r.ok) throw new Error(r.issues.map(corpusLine).join('\n'))
    const expected = VALID.get(`${name}.expected.muss`)
    expect(expected, 'expected canonical print').toBeDefined()
    expect(printWork(r.work, ALL)).toBe(expected)
    expect(r.warnings.map(corpusLine)).toEqual(lines(VALID.get(`${name}.expected`) ?? ''))
    await expect(factsOf(VALID.get(`${name}.muss`)!)).toMatchFileSnapshot(
      `../../../corpus/valid/${name}.facts.json`,
    )
    // W6: the canonical text reads back to the same model and prints itself.
    const again = parseWork(expected!, ALL)
    expect(again.ok && again.work).toStrictEqual(r.work)
  })
})

describe('muss corpus: invalid (one defect per file)', () => {
  it.each(MUSS_INVALID_CASES)('%s', (name) => {
    const code = name.split('/')[0]!
    const got = issuesOf(INVALID.get(`${name}.muss`)!).map(corpusLine)
    expect(got).toEqual(lines(INVALID.get(`${name}.expected`) ?? '<missing .expected>'))
    expect(got.map((l) => l.split(' ')[2])).toContain(code)
  })

  it('every reported code is in the list, with its severity and only its declared arguments', () => {
    const texts = [...VALID.entries(), ...INVALID.entries()].filter(([k]) => k.endsWith('.muss'))
    for (const [, text] of texts)
      for (const issue of issuesOf(text)) {
        expect(SONG_ISSUE_TABLE[issue.code].severity).toBe(issue.severity)
        for (const key of Object.keys(issue.args ?? {}))
          expect(SONG_ISSUE_WORDS[issue.code].args).toContain(key)
      }
  })
})

const ALGEBRA = strip(
  import.meta.glob<string>('../../../corpus/algebra/*', {
    eager: true,
    import: 'default',
    query: '?raw',
  }),
  'algebra',
)
const algebraCases = [...ALGEBRA.keys()]
  .filter((k) => k.endsWith('.span.json'))
  .map((k) => k.replace(/\.span\.json$/, ''))

/**
 * The algebra corpus on `muss`: `NAME.muss` is the work, the
 * span (and the `ref` the fragment records) is cut from its first arrangement, `NAME.expected.muss`
 * is the fragment embedded back into a work and printed.
 */
describe('muss corpus: algebra', () => {
  it('has the cases, each complete', () => {
    expect(algebraCases.length).toBeGreaterThanOrEqual(7)
    expect(ALGEBRA.size).toBe(3 * algebraCases.length)
  })

  it.each(algebraCases)('%s', (name) => {
    const r = parseWork(ALGEBRA.get(`${name}.muss`)!, ALL)
    if (!r.ok) throw new Error(r.issues.map(corpusLine).join('\n'))
    const doc = arrangement(r.work, r.work.arrangements[0]!.id) as SongDoc
    const { ref, ...span } = JSON.parse(ALGEBRA.get(`${name}.span.json`)!) as Span & {
      ref?: SongRef
    }
    const expected = ALGEBRA.get(`${name}.expected.muss`)!
    expect(printWork(embed(slice(doc, span, ref)))).toBe(expected)
    const again = parseWork(expected, ALL)
    expect(again.ok && again.warnings).toEqual([])
  })
})

const CODES_JSON = Object.values(
  import.meta.glob<{ format: number; codes: unknown[] }>('../../../spec/codes.json', {
    eager: true,
    import: 'default',
  }),
)[0]!

describe('spec: the closed list of codes', () => {
  it('every code has a case, every case directory is a code', () => {
    const dirs = new Set(MUSS_INVALID_CASES.map((n) => n.split('/')[0]))
    expect([...dirs].sort()).toEqual([...SONG_ISSUE_CODES].sort())
  })

  it('codes.json is the table of the core, with the words and arguments of describeIssue', () => {
    expect(CODES_JSON).toEqual({
      format: 1,
      codes: SONG_ISSUE_CODES.map((code) => ({
        code,
        severity: SONG_ISSUE_TABLE[code].severity,
        phase: SONG_ISSUE_TABLE[code].phase,
        args: SONG_ISSUE_WORDS[code].args,
        description: SONG_ISSUE_WORDS[code].text,
        since: 1,
      })),
    })
  })
})
