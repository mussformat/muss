import { describe, expect, it } from 'vitest'

import { CORE_FAMILIES } from './families/core'
import { parseWork, withHashes } from './parse-work'
import { printWork } from './print-work'

/**
 * The sample works (`samples/`): every one reads without errors, and the file is its canonical print
 * with its hashes — stamped here, never by hand (`npx vitest -u --project mussformat`).
 */
const SAMPLES = import.meta.glob<string>('../../../samples/*.muss', {
  eager: true,
  query: '?raw',
  import: 'default',
})
const names = Object.keys(SAMPLES).map((path) => path.replace(/^.*\/(.*)\.muss$/, '$1'))

describe('sample works', () => {
  it('has the samples', () => {
    expect(names.length).toBeGreaterThanOrEqual(7)
  })

  it.each(names)('%s reads and is its canonical print with hashes', async (name) => {
    const r = parseWork(SAMPLES[`../../../samples/${name}.muss`]!, { families: CORE_FAMILIES })
    if (!r.ok) throw new Error(r.issues.map((i) => `${i.line}:${i.col} ${i.code}`).join('\n'))
    expect(r.warnings.filter((w) => w.code !== 'opaque-family')).toEqual([])
    const printed = printWork(withHashes(r.work, CORE_FAMILIES), { families: CORE_FAMILIES })
    await expect(printed).toMatchFileSnapshot(`../../../samples/${name}.muss`)
  })
})
