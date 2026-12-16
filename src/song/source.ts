import type { SongIssue, SongIssueArgs, SongIssueCode } from './codes'
import { severityOf } from './codes'
import { codePoints } from './values'

/** A place in the text: line from 1, column and length in code points (length ≥ 1). */
export interface SourceSpan {
  readonly line: number
  readonly col: number
  readonly length: number
}

/** The span of `text.slice(start, end)` on line `line` (UTF-16 indices in, code points out). */
export function spanOf(line: number, text: string, start: number, end: number): SourceSpan {
  return {
    line,
    col: codePoints(text.slice(0, start)) + 1,
    length: Math.max(1, codePoints(text.slice(start, end))),
  }
}

export function issueAt(
  code: SongIssueCode,
  at: SourceSpan,
  args?: SongIssueArgs,
  hint?: string,
): SongIssue {
  return {
    severity: severityOf(code),
    code,
    line: at.line,
    col: at.col,
    length: at.length,
    ...(args && Object.keys(args).length > 0 ? { args } : {}),
    ...(hint === undefined ? {} : { hint }),
  }
}

/** A recoverable failure inside one line: the reader reports it and goes on with the next line. */
export class LineFail extends Error {
  readonly issue: SongIssue
  constructor(issue: SongIssue) {
    super(issue.code)
    this.issue = issue
  }
}
