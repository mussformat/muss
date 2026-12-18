import type { Ticks } from '../time/ticks'
import { WHOLE } from '../time/ticks'

/**
 * Durations a song may write: note values 1…64, up to two dots, tuplets 3, 5, 6, 7, 9 —
 * only those that are whole ticks at PPQ 960. The model keeps ticks; the text spells each tick value
 * one canonical way (`:8/6` and `:8/3` are the same 320 ticks and print `:8/3`).
 */
export const NOTE_VALUES: readonly number[] = [1, 2, 4, 8, 16, 32, 64]

/** Tuplets: `n` notes in the time of `m`. */
export const TUPLETS: Readonly<Record<number, number>> = { 3: 2, 5: 4, 6: 4, 7: 4, 9: 8 }

/** The `m` of tuplet `n` (`n` notes in the time of `m`), or `undefined` when `n` is no tuplet. */
export function tupletTime(n: number): number | undefined {
  return Object.hasOwn(TUPLETS, n) ? TUPLETS[n] : undefined
}

export interface DurationSpelling {
  readonly value: number
  readonly dots: number
  readonly tuplet?: number
}

/**
 * Ticks of a spelling of the format: a value of `NOTE_VALUES`, 0, 1 or 2 dots, no tuplet or one of
 * `TUPLETS`. `undefined` for any other spelling, and when the ticks are not whole (`:16/7`).
 */
export function spellingTicks(s: DurationSpelling): Ticks | undefined {
  if (!NOTE_VALUES.includes(s.value) || ![0, 1, 2].includes(s.dots)) return undefined
  let t = WHOLE / s.value
  if (s.dots === 1) t = (t * 3) / 2
  else if (s.dots === 2) t = (t * 7) / 4
  if (s.tuplet !== undefined) {
    const m = tupletTime(s.tuplet)
    if (m === undefined) return undefined
    t = (t * m) / s.tuplet
  }
  return Number.isInteger(t) ? t : undefined
}

/** The canonical spelling of every allowed tick value: plain, dotted, double dotted, then tuplets. */
const SPELLING: ReadonlyMap<Ticks, DurationSpelling> = buildSpelling()

function buildSpelling(): Map<Ticks, DurationSpelling> {
  const out = new Map<Ticks, DurationSpelling>()
  for (const tuplet of [undefined, 3, 5, 6, 7, 9])
    for (const dots of [0, 1, 2])
      for (const value of NOTE_VALUES) {
        const s: DurationSpelling = tuplet === undefined ? { value, dots } : { value, dots, tuplet }
        const t = spellingTicks(s)
        if (t !== undefined && !out.has(t)) out.set(t, s)
      }
  return out
}

/** Every tick value a beat may last, ascending. */
export const ALLOWED_DURATIONS: readonly Ticks[] = [...SPELLING.keys()].sort((a, b) => a - b)

export function durationSpelling(ticks: Ticks): DurationSpelling | undefined {
  return SPELLING.get(ticks)
}

/** `:8`, `:4.`, `:8/3`. Throws on a value that has no spelling (an invariant of the model). */
export function printDuration(ticks: Ticks): string {
  const s = SPELLING.get(ticks)
  if (!s) throw new RangeError(`No spelling for ${ticks} ticks`)
  return `:${s.value}${'.'.repeat(s.dots)}${s.tuplet === undefined ? '' : `/${s.tuplet}`}`
}

/** Where a length starts, for `spellTicks`: `at` ticks after a grid line (a bar line), and the
 * grid's period `unit` in ticks (a beat, a bar; `0`: no grid). */
export interface SpellGrid {
  readonly at?: number
  readonly unit?: number
}

/** The longest length `spellTicks` spells (64 whole notes): a longer one is not spelled. */
export const SPELL_LIMIT: Ticks = 64 * WHOLE

/** Every plain duration (no tuplet) is a multiple of a sixty-fourth. */
const PLAIN_UNIT = WHOLE / 64

/** Every allowed duration, ascending, and whether its canonical spelling is a tuplet. */
const TABLE: readonly (readonly [Ticks, boolean])[] = ALLOWED_DURATIONS.map((t) => [
  t,
  SPELLING.get(t)!.tuplet !== undefined,
])
const PLAIN_TABLE = TABLE.filter(([, q]) => !q)

const gcd = (a: number, b: number): number => (b === 0 ? a : gcd(b, a % b))

/** The fewest pieces of `table` that add up to `len`; among those the fewest tuplet pieces; among
 * those the greatest sequence, longest first. `undefined` when no pieces add up to `len`. */
function fewest(len: Ticks, table: readonly (readonly [Ticks, boolean])[]): Ticks[] | undefined {
  // The unit every piece is a multiple of: 60 for the plain durations, 1 for all; `len` is one of
  // its multiples where `fewest` is called.
  const g = table.reduce((g, [t]) => gcd(t, g), 0)
  const n = len / g
  const units = table.map(([t, q]) => [t / g, q ? 1 : 0] as const)
  // [pieces, tuplet pieces] of the best cut of every length up to `n` units.
  const best: ([number, number] | undefined)[] = new Array<[number, number] | undefined>(n + 1)
  best[0] = [0, 0]
  for (let x = 1; x <= n; x++)
    for (const [u, q] of units) {
      if (u > x) break
      const b = best[x - u]
      if (b === undefined) continue
      const p = b[0] + 1
      const k = b[1] + q
      const cur = best[x]
      if (cur === undefined || p < cur[0] || (p === cur[0] && k < cur[1])) best[x] = [p, k]
    }
  if (best[n] === undefined) return undefined
  const out: Ticks[] = []
  // Every best cut is the best cut of a shorter length and one piece: take the longest such piece.
  for (let x = n; x > 0; ) {
    const want = best[x]!
    const [u] = units.findLast(([u, q]) => {
      const b = u <= x ? best[x - u] : undefined
      return b !== undefined && b[0] + 1 === want[0] && b[1] + q === want[1]
    })!
    out.push(u * g)
    x -= u
  }
  return out
}

/**
 * The tied durations that spell `length` ticks starting at `grid.at` (ticks from a bar line), in
 * time order: every piece is an allowed duration (§5.6, `ALLOWED_DURATIONS`) and they add up to
 * `length`. `undefined` when there is none, when an argument is negative or not whole, or when
 * `length` is longer than `SPELL_LIMIT` (64 whole notes; cut a longer note at bar lines first).
 *
 * The rule, exactly:
 *
 * 1. `length` 0 is no pieces; an allowed `length` is one piece, wherever it starts.
 * 2. Otherwise the length is cut at the grid lines it crosses — the multiples of `grid.unit` after
 *    `grid.at` and before `grid.at + length` (none when `unit` is 0) — and every stretch is spelled
 *    on its own, in time order: an allowed stretch is one piece; any other is cut into the fewest
 *    pieces, then the fewest tuplet pieces, then the greatest sequence (longest first). A stretch
 *    that starts and ends on the plain lattice (multiples of 60 ticks, a sixty-fourth) is cut into
 *    plain durations only, so no tuplet appears where none was.
 *
 * The pieces of one stretch are longest first. Tuplet pieces are not checked against each other or
 * their neighbours: `checkTupletRuns` does that for a whole voice.
 */
export function spellTicks(length: Ticks, grid: SpellGrid = {}): Ticks[] | undefined {
  const at0 = grid.at ?? 0
  const unit = grid.unit ?? 0
  if (![length, at0, unit].every((x) => Number.isSafeInteger(x) && x >= 0)) return undefined
  if (length > SPELL_LIMIT) return undefined
  if (length === 0) return []
  if (SPELLING.has(length)) return [length]
  const end = at0 + length
  if (!Number.isSafeInteger(end)) return undefined
  const out: Ticks[] = []
  for (let at = at0; at < end; ) {
    const next = unit > 0 ? Math.min((Math.floor(at / unit) + 1) * unit, end) : end
    const len = next - at
    if (SPELLING.has(len)) out.push(len)
    else {
      const pieces = fewest(
        len,
        at % PLAIN_UNIT === 0 && len % PLAIN_UNIT === 0 ? PLAIN_TABLE : TABLE,
      )
      if (pieces === undefined) return undefined
      out.push(...pieces)
    }
    at = next
  }
  return out
}

/** The first run of tuplets that is not whole: the index of its first beat and its tuplet `n`. */
export interface IncompleteTuplet {
  readonly beat: number
  readonly tuplet: number
}

/**
 * The rule "tuplets in whole groups" (§5.6) over the durations of one voice, in order: a maximal run
 * of beats whose canonical spellings have the same tuplet `n` (`n` in the time of `m`) must last a
 * whole multiple of `m` times the shortest plain value of the run (a spelling without its tuplet).
 * The first run that does not — what the reader reports as `incomplete-tuplet` — or `undefined`. A
 * duration without a spelling counts as no tuplet.
 */
export function checkTupletRuns(durs: readonly Ticks[]): IncompleteTuplet | undefined {
  let k = 0
  while (k < durs.length) {
    const tuplet = SPELLING.get(durs[k]!)?.tuplet
    if (tuplet === undefined) {
      k++
      continue
    }
    const first = k
    let total = 0
    let base = Infinity
    while (k < durs.length) {
      const sk = SPELLING.get(durs[k]!)
      if (sk?.tuplet !== tuplet) break
      total += durs[k]!
      base = Math.min(base, spellingTicks({ value: sk.value, dots: sk.dots })!)
      k++
    }
    if (total % (TUPLETS[tuplet]! * base) !== 0) return { beat: first, tuplet }
  }
  return undefined
}
