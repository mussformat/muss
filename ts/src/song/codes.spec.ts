import { describe, expect, it } from 'vitest'

import { byCodePoint, compareIssues } from './codes'

describe('the order of strings and issues', () => {
  it('compares by code point, not by UTF-16 unit', () => {
    // U+FFFD sorts before U+1F3B8 by code point; by UTF-16 units the surrogate D83C would win.
    expect(['\u{1F3B8}', '�'].sort(byCodePoint)).toEqual(['�', '\u{1F3B8}'])
    expect(byCodePoint('ab', 'ab')).toBe(0)
    expect(byCodePoint('a', 'ab')).toBe(-1)
    expect(byCodePoint('b', 'ab')).toBe(1)
    expect(byCodePoint('abc', 'ab')).toBe(1)
  })

  it('issues on one place order by their arguments in code points', () => {
    const at = { severity: 'error', line: 1, col: 1, length: 1, code: 'bad-lyric-token' } as const
    const a = { ...at, args: { token: '�' } }
    const b = { ...at, args: { token: '\u{1F3B8}' } }
    expect([b, a].sort(compareIssues)).toEqual([a, b])
  })
})
