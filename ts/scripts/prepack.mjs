// The package carries the specification and the license that live at the repository root: copy them
// in before `npm pack`/`npm publish` and remove the copies after (`--clean`).
import { cpSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'

const here = resolve(import.meta.dirname, '..')
const root = resolve(here, '..')
const copies = [
  ['spec', 'spec'],
  ['LICENSE', 'LICENSE'],
]
for (const [from, to] of copies) {
  rmSync(resolve(here, to), { recursive: true, force: true })
  if (!process.argv.includes('--clean')) cpSync(resolve(root, from), resolve(here, to), { recursive: true })
}
