import type { Chord } from '../theory/chord'
import { INTL } from '../theory/dialects'
import { parseChordExact, printChord } from '../theory/symbol'
import type { Key } from '../theory/key'
import type { Meter } from '../time/meter'
import { barTicks } from '../time/meter'
import type { Ticks } from '../time/ticks'
import type { SongIssue, SongIssueArgs, SongIssueCode } from './codes'
import { printDuration, spellingTicks, TUPLETS } from './durations'
import type { SourceSpan } from './source'
import { issueAt, LineFail, spanOf } from './source'
import type { AtomScan, FamilyIssues, RawEffect, SongFamily } from './family'
import { atomEnd } from './family'
import type { FrettedTrack } from './families/fretted'
import { FRETTED } from './families/fretted'
import type { ChordMark, Dynamic, Hairpin, SongBar, SongBeat, TabNote } from './types'
import { DYNAMICS, HAIRPINS, SONG_LIMITS } from './types'
import { parseDecimal, parseKey, parseMeter, parseWhole, printKey, printMeter } from './values'

/**
 * One bar line: read and print. A bar is self-contained — durations do not carry
 * over from the previous bar and ties are written with the fret (`5.3{t}`) — so every bar reads
 * alone and an error stops only its own line.
 *
 *     bar-line = ( "|:" | "|" ) { attr } [ voice { "&" voice } | slot { slot } ] [ ":|" [ "x" int ] ]
 *                [ " #" comment ]
 */

export interface BarReadContext<N = TabNote, T = FrettedTrack> {
  readonly line: number
  /** Meter in effect before this bar (positional rule). */
  readonly meter: Meter
  /** The family of the track and what its atoms need from the track. */
  readonly family: SongFamily<N, T>
  readonly track: T
  /** The voice labels the track declares (`voices: rh lh`); absent — voices are not labelled. */
  readonly voices?: readonly string[]
}

/** The context of a bar of a fretted track with `strings` strings. */
export function frettedContext(
  line: number,
  strings: number,
  meter: Meter,
): BarReadContext<TabNote, FrettedTrack> {
  return { line, meter, family: FRETTED, track: { strings } }
}

/** Where the parts of a bar are, for the semantic diagnostics. */
export interface BarSource {
  /** The `|` (or `|:`). */
  readonly start: SourceSpan
  readonly attrs: Readonly<Record<string, SourceSpan>>
  /** Per voice, per beat. */
  readonly beats: readonly (readonly SourceSpan[])[]
  /** The `&` before voice `v` is `voiceMarks[v - 1]`. */
  readonly voiceMarks: readonly SourceSpan[]
}

export interface ParsedBar<N = TabNote> {
  readonly bar: SongBar<N>
  readonly source: BarSource
}

/** Attributes that belong to the section line, not to a bar. */
const SECTION_ONLY: ReadonlySet<string> = new Set(['role', 'ring', 'origin'])

const isDigit = (c: string | undefined): boolean => c !== undefined && c >= '0' && c <= '9'
const isBlank = (c: string | undefined): boolean => c === ' ' || c === '\t'
const isLower = (c: string | undefined): boolean => c !== undefined && c >= 'a' && c <= 'z'
const isLetter = (c: string | undefined): boolean =>
  c !== undefined && ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'))

/** Reads one bar line; on an error pushes it to `issues` and returns `undefined`. */
export function parseBar<N, T>(
  text: string,
  ctx: BarReadContext<N, T>,
  issues: SongIssue[],
): ParsedBar<N> | undefined {
  try {
    return new BarReader(text, ctx, issues).bar()
  } catch (e) {
    if (!(e instanceof LineFail)) throw e
    issues.push(e.issue)
    return undefined
  }
}

interface PendingMark {
  readonly chord: Chord | null
  readonly at: number
}

/** A duration or a tuplet number as the grammar spells it: no leading zero (`:08` is not `:8`). */
function spelled(digits: string): number {
  return digits.length > 1 && digits.startsWith('0') ? Number.NaN : Number(digits)
}

class BarReader<N, T> {
  private i = 0
  private readonly t: string
  private readonly ctx: BarReadContext<N, T>
  private readonly issues: SongIssue[]
  private readonly io: FamilyIssues

  constructor(text: string, ctx: BarReadContext<N, T>, issues: SongIssue[]) {
    this.t = text
    this.ctx = ctx
    this.issues = issues
    this.io = {
      fail: (code, start, end, args, hint) => this.fail(code, start, end, args, hint),
      warn: (code, start, end, args, hint) => this.warn(code, start, end, args, hint),
    }
  }

  private span(start: number, end = start + 1): SourceSpan {
    return spanOf(this.ctx.line, this.t, start, end)
  }

  private fail(
    code: SongIssueCode,
    start: number,
    end = start + 1,
    args?: SongIssueArgs,
    hint?: string,
  ): never {
    throw new LineFail(issueAt(code, this.span(start, end), args, hint))
  }

  private warn(
    code: SongIssueCode,
    start: number,
    end: number,
    args?: SongIssueArgs,
    hint?: string,
  ) {
    this.issues.push(issueAt(code, this.span(start, end), args, hint))
  }

  private blanks(): void {
    while (isBlank(this.t[this.i])) this.i++
  }

  private digits(): string {
    const s = this.i
    while (isDigit(this.t[this.i])) this.i++
    return this.t.slice(s, this.i)
  }

  private delimited(): boolean {
    const c = this.t[this.i]
    return c === undefined || isBlank(c)
  }

  bar(): ParsedBar<N> {
    const t = this.t
    this.blanks()
    const barAt = this.i
    this.i++ // '|' — the reader only hands over lines that start with it
    let repeatStart = false
    if (t[this.i] === ':') {
      repeatStart = true
      this.i++
    }
    const start = this.span(barAt, this.i)
    let ending: number[] | undefined
    let meter: Meter | undefined
    let tempo: number | undefined
    let strum: string | undefined
    let swing: number | undefined
    let keyChange: Key | 'none' | undefined
    let dyn: Dynamic | undefined
    let hairpin: Hairpin | undefined
    const extra: Record<string, string> = {}
    const attrs: Record<string, SourceSpan> = {}
    let repeatEnd: number | undefined
    const voices: SongBeat<N>[][] = [[]]
    const beats: SourceSpan[][] = [[]]
    const voiceMarks: SourceSpan[] = []
    const labels: (string | undefined)[] = [undefined]
    /** Something but a label is written in the current voice. */
    let voiceBegun = false
    const marks: { voice: number; beat: number; chord: Chord | null; at: number }[] = []
    const slots: { mark?: PendingMark; at: number }[] = []
    let dur: number | undefined
    let durationAt: number | undefined
    let content = false
    let pending: PendingMark | undefined

    for (;;) {
      this.blanks()
      const c = t[this.i]
      if (c === undefined) break
      const at = this.i
      if (c === '#') {
        if (!isBlank(t[at - 1])) this.fail('unexpected-char', at)
        break
      }
      if (c === ':' && t[at + 1] === '|') {
        this.i += 2
        repeatEnd = 2
        if (t[this.i] === 'x') {
          this.i++
          const n = parseWhole(this.digits(), 3)
          if (n === undefined || n < 2 || n > SONG_LIMITS.repeatPasses)
            this.fail('bad-repeat-count', at, this.i, { limit: SONG_LIMITS.repeatPasses })
          repeatEnd = n
        }
        const end = this.i
        this.blanks()
        if (this.i < t.length && (t[this.i] !== '#' || this.i === end))
          this.fail('after-repeat-end', this.i)
        break
      }
      if (c === '|') this.fail('bar-separator-in-line', at)
      if (c === ':') {
        dur = this.duration()
        durationAt ??= at
        content = true
        voiceBegun = true
        continue
      }
      if (c === '[') {
        const mark = this.chordMark()
        voiceBegun = true
        // Two marks in a row: the first one is a chart slot (or an error once beats show up).
        if (pending) slots.push({ mark: pending, at: pending.at })
        pending = mark
        content = true
        continue
      }
      if (c === '-' && this.isDelimitedAt(at + 1)) {
        this.i++
        if (pending) slots.push({ mark: pending, at: pending.at })
        pending = undefined
        slots.push({ at })
        content = true
        continue
      }
      if (c === '&') {
        this.i++
        if (pending) this.fail('chord-without-beat', pending.at)
        if (voices.length >= SONG_LIMITS.voices)
          this.fail('too-many-voices', at, at + 1, { limit: SONG_LIMITS.voices })
        voices.push([])
        labels.push(undefined)
        voiceBegun = false
        beats.push([])
        voiceMarks.push(this.span(at))
        dur = undefined
        content = true
        continue
      }
      if (
        c === '(' ||
        (c === 'r' && this.isDelimitedAt(at + 1)) ||
        this.ctx.family.startsNote(t, at)
      ) {
        if (dur === undefined) this.fail('missing-duration', at, at + 1, undefined, ':8')
        if (slots.length > 0) this.fail('mixed-bar', slots[0]!.at)
        const beat = this.beat(dur)
        const v = voices.length - 1
        if (pending) {
          marks.push({ voice: v, beat: voices[v]!.length, chord: pending.chord, at: pending.at })
          pending = undefined
        }
        voices[v]!.push(beat)
        voiceBegun = true
        beats[v]!.push(this.span(at, this.i))
        content = true
        continue
      }
      if (isLower(c)) {
        const s = this.i
        while (isLower(t[this.i]) || isDigit(t[this.i]) || t[this.i] === '-') this.i++
        const key = t.slice(s, this.i)
        if (t[this.i] === ':' && this.isDelimitedAt(this.i + 1)) {
          this.i++
          this.label(key, s, labels, voiceBegun)
          content = true
          continue
        }
        if (SECTION_ONLY.has(key) && (t[this.i] === '=' || this.delimited()))
          this.fail('misplaced-attribute', s, this.i, { key })
        if (t[this.i] !== '=') this.fail('unexpected-char', s)
        if (content) this.fail('attribute-after-content', s, this.i, { key })
        if (Object.hasOwn(attrs, key)) this.fail('duplicate-attribute', s, this.i, { key })
        this.i++
        const vs = this.i
        while (this.i < t.length && !isBlank(t[this.i])) this.i++
        const value = t.slice(vs, this.i)
        attrs[key] = this.span(s, this.i)
        if (value === '') this.fail('empty-value', s, this.i, { key })
        switch (key) {
          case 'meter':
            meter = parseMeter(value)
            if (!meter) this.fail('bad-meter', vs, this.i, undefined, '3/4')
            break
          case 'tempo':
            tempo = parseWhole(value, 3)
            if (tempo === undefined || tempo < 20 || tempo > 400) this.fail('bad-tempo', vs, this.i)
            break
          case 'ending': {
            const passes = /^\d{1,2}(,\d{1,2})*$/.test(value) ? value.split(',').map(Number) : []
            if (
              passes.length === 0 ||
              passes.some((p, k) => p < 1 || (k > 0 && p <= passes[k - 1]!))
            )
              this.fail('bad-ending', vs, this.i, undefined, '1,2')
            ending = passes
            break
          }
          case 'strum':
            strum = value
            break
          case 'swing':
            swing = parseDecimal(value)
            if (swing === undefined || swing < 0.5 || swing > 0.75)
              this.fail('bad-swing', vs, this.i, undefined, '0.67')
            break
          // A change of key, the dynamic and a hairpin, by the positional rule.
          case 'key':
            keyChange =
              value === 'none'
                ? 'none'
                : /^[^- ]+-[^- ]+$/.test(value)
                  ? parseKey(value.replace('-', ' '))
                  : undefined
            if (!keyChange) this.fail('bad-key', vs, this.i, undefined, 'A-minor')
            break
          case 'dyn':
            if (!(DYNAMICS as readonly string[]).includes(value))
              this.fail('bad-list-value', vs, this.i, { key, value }, 'mf')
            dyn = value as Dynamic
            break
          case 'hairpin':
            if (!(HAIRPINS as readonly string[]).includes(value))
              this.fail('bad-list-value', vs, this.i, { key, value }, 'cresc')
            hairpin = value as Hairpin
            break
          default:
            extra[key] = value
            // An extension is kept silently.
            if (!key.startsWith('x-')) this.warn('unknown-attribute', s, vs - 1, { key })
        }
        continue
      }
      this.fail(
        'unexpected-char',
        at,
        at + 1,
        undefined,
        c === 'X' ? 'x' : c === 'R' ? 'r' : undefined,
      )
    }

    if (pending) slots.push({ mark: pending, at: pending.at })
    const hasBeats = voices.some((v) => v.length > 0)
    let chords: ChordMark[] = []
    if (hasBeats) {
      const stray = slots[0]
      if (stray) this.fail(stray.mark ? 'chord-without-beat' : 'hold-in-tab-bar', stray.at)
      const empty = voices.findIndex((v) => v.length === 0)
      if (empty !== -1) {
        const mark = voiceMarks[Math.max(0, empty - 1)]!
        throw new LineFail(issueAt('empty-voice', mark))
      }
      if (this.ctx.voices) {
        const unlabelled = labels.findIndex((l) => l === undefined)
        if (unlabelled !== -1)
          throw new LineFail(
            issueAt(
              'missing-voice-label',
              unlabelled === 0 ? start : voiceMarks[unlabelled - 1]!,
              undefined,
              `${this.ctx.voices[0]}:`,
            ),
          )
      }
      for (const mk of marks) {
        let onset = 0
        for (let k = 0; k < mk.beat; k++) onset += voices[mk.voice]![k]!.dur
        if (chords.some((ch) => ch.at === onset)) this.fail('duplicate-chord', mk.at)
        chords.push({ at: onset, chord: mk.chord })
      }
      chords.sort((a, b) => a.at - b.at)
    } else {
      if (voiceMarks.length > 0) throw new LineFail(issueAt('empty-voice', voiceMarks[0]!))
      if (durationAt !== undefined) this.fail('mixed-bar', durationAt)
      if (slots.length === 0) throw new LineFail(issueAt('empty-bar', start))
      const total = barTicks(meter ?? this.ctx.meter)
      if (total % slots.length !== 0)
        this.fail('uneven-slots', slots[0]!.at, slots[0]!.at + 1, {
          slots: slots.length,
          ticks: total,
        })
      const unit = total / slots.length
      chords = slots.flatMap((s, k) => (s.mark ? [{ at: k * unit, chord: s.mark.chord }] : []))
    }

    const bar: SongBar<N> = {
      ...(repeatStart ? { repeatStart: true as const } : {}),
      ...(repeatEnd === undefined ? {} : { repeatEnd }),
      ...(ending ? { ending } : {}),
      ...(meter ? { meter } : {}),
      ...(tempo === undefined ? {} : { tempo }),
      ...(strum === undefined ? {} : { strum }),
      ...(swing === undefined ? {} : { swing }),
      ...(keyChange ? { key: keyChange } : {}),
      ...(dyn === undefined ? {} : { dyn }),
      ...(hairpin === undefined ? {} : { hairpin }),
      ...(chords.length > 0 ? { chords } : {}),
      voices: hasBeats ? voices : [],
      ...(hasBeats && this.ctx.voices ? { labels: labels as string[] } : {}),
      ...(Object.keys(extra).length > 0 ? { extra } : {}),
    }
    return { bar, source: { start, attrs, beats: hasBeats ? beats : [], voiceMarks } }
  }

  /** `rh:` — first in its voice, declared by the track, once per bar. */
  private label(key: string, s: number, labels: (string | undefined)[], begun: boolean): void {
    const declared = this.ctx.voices
    if (!declared) this.fail('unexpected-voice-label', s, this.i, { label: key })
    if (begun || labels.at(-1) !== undefined)
      this.fail('misplaced-voice-label', s, this.i, { label: key })
    if (!declared.includes(key))
      this.fail('unknown-voice', s, this.i, { label: key }, declared.join(' '))
    if (labels.includes(key)) this.fail('duplicate-voice-label', s, this.i, { label: key })
    labels[labels.length - 1] = key
  }

  private isDelimitedAt(k: number): boolean {
    const c = this.t[k]
    return c === undefined || isBlank(c)
  }

  /** The index `n` code points after `from`, at most the end of the line. */
  private advance(from: number, n: number): number {
    let i = from
    for (let k = 0; k < n && i < this.t.length; k++) i += this.t.codePointAt(i)! > 0xffff ? 2 : 1
    return i
  }

  /**
   * `[Am]`, `[N.C.]`: the text up to `]` (no blanks), read in INTL as the symbol exactly
   * (untrimmed: other whitespace inside the brackets is a `bad-chord`).
   */
  private chordMark(): PendingMark {
    const t = this.t
    const at = this.i
    let k = at + 1
    while (k < t.length && t[k] !== ']' && !isBlank(t[k])) k++
    if (t[k] !== ']') this.fail('unclosed-chord', at)
    const symbol = t.slice(at + 1, k)
    this.i = k + 1
    if (!this.delimited()) this.fail('unexpected-char', this.i)
    if (symbol === 'N.C.') return { chord: null, at }
    const r = parseChordExact(symbol, INTL)
    if (!r.ok) {
      // The error counts code points; the line is indexed in UTF-16 units.
      const from = this.advance(at + 1, r.error.offset)
      const end = this.advance(from, Math.max(1, r.error.length))
      this.fail('bad-chord', from, Math.max(end, from + 1), { reason: r.error.code })
    }
    return { chord: r.value, at }
  }

  private duration(): number {
    const t = this.t
    const at = this.i
    this.i++ // ':'
    const value = spelled(this.digits())
    if (![1, 2, 4, 8, 16, 32, 64].includes(value))
      this.fail('bad-duration', at, Math.max(this.i, at + 1), undefined, ':8')
    let dots = 0
    while (t[this.i] === '.') {
      dots++
      this.i++
    }
    if (dots > 2) this.fail('bad-duration', at, this.i)
    let tuplet: number | undefined
    if (t[this.i] === '/') {
      this.i++
      tuplet = spelled(this.digits())
      if (TUPLETS[tuplet] === undefined) this.fail('bad-tuplet', at, this.i, undefined, ':8/3')
    }
    if (!this.delimited()) this.fail('bad-duration', at, this.i + 1)
    const ticks = spellingTicks(tuplet === undefined ? { value, dots } : { value, dots, tuplet })
    if (ticks === undefined) this.fail('uneven-tuplet', at, this.i)
    return ticks
  }

  private beat(dur: number): SongBeat<N> {
    const t = this.t
    const at = this.i
    // `r` alone is a rest; `ride`, `rh…` are atoms of a family.
    if (t[at] === 'r' && this.isDelimitedAt(at + 1)) {
      this.i++
      return { dur, notes: [] }
    }
    const family = this.ctx.family
    let notes: N[]
    let beatFx: readonly RawEffect[] = []
    if (t[at] === '(') {
      this.i++
      notes = []
      for (;;) {
        this.blanks()
        const c = t[this.i]
        if (c === undefined) this.fail('unclosed-paren', at)
        if (c === ')') {
          this.i++
          break
        }
        const { note, beatEffects: inner } = this.note()
        if (inner.length > 0)
          this.fail(
            'beat-effect-in-chord-note',
            inner[0]!.at,
            inner[0]!.end,
            { effect: inner[0]!.key },
            ')',
          )
        notes.push(note)
        if (!this.delimited() && t[this.i] !== ')') this.fail('unexpected-char', this.i)
      }
      if (notes.length === 0) this.fail('empty-paren', at, this.i, undefined, 'r')
      if (t[this.i] === '{') {
        const fx = this.effects()
        const seen = new Set<string>()
        for (const f of fx) {
          if (!family.isBeatEffect(f.key))
            this.fail('note-effect-on-beat', f.at, f.end, { effect: f.key })
          if (seen.has(f.key)) this.fail('duplicate-effect', f.at, f.end, { effect: f.key })
          seen.add(f.key)
        }
        beatFx = fx
      }
    } else {
      const r = this.note()
      notes = [r.note]
      beatFx = r.beatEffects
    }
    if (!this.delimited()) this.fail('unexpected-char', this.i)
    return { dur, ...family.beat(notes, beatFx, [at, this.i], this.ctx.track, this.io) }
  }

  /** One atom and its `{…}`: where it ends is common, what it means is the family's. */
  private note(): { note: N; beatEffects: readonly RawEffect[] } {
    const at = this.i
    const end = atomEnd(this.t, at)
    this.i = end
    const effects = this.t[end] === '{' ? this.effects() : []
    const scan: AtomScan = { text: this.t, at, end, effects, after: this.i }
    return this.ctx.family.note(scan, this.ctx.track, this.io)
  }

  /** `{ key [number…] key … }` */
  private effects(): RawEffect[] {
    const t = this.t
    const open = this.i
    this.i++
    const out: RawEffect[] = []
    for (;;) {
      this.blanks()
      const c = t[this.i]
      if (c === undefined) this.fail('unclosed-effects', open, open + 1, undefined, '}')
      if (c === '}') {
        this.i++
        if (out.length === 0) this.fail('empty-effects', open, this.i)
        return out
      }
      if (!isLetter(c)) {
        if (out.length > 0 && !isDigit(c))
          this.fail('unclosed-effects', open, open + 1, undefined, '}')
        this.fail('bad-effect', this.i, this.i + 1)
      }
      const s = this.i
      while (isLetter(t[this.i])) this.i++
      if (t.slice(s, this.i) === 'x' && t[this.i] === '-')
        while (isLower(t[this.i]) || isDigit(t[this.i]) || t[this.i] === '-') this.i++
      const key = t.slice(s, this.i)
      const args: number[] = []
      for (;;) {
        const back = this.i
        this.blanks()
        if (!isDigit(t[this.i]) || back === this.i) {
          this.i = back
          break
        }
        const ns = this.i
        const whole = this.digits()
        let fraction = ''
        if (t[this.i] === '.') {
          this.i++
          fraction = this.digits()
          if (fraction === '') this.fail('bad-effect', ns, this.i)
        }
        // Up to 3 + 3 digits: the same number in every reader, printed without an exponent.
        if (whole.length > 3 || fraction.length > 3) this.fail('bad-effect', ns, this.i)
        args.push(Number(t.slice(ns, this.i)))
      }
      if (!isBlank(t[this.i]) && t[this.i] !== '}' && t[this.i] !== undefined)
        this.fail('bad-effect', this.i, this.i + 1)
      out.push({ key, args, at: s, end: this.i })
    }
  }
}

// ---------- printer ----------

function gcd(a: number, b: number): number {
  while (b) [a, b] = [b, a % b]
  return a
}

export function printChordMark(chord: Chord | null): string {
  return chord === null ? '[N.C.]' : `[${printChord(chord, INTL, { typography: 'ascii' })}]`
}

/** What printing a bar needs: the family and the track facts of its atoms. */
export interface BarPrintContext<N, T> {
  readonly family: SongFamily<N, T>
  readonly track: T
}

/** The canonical bar line. `meterBefore` — the meter in effect before the bar (chart slots). */
export function printBar<N, T>(
  bar: SongBar<N>,
  ctx: BarPrintContext<N, T>,
  meterBefore: Meter,
): string {
  const parts: string[] = [bar.repeatStart ? '|:' : '|']
  if (bar.ending) parts.push(`ending=${bar.ending.join(',')}`)
  if (bar.meter) parts.push(`meter=${printMeter(bar.meter)}`)
  if (bar.tempo !== undefined) parts.push(`tempo=${bar.tempo}`)
  if (bar.strum !== undefined) parts.push(`strum=${bar.strum}`)
  if (bar.swing !== undefined) parts.push(`swing=${bar.swing}`)
  if (bar.key)
    parts.push(`key=${bar.key === 'none' ? 'none' : printKey(bar.key).replace(' ', '-')}`)
  if (bar.dyn !== undefined) parts.push(`dyn=${bar.dyn}`)
  if (bar.hairpin !== undefined) parts.push(`hairpin=${bar.hairpin}`)
  for (const k of Object.keys(bar.extra ?? {}).sort()) parts.push(`${k}=${bar.extra![k]}`)
  const chords = bar.chords ?? []
  if (bar.voices.length === 0) {
    const total: Ticks = barTicks(bar.meter ?? meterBefore)
    let unit = total
    for (const c of chords) unit = gcd(unit, c.at)
    for (let at = 0; at < total; at += unit) {
      const c = chords.find((ch) => ch.at === at)
      parts.push(c ? printChordMark(c.chord) : '-')
    }
  } else {
    const placed = new Set<number>()
    const voiceTexts = bar.voices.map((voice, v) => {
      const label = bar.labels?.[v]
      const items: string[] = label === undefined ? [] : [`${label}:`]
      let dur: number | undefined
      let onset = 0
      for (const beat of voice) {
        const c = chords.find((ch) => ch.at === onset)
        if (c && !placed.has(onset)) {
          items.push(printChordMark(c.chord))
          placed.add(onset)
        }
        if (beat.dur !== dur) {
          items.push(printDuration(beat.dur))
          dur = beat.dur
        }
        items.push(printBeat(beat, ctx))
        onset += beat.dur
      }
      return items.join(' ')
    })
    parts.push(voiceTexts.join(' & '))
  }
  if (bar.repeatEnd !== undefined) parts.push(bar.repeatEnd === 2 ? ':|' : `:|x${bar.repeatEnd}`)
  return parts.join(' ')
}

export function printBeat<N, T>(beat: SongBeat<N>, ctx: BarPrintContext<N, T>): string {
  if (beat.notes.length === 0) return 'r'
  const bfx = ctx.family.printBeatEffects(beat)
  if (beat.notes.length === 1) return ctx.family.printNote(beat.notes[0]!, ctx.track, bfx)
  const inner = beat.notes.map((n) => ctx.family.printNote(n, ctx.track, [])).join(' ')
  return `(${inner})${bfx.length > 0 ? `{${bfx.join(' ')}}` : ''}`
}
