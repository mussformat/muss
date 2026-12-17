// A deterministic mutator of `.muss` texts: mutant `index` of seed `seed` is always the same bytes
// (given the same corpus and samples). Half are rough (characters and tokens inserted, deleted,
// lines moved, digits changed, now and then a byte that is not UTF-8): they exercise the issues.
// Half are gentle (bars and attributes of valid works changed): most stay valid, so the algebra
// and the notes in ticks run on them.
//
//   node tools/diff/mutate.mjs --seed 1 --index 42 > m.muss     (one mutant, to reproduce)
import { readdirSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../..')

/** mulberry32: a small PRNG with a 32-bit state. */
function prng(seed) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** The state of mutant `index` of `seed`: independent of every other mutant. */
function rngFor(seed, index) {
  let h = 0x811c9dc5
  for (const n of [seed, index, 0x9e3779b9])
    for (let k = 0; k < 4; k++) h = Math.imul(h ^ ((n >>> (8 * k)) & 0xff), 0x01000193)
  return prng(h)
}

const listed = (dir, test) =>
  readdirSync(join(ROOT, dir))
    .filter(test)
    .sort()
    .map((f) => join(dir, f))

/** The seed texts: rough mutations start from any of them, gentle ones from valid works. */
export function seedFiles() {
  const valid = listed('corpus/valid', (f) => f.endsWith('.muss'))
  const invalid = readdirSync(join(ROOT, 'corpus/invalid'))
    .sort()
    .flatMap((d) => listed(`corpus/invalid/${d}`, (f) => f.endsWith('.muss')))
  const algebra = listed('corpus/algebra', (f) => f.endsWith('.muss'))
  const samples = listed('samples', (f) => f.endsWith('.muss'))
  const read = (p) => readFileSync(join(ROOT, p), 'utf8')
  return {
    rough: [...valid, ...invalid, ...algebra, ...samples].map(read),
    gentle: [...valid.filter((f) => f.endsWith('.expected.muss')), ...algebra, ...samples].map(
      read,
    ),
  }
}

const TOKENS = [
  ' ',
  '\t',
  '#',
  '|',
  ':',
  '&',
  '(',
  ')',
  '{',
  '}',
  '[',
  ']',
  '-',
  '=',
  '"',
  '\\',
  'x',
  'r',
  '0',
  '1',
  '9',
  '.',
  ',',
  'é',
  'é',
  '🎸',
  ' ',
  '\r',
  '\u0007',
  '‮',
  '﻿',
  ' ',
  '　',
  'section',
  'form',
  'end',
  'meta',
  'track',
  'lyrics',
  'arrangement',
  'signature',
  ':8',
  ':4.',
  ':8/3',
  ':16/5',
  ':08',
  '{h}',
  '{b 1.5}',
  '{x}',
  '{t}',
  '{bd}',
  '[Am]',
  '[N.C.]',
  '[C#m7/G#]',
  '|:',
  ':|',
  ':|x3',
  'ending=1',
  'ending=2',
  'meter=3/4',
  'tempo=90',
  'swing=0.6',
  'key=A-minor',
  'dyn=f',
  'hairpin=cresc',
  'rh:',
  'lh:',
  '"2 la',
  'x-acme',
  ' # c',
  '  key: v',
  'follows: ',
  'hash: sha256-00',
  'level: 3',
  'role=verse',
  'ring',
  'strum=D-DU',
  'origin=a~b@ff:v#1/0',
  '\n',
  '\n  ',
  '\n|',
  '\n#',
  'muss',
  '5.1',
  'x.2',
  '(0.1 2.2)',
  'C4',
  'F#4{f 2}',
  '{roll}',
  '{acc}',
  '{vel 96}',
  '{vel 300}',
  '{nh}',
  '{zz 1}',
  '[C♯m]',
  '[C𝄪]',
  '[C𝄪7]',
  '[　C]',
  '[Cmaj7♭5]',
  '[H7]',
  '[Am/]',
  '[]',
  '{é}',
  '{x-é}',
  '"Vé🎸rse"',
  'swing=0.600000',
  'tempo=0090',
  ':0008',
  ':8/03',
  '{b 001.500}',
  '{vel 096}',
  '{b 0.25}',
  '{br 4}',
  '{b 4.5}',
  '{f 6}',
  '{f 1 2}',
  '{x-acme 1.5 2}',
  '{h 1}',
  '{pmm}',
  '{p}',
  '(C4 C4)',
  '(B#3 C4)',
  '(1.1 1.1)',
  '(5.1){bd}',
  '(5.1 6.2){bd bd}',
  '5.1{bd}{su}',
  'x.1{x}',
  '100.1',
  '1.100',
  '1.7',
  'voices: rh lh',
  'voices: a b c d e',
  'family: keyboard',
  'family: guitar',
  'family: fretted',
  'family: x-acme',
  'family: drums',
  'family: fretet',
  'instrument: piano-88',
  'instrument: constructor',
  'level-scale: 10',
  'notation: chart',
  'notation: notes',
  'review: authored',
  'status: draft',
  'ops: import, x-a',
  'computed: pitch,tempo',
  'absent: lyrics',
  'requires: foo',
  'source-kind: midi',
  'title-ru: Т',
  'title-EN: x',
  'encoding: base64',
  '> TWFu',
  '> TQ==',
  'x-data',
  '\nx-acme\n  encoding: base64\n  > TWFu\n',
  'lyrics en\n  lang: en\n  license: CC0-1.0\n  source: own\n',
  '\narrangement b\n  track: guitar\n  follows: tab\nsection a\n| :1 0.6\n',
  'follows: tab',
  'follows: a',
  '\nsignature ed25519\n  key: k\n',
  `\nend\n  hash: sha256-${'0'.repeat(64)}\n`,
  // Names of `Object.prototype`: a reader must not find them in its own tables.
  'constructor',
  'constructor=1',
  ' constructor=x',
  '{constructor}',
  '{toString}',
  '{valueOf 1}',
  '{hasOwnProperty}',
  '{isPrototypeOf}',
  '{propertyIsEnumerable}',
  '{toLocaleString}',
  '{__proto__}',
  'hash: constructor-00',
  'hash: toString-00',
  'section constructor',
  'form constructor',
  '__proto__',
  'role=constructor',
]

const pick = (rng, xs) => xs[Math.floor(rng() * xs.length)]
const int = (rng, lo, hi) => lo + Math.floor(rng() * (hi - lo + 1))
const isDigit = (c) => c >= '0' && c <= '9'

function rough(rng, text) {
  let t = Array.from(text)
  const splitLines = () => t.join('').split('\n')
  const fromLines = (ls) => {
    t = Array.from(ls.join('\n'))
  }
  for (let n = pick(rng, [1, 1, 1, 2, 2, 3, 4]); n > 0; n--) {
    if (t.length === 0) {
      t = Array.from(pick(rng, TOKENS))
      continue
    }
    const k = Math.floor(rng() * 7)
    const p = Math.floor(rng() * (t.length + 1))
    if (k === 0) t.splice(p, int(rng, 1, 4))
    else if (k === 1 || k === 2) t.splice(p, 0, ...Array.from(pick(rng, TOKENS)))
    else if (k === 3) {
      const ls = splitLines()
      ls.splice(Math.floor(rng() * ls.length), 0, pick(rng, ls))
      fromLines(ls)
    } else if (k === 4) {
      const ls = splitLines()
      ls.splice(Math.floor(rng() * ls.length), 1)
      fromLines(ls)
    } else if (k === 5) {
      const ls = splitLines()
      const i = Math.floor(rng() * ls.length)
      const j = Math.floor(rng() * ls.length)
      ;[ls[i], ls[j]] = [ls[j], ls[i]]
      fromLines(ls)
    } else {
      const digits = t.flatMap((c, i) => (isDigit(c) ? [i] : []))
      if (digits.length > 0) t[pick(rng, digits)] = String(Math.floor(rng() * 10))
    }
  }
  let bytes = Buffer.from(t.join(''), 'utf8')
  // Now and then bytes that are not UTF-8: a stray byte, or a sequence cut short.
  if (rng() < 0.05) {
    const p = Math.floor(rng() * (bytes.length + 1))
    const junk = Buffer.from(pick(rng, [[0xff], [0xc3], [0xe2, 0x82], [0xf0, 0x9f, 0x8e], [0x80]]))
    bytes = Buffer.concat([bytes.subarray(0, p), junk, bytes.subarray(p)])
  }
  return bytes
}

const ATTRS = [
  '|:',
  'meter=3/4',
  'meter=6/8',
  'tempo=90',
  'tempo=140',
  'swing=0.6',
  'swing=0.5',
  'key=D-major',
  'key=none',
  'key=A-minor',
  'dyn=p',
  'dyn=ff',
  'hairpin=cresc',
  'hairpin=none',
  'strum=DUDU',
  'strum=D-DU-UDU|DDDD',
  'ending=1',
  'ending=2',
]

function gentle(rng, text) {
  const ls = text.split('\n')
  const barsOf = () => ls.flatMap((l, i) => (l.startsWith('|') ? [i] : []))
  let bars = barsOf()
  for (let n = pick(rng, [1, 1, 2, 3]); n > 0 && bars.length > 0; n--) {
    const i = pick(rng, bars)
    const k = Math.floor(rng() * 8)
    const l = ls[i]
    if (k === 0) {
      ls.splice(i, 0, l)
      bars = barsOf()
    } else if (k === 1 && bars.length > 1) {
      ls.splice(i, 1)
      bars = barsOf()
    } else if (k === 2) {
      if (!l.startsWith('|:')) ls[i] = `| ${pick(rng, ATTRS)}${l.slice(1)}`
    } else if (k === 3) ls[i] = l.trimEnd() + pick(rng, [' :|', ' :|x3', ' :|x2'])
    else if (k === 4) ls[i] = l.replace(' :|', '')
    else if (k === 5) {
      const j = pick(rng, bars)
      ;[ls[i], ls[j]] = [ls[j], ls[i]]
    } else if (k === 6) {
      const digits = [...l.matchAll(/\d/g)].map((m) => m.index)
      if (digits.length > 0) {
        const p = pick(rng, digits)
        ls[i] = l.slice(0, p) + String(Math.floor(rng() * 7)) + l.slice(p + 1)
      }
    } else
      ls[i] = l.includes('{t}') ? l.replace('{t}', '') : l.replace(/(\d\.\d)(?=[ \n]|$)/, '$1{t}')
  }
  const forms = ls.flatMap((l, i) => (l.startsWith('form ') ? [i] : []))
  if (forms.length > 0 && rng() < 0.3) {
    const i = pick(rng, forms)
    const ids = ls[i].split(' ').slice(1).filter(Boolean)
    if (ids.length > 0) ls[i] = ['form', ...ids, pick(rng, ids)].join(' ')
  }
  // Rename a section to a name of `Object.prototype`, everywhere it is written.
  if (rng() < 0.05) {
    const ids = ls.flatMap((l) => /^section ([a-z][a-z0-9-]*)/.exec(l)?.[1] ?? [])
    if (ids.length > 0) {
      const id = pick(rng, ids)
      const word = new RegExp(`(?<=^section |^form .*\\b)${id}\\b`, 'g')
      for (let j = 0; j < ls.length; j++) ls[j] = ls[j].replace(word, 'constructor')
    }
  }
  return Buffer.from(ls.join('\n'), 'utf8')
}

/** Mutant `index` of `seed`, as bytes. */
export function mutant(seeds, seed, index) {
  const rng = rngFor(seed, index)
  return rng() < 0.5 ? rough(rng, pick(rng, seeds.rough)) : gentle(rng, pick(rng, seeds.gentle))
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const arg = (name) => {
    const k = process.argv.indexOf(name)
    return k < 0 ? undefined : Number(process.argv[k + 1])
  }
  const seed = arg('--seed') ?? 1
  const index = arg('--index') ?? 0
  process.stdout.write(mutant(seedFiles(), seed, index))
}
