import { describe, expect, it } from 'vitest'

import { arrangement, skeletonRev } from './project'
import { parseWork, workHashes } from './parse-work'
import { mussText } from './muss.spec-helpers'
import { printWork } from './print-work'
import { cut, trailingComment } from './read-lines'

const read = (text: string) => {
  const r = parseWork(text)
  if (!r.ok) throw new Error(r.issues.map((i) => i.code).join(' '))
  return r.work
}

describe('comments', () => {
  const plain = mussText()
  const commented = plain
    .replace('meta\n', '# about the work\nmeta\n')
    .replace('\n| :1 0.6', '\n# the first bar\n| :1 0.6 # open low E')
    .replace(/\n$/, '\n# the end\n')

  it('are kept by the address of their element and printed back in place', () => {
    const w = read(commented)
    expect(w.comments).toMatchObject({
      meta: { before: ['# about the work'] },
      eof: { before: ['# the end'] },
    })
    const printed = printWork(w)
    expect(printed).toContain('# the first bar\n| :1 0.6 # open low E')
    expect(read(printed)).toStrictEqual(w)
    expect(printWork(read(printed))).toBe(printed)
  })

  it('are not music: the hashes and the skeleton do not see them', () => {
    const a = read(plain)
    const b = read(commented)
    expect(workHashes(b)).toEqual(workHashes(a))
    const id = a.arrangements[0]!.id
    expect(skeletonRev(arrangement(b, id)!)).toBe(skeletonRev(arrangement(a, id)!))
  })

  it('a trailing comment follows a blank, outside quotes', () => {
    expect(trailingComment('| :1 0.6 # x', 0, 12)).toBe('# x')
    expect(trailingComment('[F#] :1 0.6', 0, 11)).toBeUndefined()
    expect(trailingComment('a "b # c" # d', 0, 13)).toBe('# d')
    expect(trailingComment('a "b \\" # c" # d', 0, 16)).toBe('# d')
    expect(trailingComment('# only', 0, 6)).toBeUndefined()
    expect(cut('a  # d', 6, '# d')).toBe(1)
    expect(cut('a', 1, undefined)).toBe(1)
  })

  it('review: comments before lyric lines gather, a skipped key keeps its comment, a bar ignores quotes', () => {
    const lyrics = mussText().replace(
      '\narrangement tab',
      '\nlyrics main\n  lang: en\n  license: CC0-1.0\n  source: own\n\narrangement tab',
    )
    const text = lyrics
      .replace('| :1 0.6', '| :2 0.6 0.5\n# first\n" la la\n# second\n"2 lo lo')
      .replace('  track: guitar\n', '  track: guitar\n  # plain tab\n  notation: notes\n')
    const r = parseWork(text)
    if (!r.ok) throw new Error(r.issues.map((i) => i.code).join(' '))
    const printed = printWork(r.work)
    expect(printed).toContain('# first\n# second\n" la la\n"2 lo lo')
    expect(printed).toContain('  track: guitar\n# plain tab\nsection')
    expect(printWork(read(printed))).toBe(printed)
    expect(trailingComment('| x-note="a # b" :1 0.6', 0, 24, false)).toBe('# b" :1 0.6')
  })
})
