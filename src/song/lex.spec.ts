import fc from 'fast-check'
import { describe, expect, it } from 'vitest'

import { workArb } from './arbitraries.spec-helpers'
import { codesOf, issueLine, issuesOf, songText } from './fixtures.spec-helpers'
import { parseWork } from './parse-work'
import { printWork } from './print-work'
import { WORK_LIMITS } from './types'

describe('parseWork: the header line', () => {
  it('accepts blanks after the version, a BOM and CR LF', () => {
    const text = songText().replace('muss 1', '\ufeffmuss 1 \t').replaceAll('\n', '\r\n')
    expect(parseWork(text).ok).toBe(true)
  })
})

describe('parseWork: lexis and limits', () => {
  it('counts the size in UTF-8 bytes', () => {
    const filler = `# ${'é'.repeat(1900)}\n` // 3 802 bytes, 1 902 code points
    const lines = Math.ceil(WORK_LIMITS.bytes / 3802)
    const text = songText() + filler.repeat(lines)
    expect(text.length * 2).toBeLessThan(WORK_LIMITS.bytes + 3802 * 2)
    expect(codesOf(text)).toEqual(['too-large'])
    expect(parseWork(songText() + filler.repeat(lines - 2)).ok).toBe(true)
    const emoji = songText() + `# ${'😀'.repeat(1000)}\n`.repeat(140) // 4 bytes each
    expect(codesOf(emoji)).toEqual(['too-large'])
    const sharps = songText() + `# ${'♯'.repeat(1900)}\n`.repeat(100) // 3 bytes each
    expect(codesOf(sharps)).toEqual(['too-large'])
  })

  it('counts line length in code points', () => {
    expect(parseWork(songText({ after: `# ${'😀'.repeat(1998)}` })).ok).toBe(true)
    expect(issuesOf(songText({ after: `# ${'😀'.repeat(1999)}` })).map(issueLine)).toEqual([
      '24:1:1 error line-too-long length=2001 limit=2000',
    ])
  })

  it('reports every control character and reads on', () => {
    const text = songText({ meta: '  album: a\u0001b\u007fc' })
    expect(issuesOf(text).map(issueLine)).toEqual([
      '11:3:5 warning unknown-meta key=album',
      '11:11:1 error control-char code=U+0001',
      '11:13:1 error control-char code=U+007F',
    ])
    expect(codesOf(songText().replace('form a', 'form a\r#'))).toEqual(['control-char'])
  })

  it('sorts issues by line, column and code; columns count code points', () => {
    const text = songText({ track: '  tuning: E2 😀 H2 D3 G3 B3 E4' })
    expect(issuesOf(text).map(issueLine)).toEqual([
      '15:14:1 error bad-pitch',
      '15:16:2 error bad-pitch',
    ])
    const r = parseWork(songText({ meta: '  zeta: 1\n  alpha: 2' }))
    expect(r.ok && r.warnings.map((i) => i.args!.key)).toEqual(['zeta', 'alpha'])
  })
})

describe('parseWork never throws', () => {
  it('on garbage', () => {
    fc.assert(
      fc.property(fc.string({ maxLength: 300 }), (s) => {
        expect(() => parseWork(s)).not.toThrow()
        expect(() => parseWork(`muss 1\n${s}`)).not.toThrow()
      }),
      { numRuns: 300 },
    )
  })

  it('on mutations of a valid work (delete, insert, replace a character)', () => {
    const alphabet = fc.constantFrom(...'|:[]{}()&#-=.x r0123456789/\n\t"\\abAZ😀é'.split(''))
    fc.assert(
      fc.property(workArb, fc.nat(), fc.nat(3), alphabet, (work, at, op, ch) => {
        const text = printWork(work)
        const i = at % (text.length + 1)
        const mutated =
          op === 0
            ? text.slice(0, i) + text.slice(i + 1)
            : op === 1
              ? text.slice(0, i) + ch + text.slice(i)
              : text.slice(0, i) + ch + text.slice(i + 1)
        const r = parseWork(mutated)
        const issues = r.ok ? r.warnings : r.issues
        for (const issue of issues) {
          expect(issue.line).toBeGreaterThanOrEqual(1)
          expect(issue.col).toBeGreaterThanOrEqual(1)
          expect(issue.length).toBeGreaterThanOrEqual(1)
        }
      }),
      { numRuns: 500 },
    )
  })
})
