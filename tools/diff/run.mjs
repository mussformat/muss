// The differential harness: runs the TypeScript reader (`ts.mjs`) and the Rust reader
// (`examples/diff.rs`) on the same inputs and compares what they print, file by file.
//
//   node tools/diff/run.mjs [--corpus] [--mutants N] [--seed S] [--batch B] [--jobs J]
//                           [--out DIR] [--rust BIN] [--show K]
//
// --corpus      every `.muss` of corpus/ and samples/
// --mutants N   N mutants of seed S (default 1), in batches of B files (default 500), J at a time
// --out DIR     where a differing input is saved, with both outputs (default tools/diff/out)
// --rust BIN    the Rust side (default rust/target/release/examples/diff)
// --show K      the number of differing files described (default 5)
//
// Exit status 1 when any file differs.
import { spawn } from 'node:child_process'
import { isDeepStrictEqual } from 'node:util'
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
  copyFileSync,
} from 'node:fs'
import { availableParallelism, tmpdir } from 'node:os'
import { basename, isAbsolute, join, relative, sep } from 'node:path'
import { mutant, ROOT, seedFiles } from './mutate.mjs'

const argv = process.argv.slice(2)
const flag = (name) => argv.includes(name)
const opt = (name, fallback) => {
  const k = argv.indexOf(name)
  return k < 0 ? fallback : argv[k + 1]
}
const mutants = Number(opt('--mutants', 0))
const seed = Number(opt('--seed', 1))
const batch = Number(opt('--batch', 500))
const jobs = Number(opt('--jobs', Math.max(1, Math.floor(availableParallelism() / 2))))
const outDir = opt('--out', join(ROOT, 'tools/diff/out'))
const rustBin = opt('--rust', join(ROOT, 'rust/target/release/examples/diff'))
const show = Number(opt('--show', 5))
const TS = join(ROOT, 'tools/diff/ts.mjs')
/** Not a file: both sides answer what does not depend on one (the helpers of the API). */
const API = '@api'

/** Runs a side on the files; its JSON lines by file. */
function side(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'] })
    const chunks = []
    let err = ''
    child.stdout.on('data', (c) => chunks.push(c))
    child.stderr.on('data', (c) => (err += c))
    child.on('error', reject)
    child.on('close', (code) => {
      if (code !== 0) return reject(new Error(`${command} exited ${code}\n${err.slice(0, 2000)}`))
      const byFile = new Map()
      for (const l of Buffer.concat(chunks).toString('utf8').split('\n'))
        if (l !== '') {
          const r = JSON.parse(l)
          byFile.set(r.file, r.out)
        }
      resolve(byFile)
    })
  })
}

/** The first entry where the outputs part, both sides of it. */
function firstDifference(a, b) {
  for (let i = 0; i < Math.max(a.length, b.length); i++)
    if (!isDeepStrictEqual(a[i], b[i])) return { entry: i, ts: a[i], rust: b[i] }
  return undefined
}

const clip = (x) => {
  const s = JSON.stringify(x) ?? 'undefined'
  return s.length > 600 ? `${s.slice(0, 600)}…` : s
}

let files = 0
/** Whether the `@api` entry was compared (it is not a file). */
let apiCompared = false
const differing = []

/**
 * The name a differing input is saved under: its path from the repository root with `/` → `__`
 * (corpus cases of different directories share names), or its own name outside the repository
 * (a mutant's name is unique).
 */
function savedName(p) {
  const rel = relative(ROOT, p)
  return rel.startsWith('..') || isAbsolute(rel) ? basename(p) : rel.split(sep).join('__')
}

async function compare(paths, label) {
  const [ts, rust] = await Promise.all([
    side(process.execPath, [TS, ...paths]),
    side(rustBin, paths),
  ])
  for (const p of paths) {
    if (p === API) apiCompared = true
    else files++
    const a = ts.get(p)
    const b = rust.get(p)
    if (a !== undefined && b !== undefined && isDeepStrictEqual(a, b)) continue
    const d = firstDifference(a ?? ['MISSING'], b ?? ['MISSING'])
    const name = p === API ? 'api' : `${label}-${savedName(p)}`
    mkdirSync(outDir, { recursive: true })
    if (p !== API) copyFileSync(p, join(outDir, name))
    writeFileSync(join(outDir, `${name}.ts.json`), JSON.stringify(a ?? null, null, 1))
    writeFileSync(join(outDir, `${name}.rust.json`), JSON.stringify(b ?? null, null, 1))
    differing.push({ name, path: join(outDir, name), d })
  }
}

/** Runs tasks `jobs` at a time. */
async function pool(tasks) {
  let next = 0
  const worker = async () => {
    while (next < tasks.length) await tasks[next++]()
  }
  await Promise.all(Array.from({ length: Math.min(jobs, tasks.length) }, worker))
}

function corpusFiles() {
  const out = []
  const walk = (dir) => {
    for (const f of readdirSync(dir).sort()) {
      const p = join(dir, f)
      if (statSync(p).isDirectory()) walk(p)
      else if (f.endsWith('.muss')) out.push(p)
    }
  }
  walk(join(ROOT, 'corpus'))
  walk(join(ROOT, 'samples'))
  return out
}

const started = Date.now()
const tasks = [() => compare([API], 'api')]
if (flag('--corpus')) {
  const all = corpusFiles()
  for (let k = 0; k < all.length; k += batch) {
    const paths = all.slice(k, k + batch)
    tasks.push(() => compare(paths, 'corpus'))
  }
}
const scratch = mkdtempSync(join(tmpdir(), 'muss-diff-'))
if (mutants > 0) {
  const seeds = seedFiles()
  for (let k = 0; k < mutants; k += batch) {
    const from = k
    const to = Math.min(mutants, k + batch)
    tasks.push(async () => {
      const dir = join(scratch, `b${from}`)
      mkdirSync(dir)
      const paths = []
      for (let i = from; i < to; i++) {
        const p = join(dir, `s${seed}-m${String(i).padStart(7, '0')}.muss`)
        writeFileSync(p, mutant(seeds, seed, i))
        paths.push(p)
      }
      await compare(paths, 'mutant')
      rmSync(dir, { recursive: true, force: true })
    })
  }
}
try {
  await pool(tasks)
} finally {
  rmSync(scratch, { recursive: true, force: true })
}

const seconds = ((Date.now() - started) / 1000).toFixed(1)
const apiDiffers = differing.some(({ name }) => name === 'api')
console.log(
  `${files} files compared in ${seconds} s, ${differing.length - (apiDiffers ? 1 : 0)} differ; ` +
    `the API probes (@api) ${apiCompared ? (apiDiffers ? 'differ' : 'agree') : 'were not compared'}`,
)
if (differing.length > 0) {
  // What part they first differ in: the first word of the entry.
  const kinds = new Map()
  for (const { d } of differing) {
    const kind = Array.isArray(d.ts) ? d.ts[0] : Array.isArray(d.rust) ? d.rust[0] : '?'
    kinds.set(kind, (kinds.get(kind) ?? 0) + 1)
  }
  console.log(`first different entry: ${[...kinds].map(([k, n]) => `${k} ×${n}`).join(', ')}`)
}
for (const { path, d } of differing.slice(0, show)) {
  console.log(`--- ${path} (entry ${d.entry})`)
  console.log(`  ts:   ${clip(d.ts)}`)
  console.log(`  rust: ${clip(d.rust)}`)
}
if (differing.length > 0) {
  console.log(`The inputs and both outputs are saved in ${outDir}.`)
  process.exit(1)
}
