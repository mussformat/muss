import type { Key } from '../theory/key'
import type { Pitch } from '../theory/pitch'
import type { Meter } from '../time/meter'
import { COMMON_TIME } from '../time/meter'
import type { BarSource } from './bar'
import { parseBar } from './bar'
import type { SongIssue, SongIssueArgs, SongIssueCode } from './codes'
import type { SongFamily } from './family'
import { opaqueFamily } from './family'
import { extensionData, extensionFault } from './extension'
import { FRETTED } from './families/fretted'
import { compareLyricLines, readLyricLine } from './lyrics'
import type { KeyLine, RawSection } from './read-lines'
import {
  endOf,
  formIds,
  indentOf,
  inRange,
  isBlank,
  keyLine,
  optional,
  parseRefs,
  sectionHeader,
  trailingComment,
  cut,
} from './read-lines'
import type { SourceSpan } from './source'
import { issueAt, spanOf } from './source'
import type {
  Arrangement,
  SongComments,
  LyricLine,
  LyricsLayer,
  SongBar,
  SongNotation,
  SongReview,
  SongSection,
  SongStatus,
  SongTrack,
  WorkDoc,
  WorkMeta,
  WorkNote,
  WorkSignature,
} from './types'
import { WORK_LIMITS } from './types'
import { editDistance, parseKey, parseMeter, parsePitch, parseWhole, SLUG } from './values'

/**
 * Reader of `muss 1`: `meta`, one or more `track`, one
 * or more `arrangement` with their sections and form, an optional `signature`, unknown blocks
 * (kept). Line-oriented with recovery: a bad line is reported and reading
 * goes on. The lexis (size, line length, control characters, the header) is checked before, by
 * `parseWork`. What spans several arrangements (the skeleton of followers) and the music of each
 * arrangement are checked after, on the model (`checkWork` in `parse-work.ts`, `checkSong`).
 */

/** Families with a module; any other legal family is opaque. */
export type FamilyRegistry = Readonly<Record<string, SongFamily<WorkNote, unknown>>>

/** The module of a family, if registered — an own entry only: `constructor` is a family name, not a module. */
export function familyIn(
  families: FamilyRegistry,
  name: string,
): SongFamily<WorkNote, unknown> | undefined {
  return Object.hasOwn(families, name) ? families[name] : undefined
}

export const DEFAULT_FAMILIES: FamilyRegistry = {
  fretted: FRETTED,
}

export const MUSS_KEYWORDS: readonly string[] = [
  'meta',
  'track',
  'arrangement',
  'section',
  'form',
  'signature',
  'end',
  'lyrics',
]
const ORDER: Readonly<Record<string, number>> = {
  meta: 0,
  track: 1,
  lyrics: 2,
  arrangement: 3,
  signature: 4,
  end: 5,
}

export const WORK_META_KEYS: readonly string[] = [
  'id',
  'title',
  'composer',
  'artist',
  'license',
  'source',
  'tempo',
  'meter',
  'key',
  'origin',
  'level-scale',
  'requires',
  'source-kind',
  'source-license',
  'source-hash',
  'tool',
]
const MANDATORY_META = ['id', 'title', 'license', 'source', 'tempo', 'meter'] as const
export const ARRANGEMENT_KEYS: readonly string[] = [
  'track',
  'notation',
  'level',
  'follows',
  'key',
  'tempo',
  'meter',
  'arranger',
  'status',
  'review',
  'from',
  'ops',
  'computed',
  'absent',
  'hash',
]
/** Families defined by the format (`keyboard` reads as opaque until its module is registered). */
export const KNOWN_FAMILIES: readonly string[] = [
  'fretted',
  'keyboard',
  'wind',
  'percussion',
  'bowed',
  'voice',
  // Reserved: a show is arrangements with one `rev`.
  'light',
  'dance',
]
/**
 * Instrument words written where a family belongs: the error
 * names the family. Any other well-formed name is a family this reader does not know — opaque, so a new
 * standard family never breaks an older reader.
 */
const INSTRUMENT_WORDS: Readonly<Record<string, string>> = {
  guitar: 'fretted',
  bass: 'fretted',
  ukulele: 'fretted',
  banjo: 'fretted',
  mandolin: 'fretted',
  piano: 'keyboard',
  keys: 'keyboard',
  organ: 'keyboard',
  synth: 'keyboard',
  drums: 'percussion',
  flute: 'wind',
  violin: 'bowed',
  cello: 'bowed',
  vocals: 'voice',
}

/** The family a misspelled or mistaken name meant: two edits from a known one (one for short names). */
function meantFamily(name: string): string | undefined {
  return (
    KNOWN_FAMILIES.find((k) => k !== name && editDistance(name, k) <= (k.length > 5 ? 2 : 1)) ??
    (Object.hasOwn(INSTRUMENT_WORDS, name) ? INSTRUMENT_WORDS[name] : undefined)
  )
}

/** Families with no chord chart: a chart of a drum kit, a voice or a light is noise. */
const NO_CHART: ReadonlySet<string> = new Set(['percussion', 'voice', 'light', 'dance'])
export const CLOSED_LISTS: Readonly<Record<string, readonly string[]>> = {
  'source-kind': [
    'midi',
    'midi-performance',
    'guitar-pro',
    'musicxml',
    'mei',
    'abc',
    'ascii-tab',
    'manual',
    'audio',
    'chordpro',
    'ultrastar',
    // The other tab formats a converter reads.
    'alphatex',
    'powertab',
    'tuxguitar',
    'tabledit',
  ],
  ops: ['import', 'quantize', 'position', 'hands', 'reduce', 'simplify', 'transpose'],
  computed: [
    'pitch',
    'rhythm',
    'position',
    'fingering',
    'hands',
    'chords',
    'techniques',
    'dynamics',
    'lyrics',
    // A tuning assumed (MIDI has none), a form folded from unrolled bars, a
    // tempo map made coarse.
    'tuning',
    'form',
    'tempo',
  ],
}
const ASPECTS = CLOSED_LISTS.computed!
const EXT = /^x-[a-z0-9]+(?:-[a-z0-9]+)*$/
const HASH = /^([a-z0-9]+)-([0-9a-f]+)$/
const HASH_ALGS: ReadonlyMap<string, number> = new Map([['sha256', 64]])

/** Where things are, for the semantic diagnostics and for writing `hash:` lines in place. */
export interface WorkSource {
  readonly header: SourceSpan
  readonly meta: Readonly<Record<string, SourceSpan>>
  readonly tracks: readonly TrackSource[]
  readonly arrangements: readonly ArrangementSource[]
  /** The block `end` and its keys (the file hash). */
  readonly end?: {
    readonly header: SourceSpan
    readonly keys: Readonly<Record<string, SourceSpan>>
  }
}
export interface TrackSource {
  readonly header: SourceSpan
  readonly keys: Readonly<Record<string, SourceSpan>>
}
export interface ArrangementSource {
  readonly header: SourceSpan
  readonly keys: Readonly<Record<string, SourceSpan>>
  readonly sections: readonly SectionSource[]
  readonly form: SourceSpan
  readonly formIds: readonly SourceSpan[]
}
export interface SectionSource {
  readonly header: SourceSpan
  readonly attrs: Readonly<Record<string, SourceSpan>>
  readonly bars: readonly BarSource[]
}

export interface WorkReadResult {
  /** Present when no error was found. */
  readonly work?: WorkDoc
  readonly source: WorkSource
}

interface RawTrack {
  readonly id: string
  readonly header: SourceSpan
  readonly keys: Map<string, KeyLine>
}
interface RawArrangement {
  readonly id: string
  readonly name?: string
  readonly header: SourceSpan
  readonly keys: Map<string, KeyLine>
  readonly sections: RawSection[]
  form?: { id: string; span: SourceSpan }[]
  formSpan?: SourceSpan
  /** A misspelled `section` (reported) stands in it: its form is read on, no cascade. */
  lostSection?: true
}

/** Reads lines 2… of a `muss 1` text (`lines[0]` is the header, already checked). */
export function readMuss(
  lines: readonly string[],
  issues: SongIssue[],
  families: FamilyRegistry = DEFAULT_FAMILIES,
): WorkReadResult {
  const at = (code: SongIssueCode, span: SourceSpan, args?: SongIssueArgs, hint?: string) =>
    issues.push(issueAt(code, span, args, hint))
  const header = spanOf(1, lines[0]!, 0, lines[0]!.length)

  let block:
    | 'meta'
    | 'track'
    | 'lyrics'
    | 'arrangement'
    | 'section'
    | 'form'
    | 'signature'
    | 'end'
    | 'extra'
    | undefined
  let lastOrder = -1
  let metaSpan: SourceSpan | undefined
  const meta = new Map<string, KeyLine>()
  const tracks: RawTrack[] = []
  const arrangements: RawArrangement[] = []
  let signature: { alg: string; span: SourceSpan; keys: Map<string, KeyLine> } | undefined
  const rawLyrics: { id: string; name?: string; header: SourceSpan; keys: Map<string, KeyLine> }[] =
    []
  // What the last significant line was: a lyric line `"` stands under a bar or another lyric line.
  let last: 'bar' | 'lyric' | 'other' = 'other'
  let endSpan: SourceSpan | undefined
  const endKeys = new Map<string, KeyLine>()
  const extraBlocks: { word: string; head: string; lines: string[] }[] = []
  let extraLines: string[] = []
  const extraSpans: SourceSpan[] = []
  // Comments: a comment line belongs to the next element, a trailing one to
  // its own line; both by the element's address (`SongComments`), so the printer puts them back.
  const comments: Record<string, SongComments> = {}
  let pending: string[] = []
  let blockAt = ''
  const place = (anchor: string, trailing?: string) => {
    if (pending.length === 0 && trailing === undefined) return
    // The lyric lines of a bar share one address: their comments gather before the first one.
    const before = [...(comments[anchor]?.before ?? []), ...pending]
    comments[anchor] = {
      ...(before.length > 0 ? { before } : {}),
      ...(trailing === undefined ? {} : { trailing }),
    }
    pending = []
  }
  const reported = new Set<string>()
  /** The keyword the current `extra` block misspells (reported), if it does. */
  let misspelled: string | undefined
  /** The keys of a block; of a track — of its own family, once `family:` is read. */
  const keysOf = (b: string): readonly string[] =>
    b === 'track'
      ? [
          'family',
          'instrument',
          'voices',
          ...(familyIn(families, tracks.at(-1)?.keys.get('family')?.value ?? '')?.trackKeys ?? []),
        ]
      : b === 'meta'
        ? WORK_META_KEYS
        : b === 'arrangement'
          ? ARRANGEMENT_KEYS
          : b === 'lyrics'
            ? LYRICS_KEYS
            : b === 'end'
              ? ['hash']
              : []
  /** Keys written without their colon, by block: not reported missing too. */
  const badKeys = new Map<ReadonlyMap<string, KeyLine>, string[]>()
  const has = (keys: ReadonlyMap<string, KeyLine>, k: string) =>
    keys.has(k) || (badKeys.get(keys)?.includes(k) ?? false)

  for (let n = 1; n < lines.length; n++) {
    const raw = lines[n]!
    const line = n + 1
    const indent = indentOf(raw)
    const end = endOf(raw)
    if (indent >= end) continue
    if (raw[indent] === '#') {
      pending.push(raw.slice(indent, end))
      continue
    }
    // A word is followed by a blank or the end of the line; `track:` is a key, not a block.
    const wordMatch = /^[a-z][a-z0-9-]*/.exec(raw.slice(indent))
    const word =
      wordMatch &&
      (indent + wordMatch[0].length === end || isBlank(raw[indent + wordMatch[0].length]))
        ? wordMatch[0]
        : undefined
    const keyword = word !== undefined && MUSS_KEYWORDS.includes(word) ? word : undefined
    const arrangement = arrangements.at(-1)

    // The header stands on line 1 only: another one is the next work of a bundle.
    if (indent === 0 && word === 'muss' && !keyLine(raw, line)) {
      at('misplaced-header', spanOf(line, raw, 0, end))
      break
    }
    // After `end`: its keys, then blank lines and comments only.
    if (block === 'end' && (indent === 0 || !keyLine(raw, line))) {
      at('content-after-end', spanOf(line, raw, indent, end))
      break
    }

    if (block === 'extra' && keyword === undefined && (indent > 0 || word === undefined)) {
      // A data line `>` is verbatim, trailing blanks too.
      place(`${blockAt}/${extraLines.length}`)
      extraLines.push(raw[indent] === '>' ? raw.slice(indent) : raw.slice(indent, end))
      continue
    }
    const kind = last
    last = 'other'
    if (raw[indent] === '|') {
      const section = arrangement?.sections.at(-1)
      if (block === 'section' && section) {
        section.bars.push({ line, text: raw, lyrics: [] })
        place(
          `${blockAt}/s${arrangement!.sections.length - 1}/b${section.bars.length - 1}`,
          trailingComment(raw, indent, end, false),
        )
        last = 'bar'
      } else at('bar-outside-section', spanOf(line, raw, indent, indent + 1))
      continue
    }
    if (raw[indent] === '"') {
      const bar = arrangement?.sections.at(-1)?.bars.at(-1)
      if (block === 'section' && bar && kind !== 'other') {
        bar.lyrics!.push({ line, text: raw })
        place(
          `${blockAt}/s${arrangement!.sections.length - 1}/b${arrangement!.sections.at(-1)!.bars.length - 1}/"`,
        )
        last = 'lyric'
      } else at('lyric-outside-bar', spanOf(line, raw, indent, indent + 1))
      continue
    }
    const target =
      block === 'meta'
        ? meta
        : block === 'track'
          ? tracks.at(-1)?.keys
          : block === 'lyrics'
            ? rawLyrics.at(-1)?.keys
            : block === 'arrangement'
              ? arrangement?.keys
              : block === 'signature'
                ? signature?.keys
                : block === 'end'
                  ? endKeys
                  : undefined
    // `tempo 100`, `  track guitar`: a key of the block without its colon (`track` is a keyword
    // too) — named, and not reported missing as well.
    if (target && indent > 0 && word !== undefined && keysOf(block!).includes(word)) {
      at('bad-key-line', spanOf(line, raw, indent, end), { key: word }, `${word}: …`)
      badKeys.set(target, [...(badKeys.get(target) ?? []), word])
      continue
    }
    if (keyword === undefined) {
      // Column 1 is the structure's: there a word and a blank head a block
      // (`words :a`), a key is `key:` — the colon right after it.
      const kv = indent === 0 && word !== undefined ? undefined : keyLine(raw, line)
      if (kv) {
        if (block === 'section' || block === 'form') {
          at('misplaced-key', kv.keySpan, { key: kv.key })
          continue
        }
        if (target) {
          if (target.has(kv.key)) at('duplicate-key', kv.keySpan, { key: kv.key })
          else target.set(kv.key, kv)
          place(`${blockAt}.${kv.key}`)
          if (kv.value === '') at('empty-value', kv.keySpan, { key: kv.key })
          continue
        }
      }
    }
    if (keyword !== undefined) {
      const wordSpan = spanOf(line, raw, indent, indent + keyword.length)
      let restAt = indent + keyword.length
      while (isBlank(raw[restAt])) restAt++
      const rest = raw.slice(restAt, Math.max(restAt, end))
      const restSpan = rest === '' ? wordSpan : spanOf(line, raw, restAt, end)
      if (keyword === 'section' || keyword === 'form') {
        if (
          !arrangement ||
          block === undefined || // after a section refused here: its form is refused too
          block === 'signature' ||
          // After a misspelled `section`/`form` the arrangement reads on; after any other block —
          // `arangement` too — a section is out of place, not a part of the previous arrangement.
          (block === 'extra' && misspelled !== 'section' && misspelled !== 'form') ||
          block === 'track' ||
          block === 'lyrics'
        ) {
          at('block-order', wordSpan, { block: keyword })
          block = undefined
          continue
        }
        if (keyword === 'section') {
          if (block === 'form') at('block-order', wordSpan, { block: keyword })
          const trailing = trailingComment(raw, restAt, end)
          arrangement.sections.push(
            sectionHeader(
              raw,
              line,
              wordSpan,
              restAt,
              cut(raw, end, trailing),
              issues,
              'arrangement',
            ),
          )
          place(`${blockAt}/s${arrangement.sections.length - 1}`, trailing)
          block = 'section'
        } else {
          if (arrangement.formSpan) at('duplicate-block', wordSpan, { block: 'form' })
          // After a misspelled `section` (reported), the form is read on: no cascade.
          else if (arrangement.sections.length === 0 && !arrangement.lostSection)
            at('block-order', wordSpan, { block: 'form' })
          else {
            arrangement.formSpan = wordSpan
            arrangement.form = []
            formIds(raw, line, restAt, end, wordSpan, arrangement.form, issues)
            place(`${blockAt}/form`, trailingComment(raw, restAt, end, false))
          }
          block = 'form'
        }
        continue
      }
      const order = ORDER[keyword]!
      const once =
        keyword === 'meta' ? metaSpan : keyword === 'signature' ? signature?.span : undefined
      if (once) at('duplicate-block', wordSpan, { block: keyword })
      else if (order < lastOrder) at('block-order', wordSpan, { block: keyword })
      lastOrder = Math.max(lastOrder, order)
      if (keyword === 'meta') {
        block = 'meta'
        blockAt = 'meta'
        place(blockAt)
        metaSpan ??= wordSpan
        if (rest !== '') at('unexpected-text', restSpan)
      } else if (keyword === 'track') {
        block = 'track'
        if (!SLUG.test(rest)) at('bad-id', restSpan)
        else if (tracks.some((t) => t.id === rest)) at('duplicate-track', restSpan, { track: rest })
        else if (tracks.length === WORK_LIMITS.tracks)
          at('too-many-tracks', wordSpan, { limit: WORK_LIMITS.tracks })
        tracks.push({ id: rest, header: wordSpan, keys: new Map() })
        blockAt = `t${tracks.length - 1}`
        place(blockAt)
      } else if (keyword === 'arrangement') {
        block = 'arrangement'
        const head = /^([^ \t"]+)(?:[ \t]+"((?:[^"\\]|\\.)*)")?$/.exec(rest)
        const id = head?.[1] ?? ''
        if (!head || !SLUG.test(id)) at('bad-id', restSpan)
        else if (arrangements.some((a) => a.id === id))
          at('duplicate-arrangement', restSpan, { arrangement: id })
        else if (arrangements.length === WORK_LIMITS.arrangements)
          at('too-many-arrangements', wordSpan, { limit: WORK_LIMITS.arrangements })
        const name = head?.[2]?.replace(/\\(.)/g, '$1')
        if (name === '') at('empty-value', restSpan, { key: 'name' })
        arrangements.push({
          id,
          ...(name ? { name } : {}),
          header: wordSpan,
          keys: new Map(),
          sections: [],
        })
        blockAt = `a${arrangements.length - 1}`
        place(blockAt)
      } else if (keyword === 'lyrics') {
        block = 'lyrics'
        const head = /^([^ \t"]+)(?:[ \t]+"((?:[^"\\]|\\.)*)")?$/.exec(rest)
        const id = head?.[1] ?? ''
        // A layer id starts with a letter: `"2` is a stanza, `"ru.2` a layer and a stanza.
        if (!head || !SLUG.test(id) || !/^[a-z]/.test(id)) at('bad-id', restSpan)
        else if (rawLyrics.some((l) => l.id === id))
          at('duplicate-lyrics', restSpan, { lyrics: id })
        else if (rawLyrics.length === WORK_LIMITS.lyrics)
          at('too-many-lyrics', wordSpan, { limit: WORK_LIMITS.lyrics })
        const name = head?.[2]?.replace(/\\(.)/g, '$1')
        if (name === '') at('empty-value', restSpan, { key: 'name' })
        rawLyrics.push({ id, ...(name ? { name } : {}), header: wordSpan, keys: new Map() })
        blockAt = `l${rawLyrics.length - 1}`
        place(blockAt)
      } else if (keyword === 'end') {
        block = 'end'
        blockAt = 'end'
        place(blockAt)
        endSpan = wordSpan
        if (rest !== '') at('unexpected-text', restSpan)
      } else {
        block = 'signature'
        blockAt = 'sig'
        place(blockAt)
        signature = { alg: rest, span: wordSpan, keys: new Map() }
        if (rest === '') at('empty-value', wordSpan, { key: 'signature' })
        else at('unsupported-signature', restSpan, { alg: rest })
      }
      continue
    }
    if (word !== undefined && indent === 0) {
      const near = MUSS_KEYWORDS.find((k) => editDistance(word, k) <= (k.length > 5 ? 2 : 1))
      const wordSpan = spanOf(line, raw, indent, indent + word.length)
      extraLines = []
      block = 'extra'
      misspelled = near
      if (near !== undefined) {
        at('misspelled-block', wordSpan, undefined, near)
        reported.add(near)
        if (near === 'section' && arrangement) arrangement.lostSection = true
        continue
      }
      // The tail is closed: `[signature] [end]`.
      if (lastOrder >= ORDER.signature!) at('block-order', wordSpan, { block: word })
      // An `x-…` block is an extension: kept silently.
      else if (!word.startsWith('x-')) at('unknown-block', wordSpan, { block: word })
      let headAt = indent + word.length
      while (isBlank(raw[headAt])) headAt++
      extraBlocks.push({ word, head: raw.slice(headAt, Math.max(headAt, end)), lines: extraLines })
      extraSpans.push(wordSpan)
      blockAt = `x${extraBlocks.length - 1}`
      place(blockAt)
      continue
    }
    at(
      'unexpected-line',
      spanOf(line, raw, indent, end),
      undefined,
      block === 'meta' || block === 'track' || block === 'arrangement' ? 'key: value' : undefined,
    )
  }

  for (const [b, span] of [
    ['meta', metaSpan],
    ['track', tracks[0]?.header],
    ['arrangement', arrangements[0]?.header],
  ] as const)
    if (!span && !reported.has(b)) at('missing-block', header, { block: b })

  // ----- meta -----
  // Read only when there is no error: an empty value is an error (`empty-value`).
  const metaValue = (k: string) => meta.get(k)?.value
  const metaSource: Record<string, SourceSpan> = {}
  for (const [k, kv] of meta) metaSource[k] = kv.keySpan
  if (metaSpan) {
    for (const k of MANDATORY_META)
      if (!has(meta, k) && !reported.has(k)) at('missing-meta', metaSpan, { key: k })
    if (!has(meta, 'composer') && !has(meta, 'artist'))
      at('missing-meta', metaSpan, { key: 'composer' })
  }
  // The file hash moved to `end`.
  const metaHash = meta.get('hash')
  if (metaHash) {
    at('misplaced-key', metaHash.keySpan, { key: 'hash' }, 'end')
    meta.delete('hash')
  }
  for (const [k, kv] of endKeys) if (k !== 'hash') at('misplaced-key', kv.keySpan, { key: k })
  // `title-<lang>`: the title in a language, any BCP 47 tag in lower case.
  const titles: Record<string, string> = {}
  for (const [k, kv] of meta)
    if (k.startsWith('title-')) {
      if (BCP47.test(k.slice(6))) titles[k.slice(6)] = kv.value
      else at('bad-lang', kv.keySpan, undefined, 'title-en')
      meta.delete(k)
    }
  const metaExtra = extraOf(meta, WORK_META_KEYS, 'unknown-meta', at)
  const check = <T>(
    lines: Map<string, KeyLine>,
    k: string,
    read: (v: string) => T | undefined,
    code: SongIssueCode,
    hint?: string,
  ): T | undefined => {
    const kv = lines.get(k)
    if (kv === undefined || kv.value === '') return undefined
    const r = read(kv.value)
    if (r === undefined) at(code, kv.valueSpan, undefined, hint)
    return r
  }
  const id = check(meta, 'id', (v) => (SLUG.test(v) ? v : undefined), 'bad-id')
  const tempo = check(meta, 'tempo', readTempo, 'bad-tempo')
  const meter = check(meta, 'meter', parseMeter, 'bad-meter', '4/4')
  const key: Key | undefined = check(meta, 'key', parseKey, 'bad-key', 'A minor')
  const origin = check(meta, 'origin', (v) => parseRefs(v, 'arrangement'), 'bad-origin')
  const levelScale = check(meta, 'level-scale', readLevel, 'bad-level-scale')
  const requires = listOf(meta, 'requires', /[ \t]+/)
  // No feature of `requires:` is implemented yet: each one stops reading.
  for (const f of requires ?? [])
    at('unsupported-feature', meta.get('requires')!.valueSpan, { feature: f })
  closed(meta, 'source-kind', at)
  const sourceHash = hashOf(meta, 'source-hash', at)
  const fileHash = hashOf(endKeys, 'hash', at)

  place('eof')

  // ----- extension data -----
  extraBlocks.forEach((b, k) => {
    if (!b.word.startsWith('x-')) return
    const data = extensionData(b)
    const hash = data.keys.get('hash')
    if (hash !== undefined && !/^sha256-[0-9a-f]{64}$/.test(hash))
      return at('bad-hash', extraSpans[k]!, undefined, 'sha256-…')
    const fault = extensionFault(data)
    if (fault?.kind === 'encoding')
      at('bad-list-value', extraSpans[k]!, { key: 'encoding', value: fault.value }, 'base64')
    else if (fault?.kind === 'data') at('bad-extension-data', extraSpans[k]!, { block: b.word })
    else if (fault)
      at('extension-hash-mismatch', extraSpans[k]!, {
        block: b.word,
        expected: fault.expected,
        actual: fault.actual,
      })
  })

  // ----- tracks -----
  const trackSources: TrackSource[] = []
  const trackModels: SongTrack[] = []
  let opaqueWarned = false
  for (const t of tracks) {
    const keys: Record<string, SourceSpan> = {}
    for (const [k, kv] of t.keys) keys[k] = kv.keySpan
    trackSources.push({ header: t.header, keys })
    for (const k of ['family', 'instrument'])
      if (!has(t.keys, k)) at('missing-track-key', t.header, { key: k })
    const familyName = t.keys.get('family')?.value ?? ''
    const known = familyIn(families, familyName)
    const meant =
      known !== undefined || KNOWN_FAMILIES.includes(familyName) || EXT.test(familyName)
        ? undefined
        : meantFamily(familyName)
    const legal = meant === undefined && SLUG.test(familyName)
    if (familyName !== '' && !legal)
      at('unknown-family', t.keys.get('family')!.valueSpan, { family: familyName }, meant)
    if (familyName !== '' && legal && !known && !opaqueWarned) {
      opaqueWarned = true
      at('opaque-family', t.keys.get('family')!.valueSpan, { family: familyName })
    }
    const voicesLine = t.keys.get('voices')
    let voices = voicesLine && voicesLine.value !== '' ? voicesLine.value.split(/[ \t]+/) : []
    if (
      voicesLine &&
      voicesLine.value !== '' &&
      (voices.length > 4 ||
        new Set(voices).size !== voices.length ||
        !voices.every((v) => SLUG.test(v)))
    ) {
      at('bad-voices', voicesLine.valueSpan)
      voices = [] // reported once: the bars are not held to a broken declaration
    } else if (known?.voiceLabels && voices.some((v) => !known.voiceLabels!.includes(v))) {
      at('bad-voices', voicesLine!.valueSpan, undefined, known.voiceLabels.join(' '))
      voices = []
    }
    for (const k of known?.requiredTrackKeys ?? [])
      if (!has(t.keys, k)) at('missing-track-key', t.header, { key: k })
    const fretted = familyName === 'fretted'
    const own = ['family', 'instrument', 'voices', ...(known?.trackKeys ?? [])]
    const extra: Record<string, string> = {}
    for (const [k, kv] of t.keys) {
      if (own.includes(k)) continue
      // An opaque family's keys are its own: kept without a warning (muss.ebnf, track-block).
      if (known && !EXT.test(k)) at('unknown-track-key', kv.keySpan, { key: k })
      extra[k] = kv.value
    }
    let tuning: Pitch[] = []
    let capo = 0
    let frets = 0
    if (fretted) {
      // The model of a neck needs its strings, whatever module reads the atoms.
      if (!has(t.keys, 'tuning')) at('missing-track-key', t.header, { key: 'tuning' })
      tuning = readTuning(t.keys.get('tuning'), at)
      capo = wholeKey(t.keys, 'capo', 0, 24, 'bad-capo', 0, at)
      frets = wholeKey(t.keys, 'frets', 1, 36, 'bad-frets', 24, at)
    }
    trackModels.push({
      id: t.id,
      family: familyName,
      ...(voices.length > 0 ? { voices } : {}),
      instrument: t.keys.get('instrument')?.value ?? '',
      tuning,
      capo,
      frets,
      ...(Object.keys(extra).length > 0 ? { extra } : {}),
    })
  }

  // ----- layers of words -----
  const layers: LyricsLayer[] = []
  for (const l of rawLyrics) {
    for (const k of ['lang', 'license', 'source'])
      if (!has(l.keys, k)) at('missing-lyrics-key', l.header, { key: k })
    const lang = check(l.keys, 'lang', (v) => (BCP47.test(v) ? v : undefined), 'bad-lang', 'ru')
    const of = l.keys.get('of')
    if (of && of.value !== '' && !layers.some((x) => x.id === of.value))
      at('bad-lyrics-of', of.valueSpan, { of: of.value })
    const status = check(l.keys, 'status', readStatus, 'bad-status', 'draft')
    const extra = extraOf(l.keys, LYRICS_KEYS, 'unknown-meta', at)
    layers.push({
      id: l.id,
      ...optional('name', l.name),
      lang: lang ?? '',
      ...optional('author', l.keys.get('author')?.value),
      ...optional('of', of?.value),
      license: l.keys.get('license')?.value ?? '',
      source: l.keys.get('source')?.value ?? '',
      ...optional('status', status),
      ...(Object.keys(extra).length > 0 ? { extra } : {}),
    })
  }
  const layerIds = layers.map((l) => l.id)

  // ----- arrangements -----
  const arrangementSources: ArrangementSource[] = []
  const arrangementModels: Arrangement[] = []
  const meterOf = new Map<string, Meter>()
  arrangements.forEach((a, index) => {
    const keys: Record<string, SourceSpan> = {}
    for (const [k, kv] of a.keys) keys[k] = kv.keySpan
    if (!has(a.keys, 'track')) at('missing-arrangement-key', a.header, { key: 'track' })
    if (a.sections.length === 0 && !a.lostSection)
      at('missing-block', a.header, { block: 'section' })
    const extra = extraOf(a.keys, ARRANGEMENT_KEYS, 'unknown-meta', at)
    const trackId = a.keys.get('track')?.value ?? ''
    const trackIndex = tracks.findIndex((t) => t.id === trackId)
    // No track at all is `missing-block` already.
    if (trackId !== '' && trackIndex === -1 && tracks.length > 0)
      at('unknown-track', a.keys.get('track')!.valueSpan, { track: trackId })
    const track = trackModels[trackIndex]
    const notation = check(
      a.keys,
      'notation',
      (v): SongNotation | undefined => (v === 'notes' || v === 'chart' ? v : undefined),
      'bad-notation',
      'chart',
    )
    if (notation === 'chart' && track && NO_CHART.has(track.family))
      at('unsupported-notation', a.keys.get('notation')!.valueSpan, { family: track.family })
    const level = check(a.keys, 'level', readLevel, 'bad-level')
    const follows = check(a.keys, 'follows', (v) => (SLUG.test(v) ? v : undefined), 'bad-id')
    const followsLine = a.keys.get('follows')
    if (follows !== undefined && !arrangements.slice(0, index).some((b) => b.id === follows))
      at('bad-follows', followsLine!.valueSpan, { follows })
    if (follows !== undefined)
      for (const k of ['tempo', 'meter']) {
        const kv = a.keys.get(k)
        if (kv) at('misplaced-attribute', kv.keySpan, { key: k })
      }
    if (follows !== undefined && a.formSpan) at('follower-form', a.formSpan)
    if (follows === undefined && !a.formSpan && !followsLine && a.sections.length > 0)
      at('missing-form', a.header, { arrangement: a.id })
    const arrKey = check(a.keys, 'key', parseKey, 'bad-key', 'A minor')
    const arrTempo = check(a.keys, 'tempo', readTempo, 'bad-tempo')
    const arrMeter = check(a.keys, 'meter', parseMeter, 'bad-meter', '4/4')
    const status = check(a.keys, 'status', readStatus, 'bad-status', 'draft')
    const review = check(
      a.keys,
      'review',
      (v): SongReview | undefined =>
        v === 'generated' || v === 'reviewed' || v === 'authored' ? v : undefined,
      'bad-review',
      'authored',
    )
    const from = check(a.keys, 'from', (v) => (SLUG.test(v) ? v : undefined), 'bad-id')
    const ops = closed(a.keys, 'ops', at)
    const computed = closed(a.keys, 'computed', at)
    const absent = closed(a.keys, 'absent', at, ASPECTS)
    const hash = hashOf(a.keys, 'hash', at)

    // The meter in effect at the start of every section: the leader's, along the chain.
    const leaderMeter = follows === undefined ? undefined : meterOf.get(follows)
    const startMeter = leaderMeter ?? arrMeter ?? meter ?? COMMON_TIME
    meterOf.set(a.id, startMeter)
    const family = track
      ? (familyIn(families, track.family) ?? opaqueFamily(track.family))
      : undefined
    const facts = track && family ? family.facts(track) : undefined
    const sectionSources: SectionSource[] = []
    const sections: SongSection<WorkNote>[] = a.sections.map((s) => {
      if (follows !== undefined) {
        if (s.name !== undefined) at('misplaced-attribute', s.header, { key: 'name' })
        if (s.role !== undefined) at('misplaced-attribute', s.attrs.role!, { key: 'role' })
      }
      let inEffect: Meter = startMeter
      const bars: SongBar<WorkNote>[] = []
      const barSources: BarSource[] = []
      for (const b of s.bars) {
        if (!family) break
        const parsed = parseBar(
          b.text,
          {
            line: b.line,
            meter: inEffect,
            family,
            track: facts,
            ...(track?.voices ? { voices: track.voices } : {}),
          },
          issues,
        )
        if (!parsed) continue
        const lyrics = readLyrics(b.lyrics!, layerIds, issues)
        bars.push(lyrics ? { ...parsed.bar, lyrics } : parsed.bar)
        barSources.push(parsed.source)
        if (parsed.bar.meter) inEffect = parsed.bar.meter
      }
      if (s.bars.length === 0) at('empty-section', s.header, { section: s.id })
      sectionSources.push({ header: s.header, attrs: s.attrs, bars: barSources })
      return {
        id: s.id,
        ...(s.name === undefined ? {} : { name: s.name }),
        ...(s.role === undefined ? {} : { role: s.role }),
        ...(s.ring ? { ring: true as const } : {}),
        ...(s.strum === undefined ? {} : { strum: s.strum }),
        ...(s.swing === undefined ? {} : { swing: s.swing }),
        ...(s.origin === undefined ? {} : { origin: s.origin }),
        bars,
        ...(Object.keys(s.extra).length > 0 ? { extra: s.extra } : {}),
      }
    })
    arrangementSources.push({
      header: a.header,
      keys,
      sections: sectionSources,
      form: a.formSpan ?? a.header,
      formIds: (a.form ?? []).map((f) => f.span),
    })
    arrangementModels.push({
      id: a.id,
      ...optional('name', a.name),
      track: trackId,
      notation: notation ?? 'notes',
      ...optional('level', level),
      ...optional('follows', follows),
      ...optional('key', arrKey),
      ...optional('tempo', arrTempo),
      ...optional('meter', arrMeter),
      ...optional('arranger', a.keys.get('arranger')?.value || undefined),
      ...optional('status', status),
      ...optional('review', review),
      ...optional('from', from),
      ...optional('ops', ops),
      ...optional('computed', computed),
      ...optional('absent', absent),
      ...optional('hash', hash),
      ...(Object.keys(extra).length > 0 ? { extra } : {}),
      sections,
      ...(a.form ? { form: a.form.map((f) => f.id) } : {}),
    })
  })

  const source: WorkSource = {
    header,
    meta: metaSource,
    tracks: trackSources,
    arrangements: arrangementSources,
    ...(endSpan
      ? {
          end: {
            header: endSpan,
            keys: Object.fromEntries([...endKeys].map(([k, kv]) => [k, kv.keySpan])),
          },
        }
      : {}),
  }
  if (issues.some((i) => i.severity === 'error')) return { source }

  const metaModel: WorkMeta = {
    title: metaValue('title')!,
    ...(Object.keys(titles).length > 0 ? { titles } : {}),
    ...optional('composer', metaValue('composer')),
    ...optional('artist', metaValue('artist')),
    license: metaValue('license')!,
    source: metaValue('source')!,
    ...optional('origin', origin),
    ...optional('levelScale', levelScale),
    ...optional('requires', requires),
    ...optional('sourceKind', metaValue('source-kind')),
    ...optional('sourceLicense', metaValue('source-license')),
    ...optional('sourceHash', sourceHash),
    ...optional('tool', metaValue('tool')),
    ...(Object.keys(metaExtra).length > 0 ? { extra: metaExtra } : {}),
  }
  const signatureModel: WorkSignature | undefined = signature && {
    alg: signature.alg,
    keys: Object.fromEntries([...signature.keys].map(([k, kv]) => [k, kv.value])),
  }
  const work: WorkDoc = {
    formatVersion: 1,
    id: id!,
    meta: metaModel,
    tempo: tempo!,
    meter: meter!,
    ...optional('key', key),
    tracks: trackModels,
    arrangements: arrangementModels,
    ...(extraBlocks.length > 0 ? { extraBlocks } : {}),
    ...(Object.keys(comments).length > 0 ? { comments } : {}),
    ...(layers.length > 0 ? { lyrics: layers } : {}),
    ...optional('signature', signatureModel),
    ...(endSpan ? { end: optional('hash', fileHash) } : {}),
  }
  return { work, source }
}

type At = (code: SongIssueCode, span: SourceSpan, args?: SongIssueArgs, hint?: string) => void

const readTempo = (v: string) => inRange(parseWhole(v, 3), 20, 400)
const readLevel = (v: string) => inRange(parseWhole(v, 3), 1, 255)
const readStatus = (v: string): SongStatus | undefined =>
  v === 'draft' || v === 'published' ? v : undefined
/** A BCP 47 tag, by its shape: a language, then subtags of 1–8 letters or digits. */
const BCP47 = /^[a-zA-Z]{2,3}(?:-[a-zA-Z0-9]{1,8})*$/
const LYRICS_KEYS: readonly string[] = ['lang', 'author', 'of', 'license', 'source', 'status']

/** Keys outside `known`: `x-…` are kept silently, others kept and warned. */
/** The lyric lines of a bar, in canonical order; a line twice (layer and stanza) is reported. */
function readLyrics(
  lines: readonly { readonly line: number; readonly text: string }[],
  layers: readonly string[],
  issues: SongIssue[],
): LyricLine[] | undefined {
  if (lines.length === 0) return undefined
  const out: LyricLine[] = []
  for (const l of lines) {
    const read = readLyricLine(l.text, l.line, layers, issues)
    if (!read) continue
    if (out.some((x) => x.layer === read.layer && x.stanza === read.stanza)) {
      const at = indentOf(l.text)
      issues.push(issueAt('duplicate-lyric-line', spanOf(l.line, l.text, at, at + 1)))
      continue
    }
    out.push(read)
  }
  return out.sort(compareLyricLines(layers))
}

function extraOf(
  lines: Map<string, KeyLine>,
  known: readonly string[],
  code: SongIssueCode,
  at: At,
): Record<string, string> {
  const extra: Record<string, string> = {}
  for (const [k, kv] of lines) {
    if (known.includes(k)) continue
    if (!EXT.test(k)) at(code, kv.keySpan, { key: k })
    extra[k] = kv.value
  }
  return extra
}

function listOf(lines: Map<string, KeyLine>, k: string, sep: RegExp): string[] | undefined {
  const v = lines.get(k)?.value
  return v === undefined || v === '' ? undefined : v.split(sep).filter((x) => x !== '')
}

/** A value (or a comma list) from a closed list or an `x-…` name (muss.ebnf). */
function closed(
  lines: Map<string, KeyLine>,
  k: string,
  at: At,
  list: readonly string[] = CLOSED_LISTS[k]!,
): string[] | undefined {
  const values = listOf(lines, k, /[ \t]*,[ \t]*/)
  for (const v of values ?? [])
    if (!list.includes(v) && !EXT.test(v))
      at('bad-list-value', lines.get(k)!.valueSpan, { key: k, value: v })
  return values
}

/** `sha256-<64 hex>`; another algorithm is `unsupported-hash`. */
function hashOf(lines: Map<string, KeyLine>, k: string, at: At): string | undefined {
  const kv = lines.get(k)
  if (!kv || kv.value === '') return undefined
  const m = HASH.exec(kv.value)
  if (!m) {
    at('bad-hash', kv.valueSpan, undefined, 'sha256-…')
    return undefined
  }
  const digits = HASH_ALGS.get(m[1]!)
  if (digits === undefined) at('unsupported-hash', kv.valueSpan, { alg: m[1]! })
  else if (m[2]!.length !== digits) at('bad-hash', kv.valueSpan)
  return kv.value
}

function readTuning(kv: KeyLine | undefined, at: At): Pitch[] {
  if (!kv || kv.value === '') return []
  const tuning: Pitch[] = []
  const re = /[^ \t]+/g
  let bad = false
  for (let m = re.exec(kv.value); m; m = re.exec(kv.value)) {
    const p = parsePitch(m[0])
    const from = kv.valueAt + m.index
    if (p) tuning.push(p)
    else {
      bad = true
      at('bad-pitch', spanOf(kv.line, kv.raw, from, from + m[0].length), undefined, 'E2')
    }
  }
  if (!bad && (tuning.length < 2 || tuning.length > 12))
    at('bad-tuning', kv.valueSpan, { strings: tuning.length })
  return bad || tuning.length < 2 || tuning.length > 12 ? [] : tuning
}

function wholeKey(
  lines: Map<string, KeyLine>,
  k: string,
  min: number,
  max: number,
  code: SongIssueCode,
  fallback: number,
  at: At,
): number {
  const kv = lines.get(k)
  if (!kv || kv.value === '') return fallback
  const v = inRange(parseWhole(kv.value, 2), min, max)
  if (v === undefined) at(code, kv.valueSpan, { max })
  return v ?? fallback
}
