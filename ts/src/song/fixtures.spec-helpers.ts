import type { SongIssue } from './codes'
import { parseWork } from './parse-work'

/** Small texts for the unit specs (not a spec itself: no tests here). */

export interface SongTextParts {
  readonly kind?: 'tab' | 'chart'
  readonly meter?: string
  /** Extra meta lines (`  key: value`), appended. */
  readonly meta?: string
  readonly track?: string
  /** Section blocks; the default is one tab bar of 4/4. */
  readonly body?: string
  readonly form?: string
  readonly after?: string
}

/** Keys of `meta` lines that belong to the arrangement in `muss`. */
const ARRANGEMENT_KEYS = ['status', 'level', 'arranger', 'review', 'name']

/**
 * A one-arrangement `muss` file around `body` (sections and bars as written): `kind` is the
 * arrangement's notation, the `meta` lines of an arrangement key go to the arrangement block.
 */
export function songText(p: SongTextParts = {}): string {
  const kind = p.kind ?? 'tab'
  const lines = p.meta === undefined ? [] : p.meta.split('\n')
  const isArr = (l: string) => ARRANGEMENT_KEYS.includes(/^\s*([a-z-]+)/.exec(l)?.[1] ?? '')
  return [
    'muss 1',
    '',
    'meta',
    '  id: test-song',
    '  title: Test',
    '  composer: Example Composer',
    '  license: CC0-1.0',
    '  source: unit test',
    '  tempo: 100',
    `  meter: ${p.meter ?? '4/4'}`,
    ...lines.filter((l) => !isArr(l)),
    '',
    'track guitar',
    '  family: fretted',
    '  instrument: guitar-6-std',
    p.track ?? '  tuning: E2 A2 D3 G3 B3 E4\n  capo: 0\n  frets: 22',
    `arrangement ${kind === 'chart' ? 'chords' : 'tab'}`,
    '  track: guitar',
    ...(kind === 'chart' ? ['  notation: chart'] : []),
    ...lines.filter(isArr),
    p.body ??
      (kind === 'tab' ? 'section a\n| :4 0.6 0.5 0.4 0.3' : 'section a strum=D-DU-UDU\n| [Am] [C]'),
    '',
    `form ${p.form ?? 'a'}`,
    ...(p.after === undefined ? [] : [p.after]),
    '',
  ].join('\n')
}

/** `LINE:COL:LEN severity code k=v`, as in the corpus. */
export function issueLine(i: SongIssue): string {
  const args = Object.entries(i.args ?? {})
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([k, v]) => `${k}=${v}`)
  return [`${i.line}:${i.col}:${i.length}`, i.severity, i.code, ...args].join(' ')
}

/** Every issue (errors, or the warnings of a work that reads). */
export function issuesOf(text: string): readonly SongIssue[] {
  const r = parseWork(text)
  return r.ok ? r.warnings : r.issues
}

export function codesOf(text: string): string[] {
  return issuesOf(text).map((i) => i.code)
}

/** Codes for a section body of a tab song. */
export function barCodes(...bars: string[]): string[] {
  return codesOf(songText({ body: ['section a', ...bars].join('\n') }))
}
