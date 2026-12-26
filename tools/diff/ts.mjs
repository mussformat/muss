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

/** Every bar's attributes after the bar before it (or the section start), after nothing, and the
 * way back (a bar's after the next one's: a strum or a swing may not be unset). */
function barAttributes(doc, section) {
  const ctx = m.barContexts(doc, section)
  const start = m.sectionStart(doc, section)
  return ctx.map((c, i) => [
    nullish(m.barAttributes(i === 0 ? start : ctx[i - 1], c)),
    nullish(m.barAttributes(undefined, c)),
    i + 1 < ctx.length ? nullish(m.barAttributes(ctx[i + 1], c)) : null,
  ])
}

/** A deterministic sequence of numbers in [0, n): a linear congruential generator. */
function lcg(seed) {
  let x = seed >>> 0
  return (n) => {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0
    return x % n
  }
}

/** What does not depend on a file: the helpers of the API over ranges of their arguments. */
function api() {
  const out = []
  const grids = [
    [0, 0],
    [0, 960],
    [480, 960],
    [320, 960],
    [100, 960],
    [0, 3840],
    [1440, 1920],
    [0, 1440],
  ]
  for (const [at, unit] of grids) {
    const row = []
    for (let len = 0; len <= 7680; len += 4) row.push(nullish(m.spellTicks(len, { at, unit })))
    out.push(['spell ticks', at, unit, row])
  }
  out.push([
    'spell ticks edges',
    [
      [-1, 0, 0],
      [960, -1, 0],
      [960, 0, -1],
      [m.SPELL_LIMIT + 8, 0, 0],
      [m.SPELL_LIMIT + 60, 0, 0],
      [m.SPELL_LIMIT * 2, 0, m.SPELL_LIMIT],
      [8, 0, 0],
      [4, 0, 0],
    ].map(([len, at, unit]) => nullish(m.spellTicks(len, { at, unit }))),
  ])
  const spell = []
  for (const value of [...Array.from({ length: 71 }, (_, v) => v), 128, 256, 3840])
    for (let dots = 0; dots <= 3; dots++)
      for (const tuplet of [undefined, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
        spell.push(
          nullish(m.spellingTicks(tuplet === undefined ? { value, dots } : { value, dots, tuplet })),
        )
  out.push(['spelling ticks', spell])
  out.push(['tuplet time', Array.from({ length: 13 }, (_, n) => nullish(m.tupletTime(n)))])
  const r = lcg(7)
  const pool = [...m.ALLOWED_DURATIONS, 100, 7, 1000]
  const runs = []
  for (let i = 0; i < 3000; i++) {
    const durs = Array.from({ length: 1 + r(9) }, () => pool[r(pool.length)])
    // Runs of one tuplet are what the rule is about: repeat a duration now and then.
    if (r(2) === 0) durs.push(...Array.from({ length: r(6) }, () => durs[0]))
    runs.push([durs, nullish(m.checkTupletRuns(durs))])
  }
  out.push(['tuplet runs', runs])
  const keys = []
  for (let sharps = -9; sharps <= 9; sharps++)
    for (const minor of [false, true]) {
      const k = m.keyFromSignature(sharps, minor)
      keys.push([sharps, minor, nullish(k), k ? [m.printKey(k), m.keySignature(k)] : null])
    }
  out.push(['key from signature', keys])
  const words = ['C4', 'F#3', 'Bb-1', 'B##9', 'Cbb0', 'H4', 'c4', 'C10', 'C-10', 'E', '', 'C#-1']
  out.push(['parse pitch', words.map((w) => nullish(m.parsePitch(w)))])
  const keyWords = ['A minor', 'F# major', 'Bb major', 'A  minor', 'a minor', 'A', 'Cb major', 'E#\tminor']
  out.push(['parse key', keyWords.map((w) => nullish(m.parseKey(w)))])
  out.push(['numerals', numerals()])
  out.push(['instruments', m.instruments()])
  const ids = [...m.instruments().map((i) => i.id), 'piano', 'guitar-6']
  out.push([
    'instrument',
    ids.map((id) => {
      const i = m.instrument(id)
      return i
        ? [id, nullish(m.tuningOf(i)), nullish(m.midiRange(i)), nullish(m.keyboardRange(id))]
        : [id, null, null, nullish(m.keyboardRange(id))]
    }),
  ])
  return out
}

/** Every accidental, numeral and suffix, good and bad; the chord of the good ones in every key. */
function numerals() {
  const all = []
  const suffixes = [...m.CHORD_TYPES.map((r) => r.symbol), '°', 'o', '°7', 'o7', 'ø', 'ø7', '+', 'x', ' 7', '𝄪7', 'i', 'V']
  for (const sign of ['', 'b', '♭', '#', '♯', 'bb', ' '])
    for (const roman of ['I', 'ii', 'III', 'iv', 'V', 'vi', 'VII', 'vii', 'Vi', 'vI', 'IIII', 'X', ''])
      for (const suffix of suffixes) {
        const text = sign + roman + suffix
        const r = m.parseNumeral(text)
        const chords = []
        if (r.ok)
          for (const step of 'ABCDEFG')
            for (const mode of [' major', ' minor', 'b major', 'b minor', '# major', '# minor']) {
              const key = m.parseKey(step + mode)
              const degree = m.rootToId(m.scaleDegree(key, r.value.degree))
              chords.push([degree, m.chordToId(m.chordOfNumeral(key, r.value))])
            }
        all.push([text, r.ok ? r.value : r.error, r.ok ? m.printNumeral(r.value) : null, chords])
      }
  return all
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

  const leadDoc = first === undefined ? undefined : m.arrangement(work, first)
  const leadTimeline = leadDoc ? attempt(() => m.songTimeline(leadDoc)) : THROW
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
    out.push(['atoms', a.id, attempt(() => m.atomMusic(doc, t))])
    // With the timeline of the first arrangement: the bars this one does not have are left out.
    if (leadTimeline !== THROW) out.push(['stale atoms', a.id, attempt(() => m.atomMusic(doc, leadTimeline))])
    // The song cut short read with its own timeline: the played bars it lost are left out.
    const cut =
      doc.sections.length > 1
        ? { ...doc, sections: doc.sections.slice(0, -1) }
        : { ...doc, sections: doc.sections.map((s) => ({ ...s, bars: s.bars.slice(0, 1) })) }
    out.push(['cut atoms', a.id, attempt(() => m.atomMusic(cut, t))])
    out.push(['bar attributes', a.id, doc.sections.map((s) => barAttributes(doc, s))])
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

const args = process.argv.slice(2)
if (args.includes('@api')) process.stdout.write(JSON.stringify({ file: '@api', out: api() }) + '\n')
for (const path of files(args.filter((a) => a !== '@api'))) {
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
