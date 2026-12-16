import { checkSong } from './check'
import type { SongIssue, SongIssueArgs, SongIssueCode } from './codes'
import { compareIssues } from './codes'
import type { SongSpans } from './lex'
import { lexLine, locate, utf8Length } from './lex'
import { printArrangement, printHead, startMeter } from './print-work'
import { arrangement, chainOf, frameOf } from './project'
import type { SongFamily } from './family'
import type { FamilyRegistry, WorkSource } from './read'
import { DEFAULT_FAMILIES, familyIn, readMuss } from './read'
import { sha256 } from './sha256'
import type { SourceSpan } from './source'
import { issueAt, spanOf } from './source'
import type { SongBar, WorkDoc } from './types'
import { SONG_FORMAT, WORK_LIMITS } from './types'

/**
 * `parseWork(text)` — from a `muss` text to the model of the work:
 *
 * 1. lexis of the whole text: size, BOM, line ends;
 * 2. the first line: `muss N` — the major version only;
 * 3. lexis of the other lines, then the reader (syntax, with recovery);
 * 4. when the syntax is clean: the checks of the work (`follows` and the skeleton, tracks, levels,
 *    hashes) and `checkSong` on every arrangement's projection.
 *
 * Never throws; every issue is data, sorted by line, column and code.
 */

export type WorkResult =
  | {
      readonly ok: true
      readonly work: WorkDoc
      readonly warnings: readonly SongIssue[]
      readonly source: WorkSource
    }
  | { readonly ok: false; readonly issues: readonly SongIssue[] }

export interface WorkParseOptions {
  /** Families with a module (absent: `fretted`); others are read as opaque. */
  readonly families?: FamilyRegistry
}

const HEADER = /^muss[ \t]+([1-9]\d{0,5})[ \t]*$/

export function parseWork(text: string, opts: WorkParseOptions = {}): WorkResult {
  const families = opts.families ?? DEFAULT_FAMILIES
  const bytes = utf8Length(text, WORK_LIMITS.bytes)
  if (bytes > WORK_LIMITS.bytes)
    return failed([
      issueAt('too-large', { line: 1, col: 1, length: 1 }, { bytes, limit: WORK_LIMITS.bytes }),
    ])
  const issues: SongIssue[] = []
  const lines = nfc(text.startsWith('﻿') ? text.slice(1) : text, issues).split(/\r?\n/)
  const first = lines[0]!
  const firstSpan = spanOf(1, first, 0, first.length)
  const head = HEADER.exec(first)
  if (!head) return failed([issueAt('bad-header', firstSpan, undefined, `muss ${SONG_FORMAT}`)])
  const version = Number(head[1])
  if (version > SONG_FORMAT) {
    const at = first.indexOf(head[1]!, 4)
    return failed([
      issueAt('unsupported-version', spanOf(1, first, at, at + head[1]!.length), {
        file: version,
        reader: SONG_FORMAT,
      }),
    ])
  }

  const clean = lines.map((line, n) => (n === 0 ? line : lexLine(line, n + 1, issues)))
  const { work, source } = readMuss(clean, issues, families)
  if (!work || issues.some((i) => i.severity === 'error')) return failed(issues)
  checkWork(work, source, families, issues)
  issues.sort(compareIssues)
  return issues.some((i) => i.severity === 'error')
    ? { ok: false, issues }
    : { ok: true, work, warnings: issues, source }
}

/**
 * The text in Unicode NFC: `é` typed as `e` + U+0301 is the same letter, the same
 * hash. Not in NFC: one warning at the first line that changes, and the text is read in NFC.
 */
function nfc(text: string, issues: SongIssue[]): string {
  const normal = text.normalize('NFC')
  if (normal === text) return text
  const lines = text.split(/\r?\n/)
  const n = lines.findIndex((l) => l !== l.normalize('NFC'))
  issues.push(issueAt('not-nfc', spanOf(n + 1, lines[n]!, 0, lines[n]!.length)))
  return normal
}

function failed(issues: SongIssue[]): WorkResult {
  return { ok: false, issues: issues.sort(compareIssues) }
}

/** The checks across arrangements, then the music of each projection, then the hashes. */
function checkWork(
  work: WorkDoc,
  source: WorkSource,
  families: FamilyRegistry,
  issues: SongIssue[],
): void {
  const seen = new Set<string>()
  const at = (code: SongIssueCode, span: SourceSpan, args?: SongIssueArgs) => {
    const issue = issueAt(code, span, args)
    const key = `${issue.line}:${issue.col}:${code}:${JSON.stringify(args ?? {})}`
    if (seen.has(key)) return // a section inherited by several arrangements is reported once
    seen.add(key)
    issues.push(issue)
  }
  const scale = work.meta.levelScale ?? 5

  work.tracks.forEach((t, ti) => {
    if (!work.arrangements.some((a) => a.track === t.id))
      at('unused-track', source.tracks[ti]!.header, { track: t.id })
  })

  work.arrangements.forEach((a, ai) => {
    const src = source.arrangements[ai]!
    if (a.level !== undefined && a.level > scale)
      at('level-above-scale', src.keys.level!, { level: a.level, scale })
    const before = issues.length
    if (a.follows !== undefined) checkSkeleton(work, source, ai, at)
    // A broken skeleton is reported alone: the projection would mix sections that do not fit.
    if (issues.length > before) return

    // The music of the projection; each section is located in the arrangement that wrote it.
    const song = arrangement(work, a.id)!
    const chain = chainOf(work, a.id)
    const rootIndex = work.arrangements.indexOf(chain.at(-1)!)
    const songSource: SongSpans = {
      header: source.header,
      meta: source.meta,
      track: source.tracks[work.tracks.findIndex((t) => t.id === a.track)]!.keys,
      sections: song.sections.map((s) => {
        const writer = chain.find((x) => x.sections.some((y) => y.id === s.id))!
        const wi = work.arrangements.indexOf(writer)
        return source.arrangements[wi]!.sections[writer.sections.findIndex((y) => y.id === s.id)]!
      }),
      form: source.arrangements[rootIndex]!.form,
      formIds: source.arrangements[rootIndex]!.formIds,
    }
    const family = familyIn(families, song.track.family) as SongFamily<unknown, unknown> | undefined
    for (const p of checkSong(song, family)) at(p.code, locate(p.at, songSource), p.args)
  })

  const { arrangements: computed, file } = workHashes(work, families)
  work.arrangements.forEach((a, ai) => {
    if (a.hash?.startsWith('sha256-') && a.hash !== computed[ai])
      at('hash-mismatch', source.arrangements[ai]!.keys.hash!, {
        arrangement: a.id,
        expected: a.hash,
        actual: computed[ai]!,
      })
  })
  const fileHash = work.end?.hash
  if (fileHash?.startsWith('sha256-')) {
    if (fileHash !== file)
      at('hash-mismatch', source.end!.keys.hash!, { expected: fileHash, actual: file })
  }
}

/**
 * The hashes of a work: of every arrangement — SHA-256 of its canonical
 * print without the hash lines — and of the file — of the head followed by the arrangement hashes.
 */
export function workHashes(
  work: WorkDoc,
  families: FamilyRegistry = DEFAULT_FAMILIES,
): { readonly arrangements: readonly string[]; readonly file: string } {
  const arrangements = work.arrangements.map(
    (a) =>
      `sha256-${sha256(printArrangement(work, a, startMeter(work, a), { hashes: false, families }).join('\n'))}`,
  )
  return {
    arrangements,
    file: `sha256-${sha256([...printHead(work), ...arrangements].join('\n'))}`,
  }
}

/**
 * The work with its hashes written: a generator stamps them, the reader checks them, never by hand
 *. Printed, it reads back to itself.
 */
export function withHashes(work: WorkDoc, families: FamilyRegistry = DEFAULT_FAMILIES): WorkDoc {
  const h = workHashes(work, families)
  return {
    ...work,
    arrangements: work.arrangements.map((a, i) => ({ ...a, hash: h.arrangements[i]! })),
    end: { ...work.end, hash: h.file },
  }
}

/** A follower repeats its leader's skeleton: sections in order, bar counts, bar frames. */
function checkSkeleton(
  work: WorkDoc,
  source: WorkSource,
  ai: number,
  at: (code: SongIssueCode, span: SourceSpan, args?: SongIssueArgs) => void,
): void {
  const a = work.arrangements[ai]!
  const src = source.arrangements[ai]!
  const lead = arrangement(work, a.follows!)!
  const ids = lead.sections.map((s) => s.id)
  let last = -1
  a.sections.forEach((s, si) => {
    const ssrc = src.sections[si]!
    const k = ids.indexOf(s.id)
    if (k <= last) {
      at('skeleton-sections', ssrc.header, { section: s.id })
      return
    }
    last = k
    const ls = lead.sections[k]!
    if (s.swing !== undefined && s.swing !== ls.swing)
      at('skeleton-frame', ssrc.attrs.swing!, { section: s.id, bar: 0, attr: 'swing' })
    if (s.bars.length !== ls.bars.length) {
      at('skeleton-bars', ssrc.header, {
        section: s.id,
        actual: s.bars.length,
        expected: ls.bars.length,
      })
      return
    }
    s.bars.forEach((b, bi) => {
      const attr = frameDiff(b, ls.bars[bi]!)
      if (attr !== undefined)
        at('skeleton-frame', ssrc.bars[bi]!.attrs[attr] ?? ssrc.bars[bi]!.start, {
          section: s.id,
          bar: bi + 1,
          attr,
        })
    })
  })
  const chain = chainOf(work, a.id)
  for (const id of ids) {
    if (a.sections.some((s) => s.id === id)) continue
    const writer = chain.find((x) => x.sections.some((s) => s.id === id))!
    if (writer.track !== a.track || writer.notation !== a.notation)
      at('inherit-mismatch', src.header, { section: id })
  }
}

/** The first frame attribute where two bars differ, by the name it is written with. */
function frameDiff(a: SongBar<unknown>, b: SongBar<unknown>): string | undefined {
  if (frameOf(a) === frameOf(b)) return undefined
  if (!!a.repeatStart !== !!b.repeatStart) return 'repeat-start'
  if (a.repeatEnd !== b.repeatEnd) return 'repeat-end'
  if (a.ending?.join(',') !== b.ending?.join(',')) return 'ending'
  if (a.tempo !== b.tempo) return 'tempo'
  if (a.swing !== b.swing) return 'swing'
  return 'meter'
}
