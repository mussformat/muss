import { issueLine } from './fixtures.spec-helpers'
import { parseWork } from './parse-work'
import { arrangement } from './project'
import type { SongDoc } from './types'

/** The valid corpus as songs — the first arrangement of each work — by name (not a spec: no tests here). */

const TEXTS: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>('../../../corpus/valid/*.expected.muss', {
      eager: true,
      import: 'default',
      query: '?raw',
    }),
  ).map(([path, text]) => [path.replace(/^.*\/(.*)\.expected\.muss$/, '$1'), text]),
)

export function sample(name: string): SongDoc {
  return docOf(TEXTS[name]!)
}

export const SAMPLE_NAMES: readonly string[] = Object.keys(TEXTS).sort()

/** The first arrangement of a work, as a song. */
export function docOf(text: string): SongDoc {
  const r = parseWork(text)
  if (!r.ok) throw new Error(r.issues.map(issueLine).join('\n'))
  return arrangement(r.work, r.work.arrangements[0]!.id) as SongDoc
}
