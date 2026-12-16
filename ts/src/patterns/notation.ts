import type { Stroke, StringTarget } from '../fretted/stroke'
import type { Music } from '../music/music'
import { note, par, rest, seq } from '../music/music'
import type { Meter } from '../time/meter'
import { COMMON_TIME } from '../time/meter'
import type { Ticks } from '../time/ticks'
import { WHOLE } from '../time/ticks'
import { alignedUnit, handDirection, pendulumUnit } from './pendulum'

/**
 * The right-hand micro-notation: a bar is divided EQUALLY between its
 * steps, as in the Tidal mini-notation, so durations are never written — `D-DU-UDU` is eight eighths
 * in 4/4, `>DDDD` four quarters.
 *
 *     pattern = bar { "|" bar }
 *     bar     = step { step }
 *     step    = [ ">" ] ( atom | group )            ">" — accent
 *     group   = "[" layer { "," layer } "]"         "," — layers sound together; a layer divides the step
 *     layer   = step { step }
 *     atom    = strum [ ":" n ] | "x" [ ":" n ] | pick | "-" | "."
 *     strum   = "D" | "U" | "d" | "u"               lower case — ghost strokes
 *     pick    = "p" [ "'" ] | "i" | "m" | "a" | n   p' — alternate bass; a = 1 (highest), m = 2, i = 3
 *     n       = "1" … "9"                           whitespace is insignificant
 *
 * `x` is a muted hit, its direction from the pendulum; `-` is a miss (the hand passes the strings) in
 * a bar with strums, a rest in a picking bar; `.` damps the strings. Errors are data: a code, the
 * offset and length in the input, a hint — words are the app's job.
 */

export type Atom =
  | {
      readonly kind: 'strum'
      readonly dir: 'down' | 'up'
      readonly ghost: boolean
      readonly strings?: number
    }
  | { readonly kind: 'mute'; readonly strings?: number }
  | { readonly kind: 'pick'; readonly target: StringTarget }
  | { readonly kind: 'gap' }
  | { readonly kind: 'damp' }

export interface Step {
  readonly accent: boolean
  readonly body: Atom | { readonly kind: 'group'; readonly layers: readonly (readonly Step[])[] }
  /** Where the step is in the input. */
  readonly offset: number
  readonly length: number
}

/** The grid of one bar: where it starts, its steps, and the pendulum unit (none — a picking bar or against it). */
export interface BarGrid {
  readonly start: Ticks
  readonly steps: number
  readonly cell: Ticks
  readonly pendulum?: Ticks
}

/** A warning, not an error: the pattern reads, but the hand would have to break its swing. */
export interface PatternIssue {
  readonly code: 'against-pendulum'
  readonly offset: number
  readonly length: number
  readonly expected: 'down' | 'up'
}

export interface Pattern {
  readonly syntax: readonly (readonly Step[])[]
  readonly music: Music<Stroke>
  readonly meter: Meter
  readonly bars: readonly BarGrid[]
  readonly issues: readonly PatternIssue[]
  readonly ticks: Ticks
}

export type PatternErrorCode =
  | 'empty'
  | 'unknown-symbol'
  | 'unclosed-group'
  | 'stray-close'
  | 'empty-group'
  | 'empty-bar'
  | 'dangling-accent'
  | 'bad-count'
  | 'uneven-bar'
  | 'uneven-group'
  | 'bar-in-group'
  | 'bad-meter'

export interface PatternError {
  readonly code: PatternErrorCode
  readonly offset: number
  readonly length: number
  /** A symbol that would have read (`V` → `D`). */
  readonly hint?: string
}

export type PatternResult =
  | { readonly ok: true; readonly value: Pattern }
  | { readonly ok: false; readonly error: PatternError }

/** Loudness by symbol; an accent adds 0.2 up to 1. The numbers of the strum patterns. */
export const VELOCITY = {
  strum: 0.8,
  ghost: 0.45,
  mute: 0.7,
  bass: 0.9,
  treble: 0.7,
  accent: 0.2,
} as const

/** Frequent slips and what was probably meant. */
const HINTS: Readonly<Record<string, string>> = {
  V: 'D',
  v: 'D',
  '↓': 'D',
  '↑': 'U',
  '^': 'U',
  X: 'x',
  P: 'p',
  I: 'i',
  M: 'm',
  A: 'a',
  T: 'p',
  '~': '-',
  _: '-',
  '0': '-',
}

class Fail extends Error {
  readonly error: PatternError
  constructor(error: PatternError) {
    super(error.code)
    this.error = error
  }
}

export function parsePattern(text: string, meter: Meter = COMMON_TIME): PatternResult {
  try {
    if (
      !Number.isInteger(meter.num) ||
      !Number.isInteger(meter.den) ||
      meter.num < 1 ||
      meter.den < 1
    )
      throw new Fail({ code: 'bad-meter', offset: 0, length: 0 })
    const barTicks = (meter.num * WHOLE) / meter.den
    if (!Number.isInteger(barTicks)) throw new Fail({ code: 'bad-meter', offset: 0, length: 0 })
    if (/^[ \t]*$/.test(text)) throw new Fail({ code: 'empty', offset: 0, length: 0 })
    const syntax = new Parser(text).pattern()
    return { ok: true, value: build(syntax, meter, barTicks) }
  } catch (e) {
    if (e instanceof Fail) return { ok: false, error: e.error }
    throw e
  }
}

class Parser {
  private at = 0
  private readonly text: string
  constructor(text: string) {
    this.text = text
  }

  pattern(): Step[][] {
    const bars: Step[][] = []
    for (;;) {
      const start = this.peekAt()
      const bar = this.steps('bar')
      if (bar.length === 0) throw new Fail({ code: 'empty-bar', offset: start, length: 1 })
      bars.push(bar)
      this.skip()
      if (this.at >= this.text.length) return bars
      // `steps` stops at a bar line only here.
      this.at++
    }
  }

  private peekAt(): number {
    this.skip()
    return this.at
  }

  private skip(): void {
    while (this.at < this.text.length && /[ \t]/.test(this.text[this.at]!)) this.at++
  }

  private steps(context: 'bar' | 'group'): Step[] {
    const steps: Step[] = []
    for (;;) {
      this.skip()
      const c = this.text[this.at]
      if (c === undefined || c === '|') return steps
      if (c === ']' || c === ',') {
        if (context === 'group') return steps
        if (c === ']') throw new Fail({ code: 'stray-close', offset: this.at, length: 1 })
        throw new Fail({ code: 'unknown-symbol', offset: this.at, length: 1 })
      }
      steps.push(this.step())
    }
  }

  private step(): Step {
    const offset = this.at
    let accent = false
    if (this.text[this.at] === '>') {
      accent = true
      this.at++
      this.skip()
      const c = this.text[this.at]
      if (c === undefined || c === '|' || c === ']' || c === ',' || c === '>')
        throw new Fail({ code: 'dangling-accent', offset, length: 1 })
    }
    const body = this.text[this.at] === '[' ? this.group() : this.atom()
    return { accent, body, offset, length: this.at - offset }
  }

  private group(): Step['body'] {
    const open = this.at
    this.at++
    const layers: Step[][] = []
    for (;;) {
      const layer = this.steps('group')
      const c = this.text[this.at]
      if (c === undefined) throw new Fail({ code: 'unclosed-group', offset: open, length: 1 })
      if (c === '|') throw new Fail({ code: 'bar-in-group', offset: this.at, length: 1 })
      if (layer.length === 0)
        throw new Fail({ code: 'empty-group', offset: open, length: this.at - open + 1 })
      layers.push(layer)
      this.at++
      if (c === ']') return { kind: 'group', layers }
    }
  }

  private atom(): Atom {
    const at = this.at
    const c = this.text[at]!
    this.at++
    switch (c) {
      case 'D':
      case 'U':
      case 'd':
      case 'u': {
        const strings = this.count()
        return {
          kind: 'strum',
          dir: c === 'D' || c === 'd' ? 'down' : 'up',
          ghost: c === 'd' || c === 'u',
          ...(strings === undefined ? {} : { strings }),
        }
      }
      case 'x': {
        const strings = this.count()
        return { kind: 'mute', ...(strings === undefined ? {} : { strings }) }
      }
      case 'p':
        if (this.text[this.at] === "'") {
          this.at++
          return { kind: 'pick', target: { role: 'alt-bass' } }
        }
        return { kind: 'pick', target: { role: 'bass' } }
      case 'a':
      case 'm':
      case 'i':
        return { kind: 'pick', target: { role: 'treble', rank: c === 'a' ? 1 : c === 'm' ? 2 : 3 } }
      case '-':
        return { kind: 'gap' }
      case '.':
        return { kind: 'damp' }
    }
    if (c >= '1' && c <= '9') return { kind: 'pick', target: { role: 'treble', rank: Number(c) } }
    const hint = HINTS[c]
    throw new Fail({
      code: 'unknown-symbol',
      offset: at,
      length: c.length,
      ...(hint ? { hint } : {}),
    })
  }

  /** `:n` after a strum or `x`: how many of the thinnest strings, 1–9. */
  private count(): number | undefined {
    const back = this.at
    this.skip()
    if (this.text[this.at] !== ':') {
      this.at = back
      return undefined
    }
    const colon = this.at
    this.at++
    this.skip()
    const digit = this.text[this.at]
    if (digit === undefined || digit < '1' || digit > '9')
      throw new Fail({ code: 'bad-count', offset: colon, length: this.at - colon + 1 })
    // One digit: `D:12` is not a strum on 1 string and a pick on rank 2.
    const after = this.text[this.at + 1]
    if (after !== undefined && after >= '0' && after <= '9')
      throw new Fail({ code: 'bad-count', offset: colon, length: this.at - colon + 2 })
    this.at++
    return Number(digit)
  }
}

/** One placed atom: its tick in the bar, its length and where it came from. */
interface Placed {
  readonly atom: Atom
  readonly accent: boolean
  readonly tick: Ticks
  readonly dur: Ticks
  readonly offset: number
  readonly length: number
}

/** Lays the steps over `span` from `from`; `where` is the group being divided (none — the bar). */
function place(
  steps: readonly Step[],
  from: Ticks,
  span: Ticks,
  out: Placed[],
  where: Step | undefined,
  accented = false,
): Placed[] {
  if (span % steps.length !== 0) {
    const first = steps[0]!
    const last = steps.at(-1)!
    throw new Fail(
      where
        ? { code: 'uneven-group', offset: where.offset, length: where.length }
        : {
            code: 'uneven-bar',
            offset: first.offset,
            length: last.offset + last.length - first.offset,
          },
    )
  }
  const cell = span / steps.length
  steps.forEach((step, k) => {
    const tick = from + k * cell
    if (step.body.kind === 'group') {
      // An accent on a group accents every stroke in it (`>[DU]`).
      for (const layer of step.body.layers)
        place(layer, tick, cell, out, step, accented || step.accent)
      return
    }
    out.push({
      atom: step.body,
      accent: accented || step.accent,
      tick,
      dur: cell,
      offset: step.offset,
      length: step.length,
    })
  })
  return out
}

function build(syntax: readonly Step[][], meter: Meter, barTicks: Ticks): Pattern {
  const bars: BarGrid[] = []
  const issues: PatternIssue[] = []
  const music = syntax.map((steps, b) => {
    const start = b * barTicks
    const placed = place(steps, 0, barTicks, [], undefined)
    const hand = placed.filter((p) => p.atom.kind === 'strum' || p.atom.kind === 'mute')
    const strokes = hand.map((p) =>
      p.atom.kind === 'strum' ? { tick: p.tick, dir: p.atom.dir } : { tick: p.tick },
    )
    const pendulum = hand.length > 0 ? pendulumUnit(strokes) : undefined
    // Without a pendulum the hand still has a grid: muted hits and misses follow it.
    const unit = pendulum ?? alignedUnit(hand.map((p) => p.tick)) ?? barTicks / steps.length
    if (hand.length > 0 && pendulum === undefined) {
      for (const p of hand) {
        if (p.atom.kind !== 'strum' || p.tick % unit !== 0) continue
        const expected = handDirection(p.tick, unit)
        if (expected !== p.atom.dir)
          issues.push({ code: 'against-pendulum', offset: p.offset, length: p.length, expected })
      }
    }
    bars.push({
      start,
      steps: steps.length,
      cell: barTicks / steps.length,
      ...(pendulum === undefined ? {} : { pendulum }),
    })
    return barMusic(steps, barTicks, 0, (tick) =>
      hand.length > 0 ? handDirection(tick, unit) : undefined,
    )
  })
  return {
    syntax,
    music: music.length === 1 ? music[0]! : seq(...music),
    meter,
    bars,
    issues,
    ticks: syntax.length * barTicks,
  }
}

/** The steps of a span as `Music`: `seq` of steps, a group is `par` of its layers. */
function barMusic(
  steps: readonly Step[],
  span: Ticks,
  from: Ticks,
  hand: (tick: Ticks) => 'down' | 'up' | undefined,
  accented = false,
): Music<Stroke> {
  const cell = span / steps.length
  const parts = steps.map((step, k): Music<Stroke> => {
    const tick = from + k * cell
    if (step.body.kind === 'group') {
      const layers = step.body.layers.map((layer) =>
        barMusic(layer, cell, tick, hand, accented || step.accent),
      )
      return layers.length === 1 ? layers[0]! : par(...layers)
    }
    const stroke = strokeOf(step.body, accented || step.accent, hand(tick))
    return stroke ? note(cell, stroke) : rest(cell)
  })
  return parts.length === 1 ? parts[0]! : seq(...parts)
}

const loud = (velocity: number, accent: boolean) =>
  accent ? Math.min(1, Math.round((velocity + VELOCITY.accent) * 100) / 100) : velocity

function strokeOf(
  atom: Atom,
  accent: boolean,
  hand: 'down' | 'up' | undefined,
): Stroke | undefined {
  const strings = 'strings' in atom && atom.strings !== undefined ? { strings: atom.strings } : {}
  switch (atom.kind) {
    case 'strum':
      return {
        kind: 'strum',
        dir: atom.dir,
        velocity: loud(atom.ghost ? VELOCITY.ghost : VELOCITY.strum, accent),
        ...strings,
      }
    case 'mute':
      return {
        kind: 'mute',
        dir: hand ?? 'down',
        velocity: loud(VELOCITY.mute, accent),
        ...strings,
      }
    case 'pick':
      return {
        kind: 'pluck',
        target: atom.target,
        velocity: loud(atom.target.role === 'treble' ? VELOCITY.treble : VELOCITY.bass, accent),
      }
    case 'damp':
      return { kind: 'damp' }
    case 'gap':
      // A miss where the hand swings; a rest in a picking bar.
      return hand ? { kind: 'miss', dir: hand } : undefined
  }
}

/** The canonical text: no whitespace, `a m i` for ranks 1–3, `:n` only where written. */
export function printPattern(pattern: Pattern): string {
  return pattern.syntax.map((bar) => bar.map(printStep).join('')).join('|')
}

function printStep(step: Step): string {
  const body =
    step.body.kind === 'group'
      ? `[${step.body.layers.map((l) => l.map(printStep).join('')).join(',')}]`
      : printAtom(step.body)
  return (step.accent ? '>' : '') + body
}

function printAtom(atom: Atom): string {
  const count = 'strings' in atom && atom.strings !== undefined ? `:${atom.strings}` : ''
  switch (atom.kind) {
    case 'strum': {
      const letter = atom.dir === 'down' ? 'D' : 'U'
      return (atom.ghost ? letter.toLowerCase() : letter) + count
    }
    case 'mute':
      return `x${count}`
    case 'gap':
      return '-'
    case 'damp':
      return '.'
    case 'pick': {
      const t = atom.target
      if (t.role === 'bass') return 'p'
      if (t.role === 'alt-bass') return "p'"
      return t.rank === 1 ? 'a' : t.rank === 2 ? 'm' : t.rank === 3 ? 'i' : String(t.rank)
    }
  }
}
