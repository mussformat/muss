import type { Meter } from '../time/meter'
import { printBar } from './bar'
import type { FamilyRegistry } from './read'
import { DEFAULT_FAMILIES, familyIn } from './read'
import { opaqueFamily } from './family'
import { quote, sectionHeader } from './print'
import { printLyricLine } from './lyrics'
import type { Arrangement, LyricsLayer, SongTrack, WorkDoc } from './types'
import { SONG_FORMAT } from './types'
import { byCodePoint } from './codes'
import { printKey, printMeter, printPitch, printSongRef } from './values'

/**
 * The canonical text of a `muss` file: one spelling per model, so
 * `parseWork(printWork(w))` gives `w` back and the print is a fixed point. Layout: LF,
 * a blank line between blocks, two-space indented keys, a final newline; known keys in a fixed
 * order, `x-…` and unknown ones sorted, `hash` last; blocks `meta`, tracks, unknown blocks (the
 * head), arrangements in file order, `signature`, `end`. Comments go back to the
 * element they belong to (`WorkDoc.comments`).
 *
 * Hashes are taken over this print WITHOUT the `hash:` lines and without
 * comments: an arrangement's over its block, the file's (written in `end`, p. 16) over the head
 * (`meta`, tracks, unknown blocks) and then the arrangement hashes, one per line.
 */

/** A printed line with the address of its element: `weave` puts the comments back by it. */
interface Line {
  readonly text: string
  readonly at?: string
}

/** The lines of one block, addressed by the block's address. */
interface Block {
  readonly at: string
  readonly lines: Line[]
}

const block = (at: string, header: string): Block => ({ at, lines: [{ text: header, at }] })
const kv = (b: Block, k: string, v: string | number | undefined) => {
  if (v !== undefined) b.lines.push({ text: `  ${k}: ${v}`, at: `${b.at}.${k}` })
}
const extras = (b: Block, extra: Readonly<Record<string, string>> | undefined) => {
  for (const k of Object.keys(extra ?? {}).sort()) kv(b, k, extra![k])
}
const list = (xs: readonly string[] | undefined, sep: string) => xs && xs.join(sep)
const texts = (lines: readonly Line[]): string[] => lines.map((l) => l.text)
const BLANK: Line = { text: '' }

/**
 * The lines with the comments woven in: comment lines before their element, a trailing one after it.
 * The comments of a key this print leaves out (`notation: notes`, `hash:` without hashes) are never
 * dropped: they go before the next printed element after the block's keys — where a reader puts them
 * back, so the print stays a fixed point.
 */
function weave(lines: readonly Line[], notes: WorkDoc['comments']): string[] {
  const get = (at: string) => (notes && Object.hasOwn(notes, at) ? notes[at] : undefined)
  const printed = new Set(lines.map((l) => l.at))
  const orphans = new Map<string, string[]>()
  for (const [at, c] of Object.entries(notes ?? {})) {
    const dot = at.indexOf('.')
    if (dot === -1 || printed.has(at)) continue
    const block = at.slice(0, dot)
    orphans.set(block, [...(orphans.get(block) ?? []), ...(c.before ?? [])])
  }
  const out: string[] = []
  let keysOf: string | undefined
  let carry: string[] = []
  for (const l of lines) {
    if (keysOf !== undefined && l.at?.startsWith(`${keysOf}.`) !== true) {
      carry = [...carry, ...(orphans.get(keysOf) ?? [])]
      keysOf = undefined
    }
    if (l.at !== undefined && !/[./]/.test(l.at)) keysOf = l.at
    const c = l.at === undefined ? undefined : get(l.at)
    const indent = l.text.startsWith('  ') ? '  ' : ''
    if (l.text !== '') {
      for (const b of [...carry, ...(c?.before ?? [])]) out.push(`${indent}${b}`)
      carry = []
    }
    out.push(c?.trailing === undefined ? l.text : `${l.text} ${c.trailing}`)
  }
  if (keysOf !== undefined) carry = [...carry, ...(orphans.get(keysOf) ?? [])]
  return [...out, ...carry, ...(get('eof')?.before ?? [])]
}

export interface PrintOptions {
  /** Print the `hash:` lines (absent: true). Hashes are computed without them. */
  readonly hashes?: boolean
  readonly families?: FamilyRegistry
}

function headLines(w: WorkDoc): Line[] {
  const b = block('meta', 'meta')
  const m = w.meta
  kv(b, 'id', w.id)
  kv(b, 'title', m.title)
  for (const tag of Object.keys(m.titles ?? {}).sort(byCodePoint))
    kv(b, `title-${tag}`, m.titles![tag])
  kv(b, 'composer', m.composer)
  kv(b, 'artist', m.artist)
  kv(b, 'license', m.license)
  kv(b, 'source', m.source)
  kv(b, 'tempo', w.tempo)
  kv(b, 'meter', printMeter(w.meter))
  kv(b, 'key', w.key && printKey(w.key))
  kv(b, 'origin', m.origin?.map(printSongRef).join(' '))
  kv(b, 'level-scale', m.levelScale)
  kv(b, 'requires', list(m.requires, ' '))
  kv(b, 'source-kind', m.sourceKind)
  kv(b, 'source-license', m.sourceLicense)
  kv(b, 'source-hash', m.sourceHash)
  kv(b, 'tool', m.tool)
  extras(b, m.extra)
  const out = b.lines
  w.tracks.forEach((t, k) => out.push(BLANK, ...trackLines(t, `t${k}`)))
  ;(w.lyrics ?? []).forEach((l, k) => out.push(BLANK, ...layerLines(l, `l${k}`)))
  ;(w.extraBlocks ?? []).forEach((x, k) => {
    const at = `x${k}`
    out.push(BLANK, { text: x.head === '' ? x.word : `${x.word} ${x.head}`, at })
    x.lines.forEach((line, m) => out.push({ text: `  ${line}`, at: `${at}/${m}` }))
  })
  return out
}

/** `meta`, the tracks and the unknown blocks: what the file hash covers besides the arrangements. */
export function printHead(w: WorkDoc): string[] {
  return texts(headLines(w))
}

function layerLines(l: LyricsLayer, at: string): Line[] {
  const b = block(at, l.name === undefined ? `lyrics ${l.id}` : `lyrics ${l.id} ${quote(l.name)}`)
  kv(b, 'lang', l.lang)
  kv(b, 'author', l.author)
  kv(b, 'of', l.of)
  kv(b, 'license', l.license)
  kv(b, 'source', l.source)
  kv(b, 'status', l.status)
  extras(b, l.extra)
  return b.lines
}

function trackLines(t: SongTrack, at: string): Line[] {
  const b = block(at, `track ${t.id}`)
  kv(b, 'family', t.family)
  kv(b, 'instrument', t.instrument)
  kv(b, 'voices', list(t.voices, ' '))
  if (t.family === 'fretted') {
    kv(b, 'tuning', t.tuning.map(printPitch).join(' '))
    kv(b, 'capo', t.capo)
    kv(b, 'frets', t.frets)
  }
  extras(b, t.extra)
  return b.lines
}

function arrangementLines(
  w: WorkDoc,
  a: Arrangement,
  meter: Meter,
  opts: PrintOptions,
  at: string,
): Line[] {
  const b = block(
    at,
    a.name === undefined ? `arrangement ${a.id}` : `arrangement ${a.id} ${quote(a.name)}`,
  )
  kv(b, 'track', a.track)
  if (a.notation === 'chart') kv(b, 'notation', 'chart')
  kv(b, 'level', a.level)
  kv(b, 'follows', a.follows)
  kv(b, 'key', a.key && printKey(a.key))
  kv(b, 'tempo', a.tempo)
  kv(b, 'meter', a.meter && printMeter(a.meter))
  kv(b, 'arranger', a.arranger)
  kv(b, 'status', a.status)
  kv(b, 'review', a.review)
  kv(b, 'from', a.from)
  kv(b, 'ops', list(a.ops, ','))
  kv(b, 'computed', list(a.computed, ','))
  kv(b, 'absent', list(a.absent, ','))
  extras(b, a.extra)
  if (opts.hashes !== false) kv(b, 'hash', a.hash)
  const track = w.tracks.find((t) => t.id === a.track)!
  const families = opts.families ?? DEFAULT_FAMILIES
  const family = familyIn(families, track.family) ?? opaqueFamily(track.family)
  const ctx = { family, track: family.facts(track) }
  const out = b.lines
  a.sections.forEach((s, i) => {
    out.push({ text: sectionHeader(s), at: `${at}/s${i}` })
    let inEffect = meter
    s.bars.forEach((bar, j) => {
      const barAt = `${at}/s${i}/b${j}`
      out.push({ text: printBar(bar, ctx, inEffect), at: barAt })
      ;(bar.lyrics ?? []).forEach((l, k) => {
        const text = printLyricLine(l, w.lyrics?.[0]?.id)
        out.push(k === 0 ? { text, at: `${barAt}/"` } : { text })
      })
      inEffect = bar.meter ?? inEffect
    })
  })
  if (a.form) out.push({ text: `form ${a.form.join(' ')}`, at: `${at}/form` })
  return out
}

/** One `arrangement` block. `meter` — the meter its sections start with (the leader's for a follower). */
export function printArrangement(
  w: WorkDoc,
  a: Arrangement,
  meter: Meter,
  opts: PrintOptions = {},
): string[] {
  return texts(arrangementLines(w, a, meter, opts, ''))
}

/** The meter every section of `a` starts with: its own, or along `follows`, or the work's. */
export function startMeter(w: WorkDoc, a: Arrangement): Meter {
  for (let x: Arrangement | undefined = a; x;) {
    if (!x.follows) return x.meter ?? w.meter
    const lead: string = x.follows
    x = w.arrangements.find((y) => y.id === lead)
  }
  return w.meter
}

export function printWork(w: WorkDoc, opts: PrintOptions = {}): string {
  const out: Line[] = [{ text: `muss ${SONG_FORMAT}` }, BLANK, ...headLines(w)]
  w.arrangements.forEach((a, k) =>
    out.push(BLANK, ...arrangementLines(w, a, startMeter(w, a), opts, `a${k}`)),
  )
  if (w.signature) {
    const b = block('sig', `signature ${w.signature.alg}`)
    for (const k of Object.keys(w.signature.keys).sort()) kv(b, k, w.signature.keys[k])
    out.push(BLANK, ...b.lines)
  }
  if (w.end) {
    const b = block('end', 'end')
    if (opts.hashes !== false) kv(b, 'hash', w.end.hash)
    out.push(BLANK, ...b.lines)
  }
  return [...weave(out, w.comments), ''].join('\n')
}
