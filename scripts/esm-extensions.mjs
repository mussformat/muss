// Node's ESM loader needs file extensions: add `.js` to the relative specifiers tsc leaves bare.
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'

const root = process.argv[2] ?? 'dist'
const SPEC = /(\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)(['"])(\.{1,2}\/[^'"]+)\2/g

function walk(dir) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) walk(path)
    else if (/\.(js|d\.ts)$/.test(name)) fix(path)
  }
}

function fix(file) {
  const text = readFileSync(file, 'utf8')
  const out = text.replace(SPEC, (all, lead, quote, spec) => {
    if (/\.(js|json)$/.test(spec)) return all
    const target = resolve(dirname(file), spec)
    const asDir = (() => {
      try {
        return statSync(target).isDirectory()
      } catch {
        return false
      }
    })()
    return `${lead}${quote}${spec}${asDir ? '/index.js' : '.js'}${quote}`
  })
  if (out !== text) writeFileSync(file, out)
}

walk(root)
