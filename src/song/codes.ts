import type { SongDoc } from './types'

/**
 * The closed list of song issue codes: the same list as `spec/codes.json` and the
 * corpus (a test holds all three together). `syntax` issues come from reading the text line by line
 * with recovery; `semantic` ones from `checkSong` on the model, and only when the syntax is clean.
 * Words for people live in `describe.ts` (CLI, tests), not in the parser.
 */
export const SONG_ISSUE_TABLE = {
  // the text as a whole
  'too-large': { severity: 'error', phase: 'syntax' },
  'unsupported-version': { severity: 'error', phase: 'syntax' },
  'line-too-long': { severity: 'error', phase: 'syntax' },
  'control-char': { severity: 'error', phase: 'syntax' },
  // blocks
  'block-order': { severity: 'error', phase: 'syntax' },
  'duplicate-block': { severity: 'error', phase: 'syntax' },
  'missing-block': { severity: 'error', phase: 'syntax' },
  'misspelled-block': { severity: 'error', phase: 'syntax' },
  'unknown-block': { severity: 'warning', phase: 'syntax' },
  'unexpected-line': { severity: 'error', phase: 'syntax' },
  'unexpected-text': { severity: 'error', phase: 'syntax' },
  'bar-outside-section': { severity: 'error', phase: 'syntax' },
  // meta and track
  'bad-key-line': { severity: 'error', phase: 'syntax' },
  'duplicate-key': { severity: 'error', phase: 'syntax' },
  'empty-value': { severity: 'error', phase: 'syntax' },
  'missing-meta': { severity: 'error', phase: 'syntax' },
  'unknown-meta': { severity: 'warning', phase: 'syntax' },
  'bad-id': { severity: 'error', phase: 'syntax' },
  'bad-tempo': { severity: 'error', phase: 'syntax' },
  'bad-meter': { severity: 'error', phase: 'syntax' },
  'bad-key': { severity: 'error', phase: 'syntax' },
  'bad-status': { severity: 'error', phase: 'syntax' },
  'bad-level': { severity: 'error', phase: 'syntax' },
  'bad-origin': { severity: 'error', phase: 'syntax' },
  'missing-track-key': { severity: 'error', phase: 'syntax' },
  'unknown-track-key': { severity: 'warning', phase: 'syntax' },
  'bad-pitch': { severity: 'error', phase: 'syntax' },
  'bad-tuning': { severity: 'error', phase: 'syntax' },
  'bad-capo': { severity: 'error', phase: 'syntax' },
  'bad-frets': { severity: 'error', phase: 'syntax' },
  // sections and form
  'bad-section-header': { severity: 'error', phase: 'syntax' },
  'unknown-attribute': { severity: 'warning', phase: 'syntax' },
  'misplaced-attribute': { severity: 'error', phase: 'syntax' },
  'duplicate-attribute': { severity: 'error', phase: 'syntax' },
  'unknown-role': { severity: 'warning', phase: 'syntax' },
  'bad-swing': { severity: 'error', phase: 'syntax' },
  'empty-section': { severity: 'error', phase: 'syntax' },
  'empty-form': { severity: 'error', phase: 'syntax' },
  'form-too-long': { severity: 'error', phase: 'syntax' },
  // a bar line
  'unexpected-char': { severity: 'error', phase: 'syntax' },
  'bar-separator-in-line': { severity: 'error', phase: 'syntax' },
  'after-repeat-end': { severity: 'error', phase: 'syntax' },
  'bad-repeat-count': { severity: 'error', phase: 'syntax' },
  'attribute-after-content': { severity: 'error', phase: 'syntax' },
  'bad-ending': { severity: 'error', phase: 'syntax' },
  'bad-duration': { severity: 'error', phase: 'syntax' },
  'bad-tuplet': { severity: 'error', phase: 'syntax' },
  'uneven-tuplet': { severity: 'error', phase: 'syntax' },
  'missing-duration': { severity: 'error', phase: 'syntax' },
  'unclosed-chord': { severity: 'error', phase: 'syntax' },
  'bad-chord': { severity: 'error', phase: 'syntax' },
  'chord-without-beat': { severity: 'error', phase: 'syntax' },
  'duplicate-chord': { severity: 'error', phase: 'syntax' },
  'mixed-bar': { severity: 'error', phase: 'syntax' },
  'hold-in-tab-bar': { severity: 'error', phase: 'syntax' },
  'empty-voice': { severity: 'error', phase: 'syntax' },
  'too-many-voices': { severity: 'error', phase: 'syntax' },
  'empty-bar': { severity: 'error', phase: 'syntax' },
  'uneven-slots': { severity: 'error', phase: 'syntax' },
  'bad-note': { severity: 'error', phase: 'syntax' },
  'bad-fret': { severity: 'error', phase: 'syntax' },
  'no-such-string': { severity: 'error', phase: 'syntax' },
  'string-twice': { severity: 'error', phase: 'syntax' },
  'unclosed-paren': { severity: 'error', phase: 'syntax' },
  'empty-paren': { severity: 'error', phase: 'syntax' },
  'beat-effect-in-chord-note': { severity: 'error', phase: 'syntax' },
  'note-effect-on-beat': { severity: 'error', phase: 'syntax' },
  'duplicate-effect': { severity: 'error', phase: 'syntax' },
  'bad-bend': { severity: 'error', phase: 'syntax' },
  'unclosed-effects': { severity: 'error', phase: 'syntax' },
  'empty-effects': { severity: 'error', phase: 'syntax' },
  'bad-effect': { severity: 'error', phase: 'syntax' },
  'unknown-effect': { severity: 'warning', phase: 'syntax' },
  // the music (checkSong)
  'bad-bar-length': { severity: 'error', phase: 'semantic' },
  'fret-out-of-range': { severity: 'error', phase: 'semantic' },
  'capo-out-of-range': { severity: 'error', phase: 'semantic' },
  'tie-without-origin': { severity: 'error', phase: 'semantic' },
  'nested-repeat': { severity: 'error', phase: 'semantic' },
  'unclosed-repeat': { severity: 'error', phase: 'semantic' },
  'bad-endings': { severity: 'error', phase: 'semantic' },
  'last-ending-pass': { severity: 'error', phase: 'semantic' },
  'ending-outside-repeat': { severity: 'error', phase: 'semantic' },
  'bar-between-endings': { severity: 'error', phase: 'semantic' },
  'ending-layout': { severity: 'error', phase: 'semantic' },
  'incomplete-tuplet': { severity: 'error', phase: 'semantic' },
  'duplicate-section': { severity: 'error', phase: 'semantic' },
  'unknown-section': { severity: 'error', phase: 'semantic' },
  'unused-section': { severity: 'warning', phase: 'semantic' },
  'beats-in-chart': { severity: 'error', phase: 'semantic' },
  'missing-beats': { severity: 'error', phase: 'semantic' },
  'strum-in-tab': { severity: 'error', phase: 'semantic' },
  'missing-strum': { severity: 'error', phase: 'semantic' },
  'bad-strum': { severity: 'error', phase: 'semantic' },
  'against-pendulum': { severity: 'warning', phase: 'semantic' },
  'chart-section-without-chord': { severity: 'error', phase: 'semantic' },
  'harmonic-off-node': { severity: 'warning', phase: 'semantic' },
  'brush-on-single-note': { severity: 'warning', phase: 'semantic' },
  'song-too-long': { severity: 'error', phase: 'semantic' },
  // muss 1
  'bad-header': { severity: 'error', phase: 'syntax' },
  'unsupported-feature': { severity: 'error', phase: 'syntax' },
  'misplaced-key': { severity: 'error', phase: 'syntax' },
  'missing-arrangement-key': { severity: 'error', phase: 'syntax' },
  'duplicate-arrangement': { severity: 'error', phase: 'syntax' },
  'too-many-arrangements': { severity: 'error', phase: 'syntax' },
  'too-many-tracks': { severity: 'error', phase: 'syntax' },
  'duplicate-track': { severity: 'error', phase: 'syntax' },
  'follower-form': { severity: 'error', phase: 'syntax' },
  'missing-form': { severity: 'error', phase: 'syntax' },
  'bad-notation': { severity: 'error', phase: 'syntax' },
  'bad-level-scale': { severity: 'error', phase: 'syntax' },
  'bad-review': { severity: 'error', phase: 'syntax' },
  'bad-list-value': { severity: 'error', phase: 'syntax' },
  'unknown-family': { severity: 'error', phase: 'syntax' },
  'opaque-family': { severity: 'warning', phase: 'syntax' },
  'unsupported-notation': { severity: 'error', phase: 'syntax' },
  'bad-voices': { severity: 'error', phase: 'syntax' },
  'missing-voice-label': { severity: 'error', phase: 'syntax' },
  'unexpected-voice-label': { severity: 'error', phase: 'syntax' },
  'unknown-voice': { severity: 'error', phase: 'syntax' },
  'duplicate-voice-label': { severity: 'error', phase: 'syntax' },
  'misplaced-voice-label': { severity: 'error', phase: 'syntax' },
  'bad-hash': { severity: 'error', phase: 'syntax' },
  'unsupported-hash': { severity: 'error', phase: 'syntax' },
  'unsupported-signature': { severity: 'warning', phase: 'syntax' },
  'bad-extension-data': { severity: 'error', phase: 'syntax' },
  'extension-hash-mismatch': { severity: 'error', phase: 'syntax' },
  'unknown-track': { severity: 'error', phase: 'syntax' },
  'unused-track': { severity: 'warning', phase: 'semantic' },
  'bad-follows': { severity: 'error', phase: 'syntax' },
  'skeleton-sections': { severity: 'error', phase: 'semantic' },
  'skeleton-bars': { severity: 'error', phase: 'semantic' },
  'skeleton-frame': { severity: 'error', phase: 'semantic' },
  'inherit-mismatch': { severity: 'error', phase: 'semantic' },
  'level-above-scale': { severity: 'error', phase: 'semantic' },
  'hash-mismatch': { severity: 'error', phase: 'semantic' },
  'pitch-out-of-range': { severity: 'error', phase: 'syntax' },
  'pitch-twice': { severity: 'error', phase: 'syntax' },
  'bad-finger': { severity: 'error', phase: 'syntax' },
  'missing-lyrics-key': { severity: 'error', phase: 'syntax' },
  'bad-lang': { severity: 'error', phase: 'syntax' },
  'duplicate-lyrics': { severity: 'error', phase: 'syntax' },
  'too-many-lyrics': { severity: 'error', phase: 'syntax' },
  'bad-lyrics-of': { severity: 'error', phase: 'syntax' },
  'lyric-outside-bar': { severity: 'error', phase: 'syntax' },
  'unknown-lyrics': { severity: 'error', phase: 'syntax' },
  'bad-lyric-tag': { severity: 'error', phase: 'syntax' },
  'bad-lyric-token': { severity: 'error', phase: 'syntax' },
  'duplicate-lyric-line': { severity: 'error', phase: 'syntax' },
  'misplaced-header': { severity: 'error', phase: 'syntax' },
  'content-after-end': { severity: 'error', phase: 'syntax' },
  'not-nfc': { severity: 'warning', phase: 'syntax' },
} as const

export type SongIssueCode = keyof typeof SONG_ISSUE_TABLE
export type SongSeverity = 'error' | 'warning'

/** Every code, in table order. */
export const SONG_ISSUE_CODES: readonly SongIssueCode[] = Object.keys(
  SONG_ISSUE_TABLE,
) as SongIssueCode[]

/** Values only — numbers, codes, identifiers; never prose and never text with blanks. */
export type SongIssueArgs = Readonly<Record<string, string | number>>

/**
 * A diagnostic as data. `line` and `col` count from 1; `col` and `length` count Unicode code points
 * (a TAB is one column), so every implementation reports the same place.
 */
export interface SongIssue {
  readonly severity: SongSeverity
  readonly code: SongIssueCode
  readonly line: number
  readonly col: number
  /** ≥ 1. */
  readonly length: number
  readonly args?: SongIssueArgs
  /** What the author probably meant: `h`, `:8`, `4/4`. */
  readonly hint?: string
}

export type SongResult =
  | { readonly ok: true; readonly doc: SongDoc; readonly warnings: readonly SongIssue[] }
  | { readonly ok: false; readonly issues: readonly SongIssue[] }

export function severityOf(code: SongIssueCode): SongSeverity {
  return SONG_ISSUE_TABLE[code].severity
}

/** `k=v k=v`, keys sorted: the arguments as the corpus writes them. */
export function argsText(args: SongIssueArgs | undefined): string {
  return Object.keys(args ?? {})
    .sort()
    .map((k) => `${k}=${args![k]}`)
    .join(' ')
}

/**
 * Strings in code point order, as UTF-8 bytes compare — not UTF-16 units: a reader in any language sorts
 * the same way.
 */
export function byCodePoint(a: string, b: string): number {
  const x = [...a]
  const y = [...b]
  for (let k = 0; k < Math.min(x.length, y.length); k++) {
    const d = x[k]!.codePointAt(0)! - y[k]!.codePointAt(0)!
    if (d !== 0) return d < 0 ? -1 : 1
  }
  return x.length - y.length < 0 ? -1 : x.length > y.length ? 1 : 0
}
const order = byCodePoint

/** Sort order of every issue list: line, column, code, then the arguments (a total order). */
export function compareIssues(a: SongIssue, b: SongIssue): number {
  return (
    a.line - b.line ||
    a.col - b.col ||
    order(a.code, b.code) ||
    order(argsText(a.args), argsText(b.args))
  )
}
