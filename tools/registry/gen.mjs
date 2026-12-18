// Writes the tables of the non-normative registries of `spec/` into the readers, and copies the
// JSON files into the Rust crate (a published crate carries only what is under its directory):
//
//   spec/instruments.json → rust/mussformat/src/instruments_table.rs, ts/src/instruments-table.ts
//   spec/gm-drums.json    → rust/mussformat/src/midi/gm_drums_table.rs
//   spec/{instruments.json, instruments.schema.json, gm-drums.json} → rust/mussformat/spec/
//
//   node tools/registry/gen.mjs            write them
//   node tools/registry/gen.mjs --check    exit 1 when one differs from what would be written
//
// The tests of both readers also hold the tables equal to the JSON.
import { readFileSync, writeFileSync, existsSync, mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '../..')
const at = (p) => resolve(root, p)
const json = (p) => JSON.parse(readFileSync(at(p), 'utf8'))

const PITCH = /^([A-G])(##|#|bb|b)?(-?[0-9])$/
const ALTERS = { '##': 2, '#': 1, '': 0, b: -1, bb: -2 }
const RUST_ALTERS = { 2: 'DoubleSharp', 1: 'Sharp', 0: 'Natural', '-1': 'Flat', '-2': 'DoubleFlat' }

function pitch(text) {
  const m = PITCH.exec(text)
  if (!m) throw new Error(`not a pitch: ${text}`)
  return { step: m[1], alter: ALTERS[m[2] ?? ''], octave: Number(m[3]) }
}
const rustPitch = (p) =>
  `Pitch { step: Step::${p.step}, alter: Alter::${RUST_ALTERS[p.alter]}, octave: ${p.octave} }`
const tsPitch = (p) => `{ step: '${p.step}', alter: ${p.alter}, octave: ${p.octave} }`
const str = (s) => JSON.stringify(s)
const tsStr = (s) => `'${s.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`

const instruments = json('spec/instruments.json').instruments
const drums = json('spec/gm-drums.json').drums

function rustInstruments() {
  const out = [
    '// The table of `spec/instruments.json`, written by `tools/registry/gen.mjs` (a test holds the two',
    '// equal: `instruments_json_is_the_table`). Do not edit by hand.',
    '',
    '/// Every instrument of the registry, in the order of `spec/instruments.json`.',
    'static INSTRUMENTS: &[Instrument] = &[',
  ]
  for (const i of instruments) {
    out.push('    Instrument {')
    out.push(`        id: ${str(i.id)},`)
    out.push(`        family: ${str(i.family)},`)
    out.push(`        name: ${str(i.name)},`)
    out.push(`        strings: ${i.strings === undefined ? 'None' : `Some(${i.strings})`},`)
    out.push(`        frets: ${i.frets === undefined ? 'None' : `Some(${i.frets})`},`)
    out.push('        tunings: &[')
    for (const t of i.tunings ?? []) {
      out.push('            Tuning {')
      out.push(`                id: ${str(t.id)},`)
      out.push(`                name: ${str(t.name)},`)
      out.push('                pitches: &[')
      for (const p of t.pitches.split(' ')) out.push(`                    ${rustPitch(pitch(p))},`)
      out.push('                ],')
      out.push('            },')
    }
    out.push('        ],')
    if (i.range === undefined) out.push('        range: None,')
    else {
      out.push('        range: Some([')
      for (const p of i.range) out.push(`            ${rustPitch(pitch(p))},`)
      out.push('        ]),')
    }
    out.push('    },')
  }
  out.push('];')
  return out.join('\n') + '\n'
}

function tsInstruments() {
  const out = [
    '// The table of `spec/instruments.json`, written by `tools/registry/gen.mjs` (a test holds the two',
    '// equal). Do not edit by hand.',
    "import type { Instrument } from './instruments'",
    '',
    '/** Every instrument of the registry, in the order of `spec/instruments.json`. */',
    'export const INSTRUMENT_TABLE: readonly Instrument[] = [',
  ]
  for (const i of instruments) {
    out.push('  {')
    out.push(`    id: ${tsStr(i.id)},`)
    out.push(`    family: ${tsStr(i.family)},`)
    out.push(`    name: ${tsStr(i.name)},`)
    if (i.strings !== undefined) out.push(`    strings: ${i.strings},`)
    if (i.frets !== undefined) out.push(`    frets: ${i.frets},`)
    if (i.tunings !== undefined) {
      out.push('    tunings: [')
      for (const t of i.tunings) {
        out.push('      {')
        out.push(`        id: ${tsStr(t.id)},`)
        out.push(`        name: ${tsStr(t.name)},`)
        out.push('        pitches: [')
        for (const p of t.pitches.split(' ')) out.push(`          ${tsPitch(pitch(p))},`)
        out.push('        ],')
        out.push('      },')
      }
      out.push('    ],')
    }
    if (i.range !== undefined) {
      out.push('    range: [')
      for (const p of i.range) out.push(`      ${tsPitch(pitch(p))},`)
      out.push('    ],')
    }
    out.push('  },')
  }
  out.push(']')
  return out.join('\n') + '\n'
}

function rustDrums() {
  const out = [
    '// The table of `spec/gm-drums.json`, written by `tools/registry/gen.mjs` (a test holds the two',
    '// equal: `gm_drums_json_is_the_table`). Do not edit by hand.',
    '',
    '/// The General MIDI percussion map, keys 35…81 in order.',
    'pub static GM_DRUMS: &[GmDrum] = &[',
  ]
  for (const d of drums)
    out.push(`    GmDrum { key: ${d.key}, atom: ${str(d.atom)}, name: ${str(d.name)} },`)
  out.push('];')
  return out.join('\n') + '\n'
}

const files = [
  ['rust/mussformat/src/instruments_table.rs', rustInstruments()],
  ['rust/mussformat/src/midi/gm_drums_table.rs', rustDrums()],
  ['ts/src/instruments-table.ts', tsInstruments()],
  ...['instruments.json', 'instruments.schema.json', 'gm-drums.json'].map((f) => [
    `rust/mussformat/spec/${f}`,
    readFileSync(at(`spec/${f}`), 'utf8'),
  ]),
]

const check = process.argv.includes('--check')
let stale = 0
for (const [path, text] of files) {
  const full = at(path)
  const now = existsSync(full) ? readFileSync(full, 'utf8') : undefined
  if (now === text) continue
  if (check) {
    process.stderr.write(`${path} is not what tools/registry/gen.mjs writes\n`)
    stale++
  } else {
    mkdirSync(dirname(full), { recursive: true })
    writeFileSync(full, text)
    process.stdout.write(`wrote ${path}\n`)
  }
}
process.exit(stale ? 1 : 0)
