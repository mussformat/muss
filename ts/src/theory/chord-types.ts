/**
 * The closed table of chord types, v1.
 *
 * Data, not code: one row per type. A disputed spelling is a parse error, not a guess.
 * Intervals and most aliases are seeded from `@tonaljs/chord-type` 5.4.3 (MIT, © danigb); aliases
 * that clash with the dialects are left out on purpose: `h`/`h7` (B in the H dialect), `^`, `2` (`C2`
 * is ambiguous), `m/ma7` (slash inside a quality).
 *
 * - `id` — stable key, `[a-z0-9]+`, unique ignoring case; it is what chord ids and URLs carry.
 * - `symbol` — canonical print in Unicode (`m7♭5`); ASCII print replaces ♭/♯ with b/#.
 * - `aliases` — further accepted inputs (the canonical symbol and its ASCII form are implied).
 * - `level` — `A`: named in every locale table; `B`: named by the fallback "root + symbol".
 */
export interface ChordTypeRow {
  readonly id: ChordTypeId
  readonly symbol: string
  readonly intervals: string
  readonly aliases: readonly string[]
  readonly level: 'A' | 'B'
}

export type ChordTypeId =
  | 'maj'
  | 'm'
  | '5'
  | 'dim'
  | 'aug'
  | 'sus2'
  | 'sus4'
  | '6'
  | 'm6'
  | '7'
  | 'maj7'
  | 'm7'
  | 'm7b5'
  | 'dim7'
  | '7sus4'
  | 'add9'
  | '9'
  | 'mmaj7'
  | 'madd9'
  | 'm9'
  | 'maj9'
  | '69'
  | 'm69'
  | '7b5'
  | '7sharp5'
  | '7b9'
  | '7sharp9'
  | '9b5'
  | '9sharp5'
  | '9sharp11'
  | '7sharp11'
  | '11'
  | 'm11'
  | 'maj11'
  | '13'
  | 'maj13'
  | 'maj7b5'
  | 'maj7sharp5'
  | 'mmaj7b5'
  | 'mmaj9'
  | 'mmaj11'

/** Keyed by id: the compiler checks that every id has exactly one row. */
const TABLE: Readonly<Record<ChordTypeId, Omit<ChordTypeRow, 'id'>>> = {
  maj: { symbol: '', intervals: '1P 3M 5P', aliases: ['M', 'maj', 'Maj'], level: 'A' },
  m: { symbol: 'm', intervals: '1P 3m 5P', aliases: ['min', 'mi', '-'], level: 'A' },
  '5': { symbol: '5', intervals: '1P 5P', aliases: [], level: 'A' },
  dim: { symbol: 'dim', intervals: '1P 3m 5d', aliases: ['°', 'o'], level: 'A' },
  aug: { symbol: 'aug', intervals: '1P 3M 5A', aliases: ['+', '+5'], level: 'A' },
  sus2: { symbol: 'sus2', intervals: '1P 2M 5P', aliases: [], level: 'A' },
  sus4: { symbol: 'sus4', intervals: '1P 4P 5P', aliases: ['sus'], level: 'A' },
  '6': { symbol: '6', intervals: '1P 3M 5P 6M', aliases: ['M6'], level: 'A' },
  m6: { symbol: 'm6', intervals: '1P 3m 5P 6M', aliases: ['min6', '-6'], level: 'A' },
  '7': { symbol: '7', intervals: '1P 3M 5P 7m', aliases: ['dom7'], level: 'A' },
  maj7: {
    symbol: 'maj7',
    intervals: '1P 3M 5P 7M',
    aliases: ['M7', 'Maj7', 'ma7', 'Δ', 'Δ7'],
    level: 'A',
  },
  m7: { symbol: 'm7', intervals: '1P 3m 5P 7m', aliases: ['min7', 'mi7', '-7'], level: 'A' },
  m7b5: {
    symbol: 'm7♭5',
    intervals: '1P 3m 5d 7m',
    aliases: ['ø', 'ø7', 'm7-5', '-7b5', 'min7b5'],
    level: 'A',
  },
  dim7: { symbol: 'dim7', intervals: '1P 3m 5d 7d', aliases: ['°7', 'o7'], level: 'A' },
  '7sus4': { symbol: '7sus4', intervals: '1P 4P 5P 7m', aliases: ['7sus'], level: 'A' },
  add9: { symbol: 'add9', intervals: '1P 3M 5P 9M', aliases: [], level: 'A' },
  '9': { symbol: '9', intervals: '1P 3M 5P 7m 9M', aliases: [], level: 'A' },
  mmaj7: {
    symbol: 'm(maj7)',
    intervals: '1P 3m 5P 7M',
    aliases: ['mMaj7', 'mM7', '-maj7', 'minmaj7'],
    level: 'B',
  },
  madd9: { symbol: 'm(add9)', intervals: '1P 3m 5P 9M', aliases: [], level: 'B' },
  m9: { symbol: 'm9', intervals: '1P 3m 5P 7m 9M', aliases: ['-9'], level: 'B' },
  maj9: { symbol: 'maj9', intervals: '1P 3M 5P 7M 9M', aliases: ['M9', 'Δ9'], level: 'B' },
  '69': { symbol: '6/9', intervals: '1P 3M 5P 6M 9M', aliases: ['69', '6add9'], level: 'B' },
  m69: { symbol: 'm6/9', intervals: '1P 3m 5P 6M 9M', aliases: ['m69', '-69'], level: 'B' },
  '7b5': { symbol: '7♭5', intervals: '1P 3M 5d 7m', aliases: ['7-5'], level: 'B' },
  '7sharp5': {
    symbol: '7♯5',
    intervals: '1P 3M 5A 7m',
    aliases: ['aug7', '+7', '7+5', '7+'],
    level: 'B',
  },
  '7b9': { symbol: '7♭9', intervals: '1P 3M 5P 7m 9m', aliases: ['7-9'], level: 'B' },
  '7sharp9': { symbol: '7♯9', intervals: '1P 3M 5P 7m 9A', aliases: ['7+9'], level: 'B' },
  '9b5': { symbol: '9♭5', intervals: '1P 3M 5d 7m 9M', aliases: ['9-5'], level: 'B' },
  '9sharp5': {
    symbol: '9♯5',
    intervals: '1P 3M 5A 7m 9M',
    aliases: ['aug9', '9+5', '+9'],
    level: 'B',
  },
  '9sharp11': { symbol: '9♯11', intervals: '1P 3M 5P 7m 9M 11A', aliases: [], level: 'B' },
  '7sharp11': { symbol: '7♯11', intervals: '1P 3M 5P 7m 11A', aliases: [], level: 'B' },
  // ⚠️ Sources disagree on `11`: tonal omits the third, chords-db keeps it. Ours is the full stack;
  // content checks shapes as a subset of the type, so either voicing passes.
  '11': { symbol: '11', intervals: '1P 3M 5P 7m 9M 11P', aliases: [], level: 'B' },
  m11: { symbol: 'm11', intervals: '1P 3m 5P 7m 9M 11P', aliases: ['-11'], level: 'B' },
  maj11: { symbol: 'maj11', intervals: '1P 3M 5P 7M 9M 11P', aliases: [], level: 'B' },
  '13': { symbol: '13', intervals: '1P 3M 5P 7m 9M 13M', aliases: [], level: 'B' },
  maj13: { symbol: 'maj13', intervals: '1P 3M 5P 7M 9M 13M', aliases: [], level: 'B' },
  maj7b5: { symbol: 'maj7♭5', intervals: '1P 3M 5d 7M', aliases: [], level: 'B' },
  maj7sharp5: {
    symbol: 'maj7♯5',
    intervals: '1P 3M 5A 7M',
    aliases: ['+maj7', 'maj7+5'],
    level: 'B',
  },
  mmaj7b5: { symbol: 'm(maj7)♭5', intervals: '1P 3m 5d 7M', aliases: [], level: 'B' },
  mmaj9: { symbol: 'm(maj9)', intervals: '1P 3m 5P 7M 9M', aliases: [], level: 'B' },
  mmaj11: { symbol: 'm(maj11)', intervals: '1P 3m 5P 7M 9M 11P', aliases: [], level: 'B' },
}

/** The rows in table order (numeric-like ids such as `5`, `69` come first: JS key order). */
export const CHORD_TYPES: readonly ChordTypeRow[] = Object.entries(TABLE).map(([id, row]) => ({
  id: id as ChordTypeId,
  ...row,
}))

const BY_ID: ReadonlyMap<string, ChordTypeRow> = new Map(CHORD_TYPES.map((row) => [row.id, row]))

export function isChordTypeId(value: string): value is ChordTypeId {
  return BY_ID.has(value)
}

export function chordType(id: ChordTypeId): ChordTypeRow {
  return BY_ID.get(id) as ChordTypeRow
}

/** ASCII form of a symbol: `m7♭5 → m7b5`, `7♯9 → 7#9`. */
export function asciiSymbol(symbol: string): string {
  return symbol.replaceAll('♭', 'b').replaceAll('♯', '#')
}

/**
 * Normalization applied to the quality part of an input before the exact lookup:
 * Unicode accidentals → ASCII, parentheses dropped (`7(b9)` = `7b9`, `m(maj7)` = `mmaj7`).
 * Nothing else: `M7` and `m7` stay distinct, and no prefix matching is done.
 */
export function normalizeQuality(text: string): string {
  return asciiSymbol(text).replaceAll('(', '').replaceAll(')', '')
}

/** Every accepted spelling of every type, normalized → type id. Built once from the table. */
export const QUALITY_LOOKUP: ReadonlyMap<string, ChordTypeId> = buildLookup()

function buildLookup(): Map<string, ChordTypeId> {
  const lookup = new Map<string, ChordTypeId>()
  for (const row of CHORD_TYPES) {
    for (const spelling of [row.symbol, ...row.aliases]) {
      const key = normalizeQuality(spelling)
      const existing = lookup.get(key)
      if (existing !== undefined && existing !== row.id) {
        throw new Error(`Chord type alias "${spelling}" claimed by ${existing} and ${row.id}`)
      }
      lookup.set(key, row.id)
    }
  }
  return lookup
}
