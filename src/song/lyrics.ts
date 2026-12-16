import type { SongIssue } from './codes'
import { endOf, indentOf, isBlank } from './read-lines'
import { issueAt, spanOf } from './source'
import type { LyricLine } from './types'

/**
 * The words of a bar: lines `"` under a bar line, each one a layer
 * (`lyrics` block of the head) and a sounding of the bar (`"2` — the second time it sounds). The
 * lexis is strict now, before the format is published; what the words mean for the notes
 * (syllables on the onsets of the first voice, melismas, stanzas) is checked later — by warnings
 * only, so no file written today breaks.
 *
 * Tokens are kept as written: a syllable (`Qui-`, `some=`, `a~b`, `\_`), `_` (melisma), `*` (a note
 * without a syllable), `/` and `//` (end of a verse line, of a stanza). `:N` at the start of a token
 * is reserved for a line with its own rhythm.
 */

/** `"`, `"2`, `"ru-latn`, `"ru-latn.1`: a layer id starts with a letter; a stanza is 1…99. */
const TAG = /^(?:([a-z][a-z0-9]*(?:-[a-z0-9]+)*)(?:\.([1-9]\d?))?|([1-9]\d?))?$/

/** Reads a lyric line; `undefined` (and an issue) when it is broken. `layers`: the ids, in order. */
export function readLyricLine(
  raw: string,
  line: number,
  layers: readonly string[],
  issues: SongIssue[],
): LyricLine | undefined {
  const start = indentOf(raw)
  const end = endOf(raw)
  let i = start + 1
  while (i < end && !isBlank(raw[i])) i++
  const tag = TAG.exec(raw.slice(start + 1, i))
  if (!tag) {
    issues.push(issueAt('bad-lyric-tag', spanOf(line, raw, start, i), undefined, '"2'))
    return undefined
  }
  const layer = tag[1] ?? layers[0]
  if (layer === undefined || !layers.includes(layer)) {
    issues.push(
      issueAt('unknown-lyrics', spanOf(line, raw, start, i), { layer: tag[1] ?? '"' }, 'lyrics'),
    )
    return undefined
  }
  const stanza = tag[2] ?? tag[3]
  const tokens: string[] = []
  while (i < end) {
    while (isBlank(raw[i])) i++
    const at = i
    while (i < end && !isBlank(raw[i])) i++
    const token = raw.slice(at, i)
    if (!goodToken(token)) {
      issues.push(issueAt('bad-lyric-token', spanOf(line, raw, at, i), { token }))
      return undefined
    }
    tokens.push(token)
  }
  return { layer, ...(stanza === undefined ? {} : { stanza: Number(stanza) }), tokens }
}

/** A syllable, or one of `_ * / //`; `:N` is reserved, a lone `-`/`=` is no syllable. */
function goodToken(token: string): boolean {
  if (['_', '*', '/', '//'].includes(token)) return true
  if (/^:\d/.test(token) || token === '-' || token === '=') return false
  for (let i = 0; i < token.length; i++) if (token[i] === '\\' && ++i === token.length) return false
  return true
}

/** `"` + tag + tokens; the default layer (the first one) is written without its id. */
export function printLyricLine(l: LyricLine, defaultLayer: string | undefined): string {
  const layer = l.layer === defaultLayer ? '' : l.layer
  const tag = l.stanza === undefined ? layer : layer === '' ? `${l.stanza}` : `${layer}.${l.stanza}`
  return [`"${tag}`, ...l.tokens].join(' ')
}

/** The canonical order: layers as declared, a line without a stanza first, then by stanza. */
export function compareLyricLines(layers: readonly string[]) {
  return (a: LyricLine, b: LyricLine): number =>
    layers.indexOf(a.layer) - layers.indexOf(b.layer) || (a.stanza ?? 0) - (b.stanza ?? 0)
}
