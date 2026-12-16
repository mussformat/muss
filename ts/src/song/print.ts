import type { SongSection } from './types'
import { printOrigin } from './values'

/** Pieces of the canonical print shared by the work printer (`print-work.ts`). */

export const quote = (s: string): string => `"${s.replace(/[\\"]/g, (c) => `\\${c}`)}"`

export function sectionHeader(s: SongSection<unknown>): string {
  const parts = ['section', s.id]
  if (s.name !== undefined) parts.push(quote(s.name))
  if (s.role !== undefined) parts.push(`role=${s.role}`)
  if (s.ring) parts.push('ring')
  if (s.strum !== undefined) parts.push(`strum=${s.strum}`)
  if (s.swing !== undefined) parts.push(`swing=${s.swing}`)
  if (s.origin !== undefined) parts.push(`origin=${printOrigin(s.origin)}`)
  for (const k of Object.keys(s.extra ?? {}).sort()) {
    const v = s.extra![k]!
    parts.push(v === '' ? k : `${k}=${v}`)
  }
  return parts.join(' ')
}
