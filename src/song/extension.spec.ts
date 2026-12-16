import { describe, expect, it } from 'vitest'

import { decodeBase64, extensionData, extensionFault } from './extension'
import { parseWork } from './parse-work'
import { mussText } from './muss.spec-helpers'
import { sha256 } from './sha256'

const block = (lines: string[]) => ({ word: 'x-acme-data', head: '', lines })

describe('extension blocks', () => {
  it('keys, then data lines marked `>`: verbatim, one blank after the mark dropped', () => {
    const d = extensionData(
      block(['media-type: text/plain', 'media-type: again', '> a', '>  b ', '>', 'free']),
    )
    expect([...d.keys]).toEqual([['media-type', 'text/plain']])
    expect(d.lines).toEqual(['a', ' b ', ''])
  })

  it('strict base64: padding, alphabet, length', () => {
    expect([...decodeBase64('TWFu')!]).toEqual([77, 97, 110])
    expect([...decodeBase64('TWE=')!]).toEqual([77, 97])
    expect([...decodeBase64('TQ==')!]).toEqual([77])
    expect(decodeBase64('')!.length).toBe(0)
    expect(decodeBase64('TWF')).toBeUndefined()
    expect(decodeBase64('TW!u')).toBeUndefined()
    expect(decodeBase64('T===')).toBeUndefined()
    // Canonical padding (review): the unused bits are zero, as strict decoders demand.
    expect(decodeBase64('TR==')).toBeUndefined()
    expect(decodeBase64('TWF=')).toBeUndefined()
  })

  it('faults: an unknown encoding, bad data, a wrong hash; none without a hash', () => {
    expect(extensionFault(extensionData(block(['encoding: hex'])))).toEqual({
      kind: 'encoding',
      value: 'hex',
    })
    expect(extensionFault(extensionData(block(['encoding: base64', '> **'])))).toEqual({
      kind: 'data',
    })
    expect(extensionFault(extensionData(block(['> text'])))).toBeUndefined()
    const good = `sha256-${sha256('text')}`
    expect(extensionFault(extensionData(block([`hash: ${good}`, '> text'])))).toBeUndefined()
    expect(extensionFault(extensionData(block([`hash: ${good}`, '> other'])))).toMatchObject({
      kind: 'hash',
      expected: good,
    })
  })

  it('the reader reports them at the block word; a block of a newer revision is not checked', () => {
    const codes = (ext: string) => {
      const text = mussText().replace('\narrangement ', `\n${ext}\n\narrangement `)
      const r = parseWork(text)
      return (r.ok ? r.warnings : r.issues).map((i) => [i.code, i.args])
    }
    expect(codes('x-acme-data\n  encoding: hex')).toEqual([
      ['bad-list-value', { key: 'encoding', value: 'hex' }],
    ])
    expect(codes('x-acme-data\n  hash: md5-00')).toEqual([['bad-hash', undefined]])
    expect(codes('later\n  encoding: hex').map(([c]) => c)).toEqual(['unknown-block'])
  })
})
