// The TypeScript side of the differential harness: for every `.muss` file given (or every `.muss`
// file of a directory given), one JSON line with what the reader and the algebra make of it.
// `rust/mussformat/examples/diff.rs` prints the same lines from the Rust reader; `run.mjs` compares
// them. Keep the two in step: same probes, same order, same shapes.
//
//   node tools/diff/ts.mjs FILE_OR_DIR...      (after `npm run build` in ts/)
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import * as m from '../../ts/dist/index.js'

const OPTS = { families: m.CORE_FAMILIES }
const THROW = 'THROW'
const PIECE_BARS = 64

const line = (i) =>
  [
    `${i.line}:${i.col}:${i.length}`,
    i.severity,
    i.code,
    ...Object.entries(i.args ?? {})
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([k, v]) => `${k}=${v}`),
  ].join(' ')
const lines = (issues) => issues.map(line)
const attempt = (f) => {
  try {
    return f()
  } catch {
    return THROW
  }
}
const print = (d) => m.printWork(m.embed(d), OPTS)
const nullish = (x) => (x === undefined ? null : x)

/** The bar indices probed: the ends, a third, a half, and spans between them. */
function picks(n) {
  const xs = [...new Set([0, 1, Math.floor(n / 3), Math.floor(n / 2), n - 1, n])].filter(
    (x) => x >= 0 && x <= n,
  )
  const out = []
  for (const x of xs)
    for (const z of new Set([x, x + 1, Math.floor((x + n) / 2) + 1, n]))
      if (z <= n) out.push([x, z])
  return out
}

function probe(text) {
  const out = []
  const r = m.parseWork(text, OPTS)
  if (!r.ok) {
    out.push(['issues', lines(r.issues)])
    return out
  }
  out.push(['warnings', lines(r.warnings)])
  const work = r.work
  const printed = m.printWork(work, OPTS)
  out.push(['print', printed])
  const h = m.workHashes(work, m.CORE_FAMILIES)
  const facts = work.arrangements.map((a, k) => {
    const doc = m.arrangement(work, a.id)
    return [a.id, doc ? m.skeletonRev(doc) : null, h.arrangements[k]]
  })
  out.push(['facts', facts, h.file])
  const again = m.parseWork(printed, OPTS)
  out.push(
    again.ok ? ['again', true, lines(again.warnings)] : ['again', false, lines(again.issues)],
  )

  // The source of a fragment: the arrangement its `ref` names, of this work.
  const first = work.arrangements[0]?.id
  const source = (q) => {
    if (q.song !== work.id) return undefined
    const id = q.arrangement ?? first
    return id === undefined ? undefined : m.arrangement(work, id)
  }

  for (const a of work.arrangements) {
    const doc = m.arrangement(work, a.id)
    if (!doc) {
      out.push(['arrangement', a.id, 'none'])
      continue
    }
    const t = attempt(() => m.songTimeline(doc))
    if (t === THROW) {
      out.push(['arrangement', a.id, 'no timeline'])
      continue
    }
    const keys = doc.track.family === 'keyboard' && doc.notation === 'notes'
    const known =
      doc.notation === 'chart' || doc.track.family === 'fretted' || doc.track.family === 'keyboard'
    const music = (d, t) => attempt(() => (keys ? m.keyboardMusic(d, t) : m.toMusic(d, t)))
    if (known) out.push(['music', a.id, music(doc, t)])
    if (doc.notation === 'chart') out.push(['chart bars', m.chartBars(t)])
    const ref = { song: work.id, arrangement: a.id, rev: m.skeletonRev(doc) }
    const n = t.bars.length
    const spot = (x) => attempt(() => m.spotAt(t, x))
    for (const [x, z] of picks(n)) {
      const from = spot(x)
      const to = spot(z)
      if (from === THROW || to === THROW || !from || !to) {
        out.push(['span', x, z, THROW])
        continue
      }
      const span = { from, to }
      out.push(['span', x, z, span])
      const piece = attempt(() => m.slice(doc, span, ref))
      out.push(['slice', piece === THROW ? THROW : print(piece)])
      const bare = attempt(() => m.slice(doc, span))
      out.push(['bare slice', bare === THROW ? THROW : print(bare)])
      if (piece !== THROW) {
        out.push(['origin', nullish(m.spanOfOrigin(piece, source))])
        const pt = attempt(() => m.songTimeline(piece))
        // Long pieces repeat what the short ones show: their bars and notes are left out (size).
        if (pt !== THROW && pt.bars.length <= PIECE_BARS) {
          const places = pt.bars.map((b) => nullish(m.originOf(piece, b.start, source, pt)))
          out.push(['places', places])
          if (known) out.push(['piece music', music(piece, pt)])
        }
        out.push(['repeat origin', nullish(m.spanOfOrigin(m.repeatSong(piece, 2), source))])
      }
      const y = Math.floor((x + z) / 2)
      const glued = attempt(() => {
        const sy = m.spotAt(t, y)
        if (!sy) throw new Error('no spot')
        return m.concat(m.slice(doc, { from, to: sy }), m.slice(doc, { from: sy, to }))
      })
      out.push([
        'glued',
        glued === THROW ? THROW : glued.ok ? print(glued.value) : ['error', glued.code],
      ])
    }
    const all = m.concatAll(doc, m.repeatSong(doc, 2), m.emptySong(doc))
    out.push(['concat all', all.ok ? print(all.value) : ['error', all.code]])
  }

  // Mix: from the first arrangement, every section from each other one; and the first only.
  const lead = first === undefined ? undefined : m.arrangement(work, first)
  if (lead)
    for (const other of work.arrangements.slice(1)) {
      const all = lead.sections.map((s) => [s.id, other.id])
      for (const by of [all, all.slice(0, 1)]) {
        const r = m.mix(work, first, by)
        out.push(
          r.ok
            ? ['mix', other.id, print(r.value), nullish(m.spanOfOrigin(r.value, source))]
            : ['mix', other.id, ['error', r.code, nullish(r.at)]],
        )
      }
    }
  return out
}

function files(args) {
  const out = []
  for (const a of args) {
    if (statSync(a).isDirectory())
      out.push(
        ...readdirSync(a)
          .filter((f) => f.endsWith('.muss'))
          .sort()
          .map((f) => join(a, f)),
      )
    else out.push(a)
  }
  return out
}

for (const path of files(process.argv.slice(2))) {
  const text = readFileSync(path, 'utf8')
  let out
  try {
    out = probe(text)
  } catch (e) {
    process.stderr.write(`${path}: ${e?.stack ?? e}\n`)
    out = ['CRASH']
  }
  process.stdout.write(JSON.stringify({ file: path, out }) + '\n')
}
