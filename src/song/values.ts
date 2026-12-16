import type { Key } from '../theory/key'
import type { Alter, Pitch, Step } from '../theory/pitch'
import type { Meter } from '../time/meter'
import { isMeter } from '../time/meter'
import type { SectionOrigin, SongRef } from './types'

/** Small textual forms of the format: read strictly, print canonically. */

/** Ids of songs, tracks, sections: lower-case letters and digits, single hyphens inside. */
export const SLUG: RegExp = /^[a-z0-9]+(?:-[a-z0-9]+)*$/
/** Keys of `meta`, `track` and attributes; block words. */
export const NAME: RegExp = /^[a-z][a-z0-9-]*$/

const ALTERS: Readonly<Record<string, Alter>> = { '': 0, '#': 1, '##': 2, b: -1, bb: -2 }

export function printAlter(a: Alter): string {
  return a === 0 ? '' : a > 0 ? '#'.repeat(a) : 'b'.repeat(-a)
}

/** `E2`, `F#3`, `Bb-1`: step, up to two accidentals, octave −9…9. */
export function parsePitch(text: string): Pitch | undefined {
  const m = /^([A-G])(##|#|bb|b)?(-?\d)$/.exec(text)
  if (!m) return undefined
  const octave = Number(m[3])
  return { step: m[1] as Step, alter: ALTERS[m[2] ?? '']!, octave: octave === 0 ? 0 : octave }
}

export function printPitch(p: Pitch): string {
  return `${p.step}${printAlter(p.alter)}${p.octave}`
}

/** `3/4`: a meter `isMeter` allows. */
export function parseMeter(text: string): Meter | undefined {
  const m = /^(\d{1,2})\/(\d{1,2})$/.exec(text)
  if (!m) return undefined
  const meter = { num: Number(m[1]), den: Number(m[2]) }
  return isMeter(meter) ? meter : undefined
}

export function printMeter(m: Meter): string {
  return `${m.num}/${m.den}`
}

/** `A minor`, `F# major`, `Bb major`. */
export function parseKey(text: string): Key | undefined {
  const m = /^([A-G])(#|b)?[ \t]+(major|minor)$/.exec(text)
  if (!m) return undefined
  return { tonic: { step: m[1] as Step, alter: ALTERS[m[2] ?? '']! }, mode: m[3] as Key['mode'] }
}

export function printKey(k: Key): string {
  return `${k.tonic.step}${printAlter(k.tonic.alter)} ${k.mode}`
}

/** A whole number written without sign, at most `digits` digits. */
export function parseWhole(text: string, digits = 4): number | undefined {
  return new RegExp(`^\\d{1,${digits}}$`).test(text) ? Number(text) : undefined
}

/** `0.67`: digits, an optional fraction. Printed back with `String` (`0.670` → `0.67`). */
export function parseDecimal(text: string): number | undefined {
  return /^\d{1,3}(?:\.\d{1,6})?$/.test(text) ? Number(text) : undefined
}

/** A revision: lower-case hex, 1–64 digits. */
const REV = '[0-9a-f]{1,64}'
const SLUG_SRC = '[a-z0-9]+(?:-[a-z0-9]+)*'

/**
 * How a reference names its song: `SONG~ARR@REV` in `muss` (the arrangement is part of the
 * address), `SONG@REV` in the song style.
 */
export type RefStyle = 'arrangement' | 'song'

const REF_SRC = `(${SLUG_SRC})(?:~(${SLUG_SRC}))?@(${REV})`

function refOf(m: RegExpExecArray, style: RefStyle): SongRef | undefined {
  if ((m[2] !== undefined) !== (style === 'arrangement')) return undefined
  return { song: m[1]!, ...(m[2] === undefined ? {} : { arrangement: m[2] }), rev: m[3]! }
}

/** `SONG~ARR@REV` or, in the song style, `SONG@REV`. */
export function parseSongRef(text: string, style: RefStyle = 'song'): SongRef | undefined {
  const m = new RegExp(`^${REF_SRC}$`).exec(text)
  return m ? refOf(m, style) : undefined
}

export function printSongRef(r: SongRef): string {
  return `${r.song}${r.arrangement === undefined ? '' : `~${r.arrangement}`}@${r.rev}`
}

/**
 * `REF:SECTION#OCC/BAR`, `…/BAR*PASS`, `…+TICK`: occurrence from 1, bar from 0, a pass from 2, an offset
 * into the bar in ticks from 1 (reserved for a piece that starts inside a bar — the record of where it
 * came from; muss 1 cuts whole bars, so its own pieces never write it).
 */
export function parseOrigin(text: string, style: RefStyle = 'song'): SectionOrigin | undefined {
  const m = new RegExp(
    `^${REF_SRC}:(${SLUG_SRC})#(\\d{1,4})/(\\d{1,4})(?:\\*(\\d{1,2}))?(?:\\+(\\d{1,6}))?$`,
  ).exec(text)
  const ref = m ? refOf(m, style) : undefined
  if (!m || !ref) return undefined
  const occurrence = Number(m[5])
  const pass = m[7] === undefined ? undefined : Number(m[7])
  const tick = m[8] === undefined ? undefined : Number(m[8])
  if (occurrence < 1 || (pass !== undefined && pass < 2) || tick === 0) return undefined
  return {
    ...ref,
    section: m[4]!,
    occurrence,
    bar: Number(m[6]),
    ...(pass === undefined ? {} : { pass }),
    ...(tick === undefined ? {} : { tick }),
  }
}

export function printOrigin(o: SectionOrigin): string {
  const pass = o.pass === undefined ? '' : `*${o.pass}`
  const tick = o.tick === undefined ? '' : `+${o.tick}`
  return `${printSongRef(o)}:${o.section}#${o.occurrence}/${o.bar}${pass}${tick}`
}

/** Optimal string alignment distance (a swap of neighbours is one edit). */
export function editDistance(a: string, b: string): number {
  const d: number[][] = Array.from({ length: a.length + 1 }, (_, i) =>
    Array.from({ length: b.length + 1 }, (_, j) => (i === 0 ? j : j === 0 ? i : 0)),
  )
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1
      let v = Math.min(d[i - 1]![j]! + 1, d[i]![j - 1]! + 1, d[i - 1]![j - 1]! + cost)
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1])
        v = Math.min(v, d[i - 2]![j - 2]! + 1)
      d[i]![j] = v
    }
  return d[a.length]![b.length]!
}

/** Code points in `text` (a TAB is one, an emoji is one, a lone surrogate is one). */
export function codePoints(text: string): number {
  return [...text].length
}
