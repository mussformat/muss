import type { SongIssue, SongIssueArgs, SongIssueCode } from './codes'
import type { SourceSpan } from './source'
import { issueAt, spanOf } from './source'
import type { SectionOrigin, SongRef } from './types'
import { SECTION_ROLES, SONG_LIMITS } from './types'
import type { RefStyle } from './values'
import { NAME, parseDecimal, parseOrigin, parseSongRef, SLUG } from './values'

/**
 * Line-level pieces shared by the readers: key lines, section headers, the
 * form line. Each reports its issues and never throws.
 */

/** Section attributes that need a value. */
export const KNOWN_SECTION_ATTRS: ReadonlySet<string> = new Set([
  'role',
  'strum',
  'swing',
  'origin',
])
/** Bar attributes that are not allowed on a section line. */
export const BAR_ONLY: ReadonlySet<string> = new Set(['meter', 'tempo', 'ending'])

export const isBlank = (c: string | undefined): boolean => c === ' ' || c === '\t'

/** Index of the first non-blank character (or the length). */
export function indentOf(text: string): number {
  let i = 0
  while (isBlank(text[i])) i++
  return i
}

/** End of the text without trailing blanks. */
export function endOf(text: string): number {
  let e = text.length
  while (e > 0 && isBlank(text[e - 1])) e--
  return e
}

export interface KeyLine {
  readonly key: string
  readonly value: string
  readonly line: number
  readonly keySpan: SourceSpan
  readonly valueSpan: SourceSpan
  /** UTF-16 index of the value in the raw line. */
  readonly valueAt: number
  readonly raw: string
}

/** `key: value` (value up to the end of the line, trimmed; may be empty here). */
export function keyLine(raw: string, line: number): KeyLine | undefined {
  const m = /^([ \t]*)([a-z][a-z0-9-]*)[ \t]*:/.exec(raw)
  if (!m) return undefined
  const keyAt = m[1]!.length
  const key = m[2]!
  let valueAt = m[0].length
  while (isBlank(raw[valueAt])) valueAt++
  const end = Math.max(valueAt, endOf(raw))
  return {
    key,
    value: raw.slice(valueAt, end),
    line,
    keySpan: spanOf(line, raw, keyAt, keyAt + key.length),
    valueSpan: spanOf(line, raw, valueAt, end),
    valueAt,
    raw,
  }
}

export interface RawSection {
  readonly line: number
  readonly header: SourceSpan
  readonly id: string
  readonly name?: string
  readonly role?: string
  readonly ring?: true
  readonly strum?: string
  readonly swing?: number
  readonly origin?: SectionOrigin
  readonly extra: Readonly<Record<string, string>>
  readonly attrs: Readonly<Record<string, SourceSpan>>
  readonly bars: {
    readonly line: number
    readonly text: string
    /** `muss`: the lyric lines `"` under the bar. */
    readonly lyrics?: { readonly line: number; readonly text: string }[]
  }[]
}

export function optional<K extends string, V>(key: K, value: V | undefined): { [P in K]?: V } {
  return (value === undefined ? {} : { [key]: value }) as { [P in K]?: V }
}

export function inRange(v: number | undefined, min: number, max: number): number | undefined {
  return v !== undefined && v >= min && v <= max ? v : undefined
}

export function parseRefs(text: string, style: RefStyle = 'song'): readonly SongRef[] | undefined {
  const refs = text.split(/[ \t]+/).map((r) => parseSongRef(r, style))
  return refs.every((r) => r !== undefined) ? refs : undefined
}

/** `section ID ["Name"] {attr}` — attr is `key=value` or a bare flag. */
export function sectionHeader(
  raw: string,
  line: number,
  wordSpan: SourceSpan,
  from: number,
  end: number,
  issues: SongIssue[],
  refs: RefStyle = 'song',
): RawSection {
  const at = (code: SongIssueCode, s: number, e: number, args?: SongIssueArgs, hint?: string) =>
    issues.push(issueAt(code, spanOf(line, raw, s, e), args, hint))
  const bad = (s: number) => {
    at('bad-section-header', s, Math.max(s + 1, end), undefined, 'section verse "Verse"')
    return { line, header: wordSpan, id: '', extra: {}, attrs: {}, bars: [] }
  }
  let i = from
  const token = () => {
    const s = i
    while (i < end && !isBlank(raw[i])) i++
    return raw.slice(s, i)
  }
  const blanks = () => {
    while (isBlank(raw[i])) i++
  }
  const idAt = i
  const id = token()
  if (id === '') return bad(idAt)
  if (!SLUG.test(id)) at('bad-id', idAt, i)
  blanks()
  let name: string | undefined
  if (raw[i] === '"') {
    const open = i
    let text = ''
    i++
    for (;;) {
      const c = raw[i]
      if (c === undefined) return bad(open)
      if (c === '"') break
      if (c === '\\') {
        i++
        if (raw[i] === undefined) return bad(open)
      }
      text += raw[i]
      i++
    }
    i++
    if (i < end && !isBlank(raw[i])) return bad(i)
    if (text === '') at('empty-value', open, i, { key: 'name' })
    name = text
    blanks()
  }
  const attrs: Record<string, SourceSpan> = {}
  const extra: Record<string, string> = {}
  let role: string | undefined
  let ring = false
  let strum: string | undefined
  let swing: number | undefined
  let origin: SectionOrigin | undefined
  while (i < end) {
    const s = i
    const tok = token()
    blanks()
    const eq = tok.indexOf('=')
    const key = eq === -1 ? tok : tok.slice(0, eq)
    const value = eq === -1 ? undefined : tok.slice(eq + 1)
    const vs = s + eq + 1
    if (!NAME.test(key)) return bad(s)
    if (Object.hasOwn(attrs, key)) {
      at('duplicate-attribute', s, s + key.length, { key })
      continue
    }
    attrs[key] = spanOf(line, raw, s, s + tok.length)
    if (value === '' || (value === undefined && KNOWN_SECTION_ATTRS.has(key))) {
      at('empty-value', s, s + tok.length, { key })
      continue
    }
    if (BAR_ONLY.has(key)) {
      at('misplaced-attribute', s, s + key.length, { key })
      continue
    }
    switch (key) {
      case 'role':
        role = value!
        if (!SECTION_ROLES.includes(role)) at('unknown-role', vs, s + tok.length, { role })
        break
      case 'ring':
        if (value !== undefined) at('bad-section-header', s, s + tok.length, undefined, 'ring')
        ring = true
        break
      case 'strum':
        strum = value!
        break
      case 'swing':
        swing = parseDecimal(value!)
        if (swing === undefined || swing < 0.5 || swing > 0.75)
          at('bad-swing', vs, s + tok.length, undefined, '0.67')
        break
      case 'origin':
        origin = parseOrigin(value!, refs)
        if (!origin) at('bad-origin', vs, s + tok.length)
        break
      default:
        // An extension is kept silently.
        if (!key.startsWith('x-')) at('unknown-attribute', s, s + key.length, { key })
        extra[key] = value ?? ''
    }
  }
  return {
    line,
    header: wordSpan,
    id,
    ...(name === undefined ? {} : { name }),
    ...(role === undefined ? {} : { role }),
    ...(ring ? { ring: true as const } : {}),
    ...(strum === undefined ? {} : { strum }),
    ...(swing === undefined ? {} : { swing }),
    ...(origin === undefined ? {} : { origin }),
    extra,
    attrs,
    bars: [],
  }
}

/** `form a b c [# comment]` — one line. */
export function formIds(
  raw: string,
  line: number,
  from: number,
  end: number,
  wordSpan: SourceSpan,
  out: { id: string; span: SourceSpan }[],
  issues: SongIssue[],
): void {
  const re = /[^ \t]+/g
  re.lastIndex = from
  for (let m = re.exec(raw); m && m.index < end; m = re.exec(raw)) {
    if (m[0].startsWith('#')) break
    const span = spanOf(line, raw, m.index, m.index + m[0].length)
    if (!SLUG.test(m[0])) issues.push(issueAt('bad-id', span))
    out.push({ id: m[0], span })
  }
  if (out.length === 0) issues.push(issueAt('empty-form', wordSpan))
  else if (out.length > SONG_LIMITS.formEntries)
    issues.push(
      issueAt('form-too-long', wordSpan, { entries: out.length, limit: SONG_LIMITS.formEntries }),
    )
}

/**
 * The trailing comment of a line: from a `#` after a blank to the end, outside
 * quotes — `section a "Verse # 1" # comment`. `#` right after a character is text (`F#`, `origin=…#2`).
 */
export function trailingComment(
  raw: string,
  from: number,
  end: number,
  quotes = true,
): string | undefined {
  // A bar and the form line have no quoted text: their readers end at the first `#` after a blank.
  let quoted = false
  for (let k = from; k < end; k++) {
    const c = raw[k]
    if (quoted && c === '\\') k++
    else if (quotes && c === '"') quoted = !quoted
    else if (!quoted && c === '#' && k > from && isBlank(raw[k - 1])) return raw.slice(k, end)
  }
  return undefined
}

/** The end of a line's content before its trailing comment, blanks trimmed. */
export function cut(raw: string, end: number, comment: string | undefined): number {
  if (comment === undefined) return end
  let k = end - comment.length
  while (k > 0 && isBlank(raw[k - 1])) k--
  return k
}
