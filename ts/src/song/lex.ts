import type { SongPath } from './check'
import type { SongIssue } from './codes'
import type { SectionSource } from './read'
import type { SourceSpan } from './source'
import { issueAt, spanOf } from './source'
import { SONG_LIMITS, WORK_LIMITS } from './types'
import { codePoints } from './values'

/**
 * The lexis of a `muss` text and the way back from the model to it: line length and
 * control characters, the size in UTF-8 bytes, and the place in the text a model path came from.
 */

/** Where one song (an arrangement's projection) is written: what `locate` maps a path to. */
export interface SongSpans {
  readonly header: SourceSpan
  readonly meta: Readonly<Record<string, SourceSpan>>
  readonly track: Readonly<Record<string, SourceSpan>>
  readonly sections: readonly SectionSource[]
  readonly form: SourceSpan
  readonly formIds: readonly SourceSpan[]
}

/** Line length and control characters: the line is reported and neutralized, never dropped silently. */
export function lexLine(line: string, n: number, issues: SongIssue[]): string {
  const length = codePoints(line)
  if (length > SONG_LIMITS.lineLength) {
    issues.push(
      issueAt(
        'line-too-long',
        { line: n, col: 1, length: 1 },
        { length, limit: SONG_LIMITS.lineLength },
      ),
    )
    return ''
  }
  // C0 but the tab, DEL, C1 (U+0080–U+009F), and the bidi embeddings, overrides and isolates
  // (Trojan Source): a line reads in logical order, its direction is the renderer's business.
  const control = /[\u0000-\u0008\u000A-\u001F\u007F-\u009F\u202A-\u202E\u2066-\u2069]/g
  if (!control.test(line)) return line
  control.lastIndex = 0
  return line.replace(control, (c, at: number) => {
    const code = `U+${c.charCodeAt(0).toString(16).toUpperCase().padStart(4, '0')}`
    issues.push(issueAt('control-char', spanOf(n, line, at, at + 1), { code }))
    return ' '
  })
}

export function utf8Length(text: string, limit: number = WORK_LIMITS.bytes): number {
  if (text.length * 3 <= limit) return text.length
  let bytes = 0
  for (const ch of text) {
    const c = ch.codePointAt(0)!
    bytes += c < 0x80 ? 1 : c < 0x800 ? 2 : c < 0x10000 ? 3 : 4
  }
  return bytes
}

/** A model path → the place in the text it came from. */
export function locate(at: SongPath, src: SongSpans): SourceSpan {
  if (at.form !== undefined) return at.form === 'line' ? src.form : src.formIds[at.form]!
  if (at.track !== undefined) return src.track[at.track]!
  const section = src.sections[at.section!]!
  if (at.bar === undefined) return (at.attr && section.attrs[at.attr]) || section.header
  const bar = section.bars[at.bar]!
  if (at.beat !== undefined) return bar.beats[at.voice!]![at.beat]!
  return (at.attr && bar.attrs[at.attr]) || bar.start
}
