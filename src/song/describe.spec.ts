import { describe, expect, it } from 'vitest'

import { SONG_ISSUE_CODES } from './codes'
import { describeIssue, SONG_ISSUE_WORDS } from './describe'

describe('describeIssue', () => {
  it('has words for every code', () => {
    for (const code of SONG_ISSUE_CODES)
      expect(SONG_ISSUE_WORDS[code].text.length).toBeGreaterThan(0)
  })

  it('prints the place, the code, the words, sorted arguments and the hint', () => {
    expect(
      describeIssue({
        severity: 'error',
        code: 'bad-bar-length',
        line: 12,
        col: 5,
        length: 3,
        args: { expected: 3840, actual: 4320 },
      }),
    ).toBe(
      '12:5: error bad-bar-length: the voice does not fill the bar (actual=4320 expected=3840)',
    )
    expect(
      describeIssue({
        severity: 'warning',
        code: 'unknown-effect',
        line: 1,
        col: 2,
        length: 1,
        hint: 'h',
      }),
    ).toBe('1:2: warning unknown-effect: unknown effect (kept) — did you mean `h`?')
  })
})
