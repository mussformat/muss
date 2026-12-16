import type { Key } from '../theory/key'
import type { Chord } from '../theory/chord'
import type { Pitch } from '../theory/pitch'
import type { Meter } from '../time/meter'
import type { Ticks } from '../time/ticks'
import type { OpaqueNote } from './family'

/**
 * The song model `SongDoc` — an arrangement of a `muss` work as one song (spec `spec/muss.md`), and the
 * work model `WorkDoc` of the file.
 *
 * **Plain data, closed under its operations**: a fragment of a song is a
 * `SongDoc` too. The model is immutable, JSON-serializable (no classes, maps or `undefined` values —
 * an absent field is absent), and carries no derived state: everything a bar needs is either written
 * on it or follows from its PLACE in the document (the positional rule):
 *
 * - every section starts from `meta` — the song's `meter` and `tempo`, the section's own `strum`
 *   and `swing` (none: straight);
 * - a bar's `meter`, `tempo`, `strum`, `swing` hold from that bar to the end of its section, in
 *   written order; repeats and voltas carry no history.
 *
 * So a section, or a section cut at any bar whose first bar carries the attributes in effect, means
 * the same thing wherever it stands.
 *
 * **Invariants** (the parser guarantees them; code that builds a `SongDoc` keeps them, and then
 * reading the print of its work, `arrangement(parseWork(printWork(embed(doc))).work, doc.arrangement)`,
 * gives back an equal `doc`): strings are trimmed, non-empty, without
 * control characters; ids are slugs; notes of a beat are sorted by string (bass first) and distinct;
 * effects are in the canonical order (`TAB_EFFECT_ORDER`, unknown ones last, by text); chord marks
 * are sorted by `at`, distinct, inside the bar and — in a tab bar — on a beat onset; durations are
 * from `ALLOWED_DURATIONS`; optional flags are `true` or absent; `extra` records are absent rather
 * than empty. `checkSong` holds the musical rules (bar lengths, repeats, frets, strums…).
 */

/** The major version of `muss` this core reads and prints (`muss 1`). */
export const SONG_FORMAT = 1

/** How an arrangement is written: notes of its family, or a chord chart. */
export type SongNotation = 'notes' | 'chart'
export type SongStatus = 'draft' | 'published'
/** A difficulty level, 1…255, on the scale of the file (default 1…5). */
export type SongLevel = number

/**
 * A song revision: `meta.id`, the arrangement (`muss`; absent in a song-style reference `SONG@REV`) and the
 * `rev` — in `muss` the skeleton print of the arrangement, in a song-style reference the digest of the text.
 */
export interface SongRef {
  readonly song: string
  readonly arrangement?: string
  readonly rev: string
}

/**
 * Where a section of a fragment came from: `origin=SONG~ARR@REV:SECTION#OCC/BAR[*PASS]`
 * (song style: `SONG@REV:…`) — the song revision, the section id, its occurrence in that song's `form` (from 1), the written bar the
 * fragment's section starts at (from 0) and the repeat pass of that bar (absent — 1; a cut can start
 * inside a repeat on a later pass). An ignorable addition: playback does not depend on it.
 */
export interface SectionOrigin extends SongRef {
  readonly section: string
  readonly occurrence: number
  readonly bar: number
  /** 2…99; absent means the first pass. */
  readonly pass?: number
  /**
   * Ticks into the bar where the piece began, 1…; absent — the bar's start. Reserved:
   * `muss 1` cuts whole bars; a later revision may cut inside one (`requires:`), and this record must not
   * break the readers of today.
   */
  readonly tick?: number
}

/** Descriptive metadata: what a backend extracts into columns. */
export interface SongMeta {
  readonly title: string
  /**
   * The title in other languages (`title-<lang>`): by BCP 47 tag in lower case — `ru`,
   * `es`, `pt-br`.
   */
  readonly titles?: Readonly<Record<string, string>>
  readonly composer?: string
  readonly artist?: string
  /** The caption of the arrangement (`"Melody and bass"`). */
  readonly name?: string
  readonly review?: SongReview
  readonly arranger?: string
  /** SPDX id or `public-domain`; mandatory. */
  readonly license: string
  readonly source: string
  /** Absent means published; `draft` hides the song from the index. */
  readonly status?: SongStatus
  readonly level?: SongLevel
  /** The scale `level` is written in (`level-scale` of the file); absent — the default, 1…5. */
  readonly levelScale?: number
  /** The songs a fragment was cut from: one or more `SONG@REV`. */
  readonly origin?: readonly SongRef[]
  /** Unknown keys (an ignorable addition of a newer minor revision): kept, printed back sorted. */
  readonly extra?: Readonly<Record<string, string>>
}

export interface SongTrack {
  /** Slug. */
  readonly id: string
  /**
   * The instrument family: `fretted`, `keyboard`, reserved `wind`, `percussion`,
   * `bowed`, `voice`, or `x-<vendor>-<name>`. It decides how the atoms of the notes read.
   */
  readonly family: string
  /** Voice labels (`rh lh`): when present, every voice of a bar is labelled with one of them. */
  readonly voices?: readonly string[]
  /** An instrument id of the content registry (`guitar-6-std`); the parser does not resolve it. */
  readonly instrument: string
  /** `fretted`: physical order, index 0 is the bass string (as `Instrument.strings`); else empty. */
  readonly tuning: readonly Pitch[]
  /** Frets of the notes are counted from the capo. */
  readonly capo: number
  /** Frets on the neck: `fret + capo ≤ frets`. */
  readonly frets: number
  /** Unknown track keys: kept, printed back sorted. */
  readonly extra?: Readonly<Record<string, string>>
}

/** Note techniques that are modelled; anything else is kept as `unknown` text. */
export type TabEffect =
  | { readonly kind: 'legato' } // h — hammer-on / pull-off to the next note on the string
  | { readonly kind: 'slide' } // sl
  | { readonly kind: 'bend'; readonly semitones: number; readonly release?: true } // b n / br n
  | { readonly kind: 'vibrato' } // v
  | { readonly kind: 'harmonic' } // nh — natural harmonic
  | { readonly kind: 'palmMute' } // pm
  | { readonly kind: 'letRing' } // lr
  | { readonly kind: 'unknown'; readonly text: string } // kept, warned: `key n…`

/** Canonical order of the modelled effects; `unknown` ones follow, sorted by text. */
export const TAB_EFFECT_ORDER: readonly TabEffect['kind'][] = [
  'legato',
  'slide',
  'bend',
  'vibrato',
  'harmonic',
  'palmMute',
  'letRing',
]

export interface TabNote {
  /** Physical index, 0 = bass. The text writes tab labels (1 = the highest string). */
  readonly string: number
  /** From the capo. A dead note keeps its fret (`x.3` is fret 0). */
  readonly fret: number
  readonly tie?: true
  readonly dead?: true
  readonly ghost?: true
  /** `acc`. */
  readonly accent?: true
  /** `vel N`, 1–127: the exact strength. */
  readonly velocity?: number
  readonly effects?: readonly TabEffect[]
}

/** A beat; `N` — the note of the track's family (`TabNote` for `fretted`). */
export interface SongBeat<N = TabNote> {
  readonly dur: Ticks
  /** Empty — a rest. In the family's order (`fretted`: by string, bass first). */
  readonly notes: readonly N[]
  /** Strummed chord (`bd`/`bu`). */
  readonly brush?: 'down' | 'up'
  /** Pick stroke mark (`sd`/`su`). */
  readonly pick?: 'down' | 'up'
  /** Techniques of a beat of an opaque family, as written (`roll`, `x-acme-swell 2`). */
  readonly effects?: readonly string[]
}

/** A chord symbol over the bar; `null` is `N.C.` (no chord). Printed in INTL ASCII. */
export interface ChordMark {
  /** Offset from the bar start. */
  readonly at: Ticks
  readonly chord: Chord | null
}

/** Dynamics of a bar, softest first; an unmarked section plays `mf`. */
export const DYNAMICS = ['pp', 'p', 'mp', 'mf', 'f', 'ff', 'fff'] as const
export type Dynamic = (typeof DYNAMICS)[number]
export const HAIRPINS = ['cresc', 'dim', 'none'] as const
export type Hairpin = (typeof HAIRPINS)[number]

export interface SongBar<N = TabNote> {
  readonly repeatStart?: true
  /** Total passes through the repeat, 2…16. */
  readonly repeatEnd?: number
  /** Volta: the passes this bar is played on (ascending). */
  readonly ending?: readonly number[]
  /** From this bar to the end of the section (positional rule). */
  readonly meter?: Meter
  readonly tempo?: number
  /** `notation: chart` — the right hand, our micro-notation (`D-DU-UDU`, `pimami`). */
  readonly strum?: string
  /** Swing share of the pendulum pair, 0.5 (straight) … 0.75. */
  readonly swing?: number
  /**
   * A change of key (spelling only): from this bar to the end of the section; `none` —
   * no key from here (what a cut writes where the source had none).
   */
  readonly key?: Key | 'none'
  /** The dynamic from this bar; a section starts at `mf`. */
  readonly dyn?: Dynamic
  /** A hairpin from this bar to the next `dyn` of the section; `none` ends one. */
  readonly hairpin?: Hairpin
  readonly chords?: readonly ChordMark[]
  /** Tab bars: one to four voices; chart bars: none. */
  readonly voices: readonly (readonly SongBeat<N>[])[]
  /** The voice labels (`rh:`), one per voice, when the track declares `voices`. */
  readonly labels?: readonly string[]
  /** Unknown bar attributes: kept, printed back sorted. */
  readonly extra?: Readonly<Record<string, string>>
  /** The words under the bar (`muss`): lines in canonical order. */
  readonly lyrics?: readonly LyricLine[]
}

/** Roles of sections: the page translates the name by role. An unknown role is kept, warned. */
export const SECTION_ROLES: readonly string[] = [
  'intro',
  'verse',
  'pre-chorus',
  'chorus',
  'post-chorus',
  'bridge',
  'interlude',
  'instrumental',
  'solo',
  'riff',
  'theme',
  'variation',
  'break',
  'tag',
  'coda',
  'outro',
]

export interface SongSection<N = TabNote> {
  /** Stable slug: the key of loops and of the practice journal. */
  readonly id: string
  readonly name?: string
  readonly role?: string
  /** Let every note of the section ring (arpeggios). */
  readonly ring?: true
  /** The strum the section starts with (chart). */
  readonly strum?: string
  /** The swing the section starts with. */
  readonly swing?: number
  readonly origin?: SectionOrigin
  readonly bars: readonly SongBar<N>[]
  /** Unknown section attributes (`''` — a bare flag): kept, printed back sorted. */
  readonly extra?: Readonly<Record<string, string>>
}

/** The comments of one element: the lines before it, and the one at the end of its line. */
export interface SongComments {
  /** Comment lines before the element, each from its `#`. */
  before?: string[]
  /** A trailing comment (a bar, a section header, the form line), from its `#`. */
  trailing?: string
}

/** An unknown block (a newer revision's, an `x-…` one): kept verbatim, printed in the head. */
export interface SongExtraBlock {
  /** The block word: lower case, not a keyword. */
  readonly word: string
  /** The rest of the header line, trimmed (may be empty). */
  readonly head: string
  /**
   * Its lines from their first non-blank, trailing blanks trimmed — but a data line `>` is kept whole
   *; blank and comment lines are not kept here (comments: `WorkDoc.comments`).
   */
  readonly lines: readonly string[]
}

export interface SongDoc<N = TabNote> {
  readonly formatVersion: typeof SONG_FORMAT
  readonly id: string
  /** The arrangement of the work this song is: the key of the journal and of `rev`. */
  readonly arrangement: string
  readonly notation: SongNotation
  readonly meta: SongMeta
  /** Quarter notes per minute at the start of every section (also in 6/8). */
  readonly tempo: number
  /** The meter every section starts with. */
  readonly meter: Meter
  readonly key?: Key
  /** One track. */
  readonly track: SongTrack
  readonly sections: readonly SongSection<N>[]
  /** Play order by section id; D.S. and Coda are written out here. */
  readonly form: readonly string[]
  readonly extraBlocks?: readonly SongExtraBlock[]
  /** The layers of words of the work (`muss`): a piece printed as a file declares them. */
  readonly lyrics?: readonly LyricsLayer[]
}

/** Limits on untrusted input: beyond them the text is refused, not played. */
export const SONG_LIMITS: {
  readonly lineLength: number
  readonly voices: number
  readonly repeatPasses: number
  readonly formEntries: number
  readonly playedBars: number
} = {
  /** Code points in one line. */
  lineLength: 2000,
  voices: 4,
  /** `:|xN`. */
  repeatPasses: 16,
  formEntries: 256,
  /** Bars after unrolling repeats and the form. */
  playedBars: 4000,
}

// ---------- the file: a work with arrangements ----------

/** A note on keys (`keyboard`): the sounding pitch as written and its techniques. */
export interface KeyNote {
  readonly pitch: Pitch
  readonly tie?: true
  /** 1 (thumb) … 5. */
  readonly finger?: number
  readonly staccato?: true
  readonly ghost?: true
  /** `acc`. */
  readonly accent?: true
  /** `vel N`, 1–127: the exact strength. */
  readonly velocity?: number
  /** Unknown techniques, as written (`ped`, `x-acme-glide 2`). */
  readonly effects?: readonly string[]
}

/** A note of any family the reader knows; an opaque family's notes are `OpaqueNote`. */
export type WorkNote = TabNote | KeyNote | OpaqueNote

/** Who made an arrangement. */
export type SongReview = 'generated' | 'reviewed' | 'authored'

/** The metadata of the work: the file's `meta` block. */
export interface WorkMeta {
  readonly title: string
  /**
   * The title in other languages (`title-<lang>`): by BCP 47 tag in lower case — `ru`,
   * `es`, `pt-br`.
   */
  readonly titles?: Readonly<Record<string, string>>
  readonly composer?: string
  readonly artist?: string
  /** SPDX id or `public-domain`; mandatory. */
  readonly license: string
  readonly source: string
  /** The works a fragment was cut from (`SONG~ARR@REV`). */
  readonly origin?: readonly SongRef[]
  /** The top of the scale the levels are written in (1…255); absent — the default, 1…5. */
  readonly levelScale?: number
  /** Features that change the meaning, all known to this reader. */
  readonly requires?: readonly string[]
  readonly sourceKind?: string
  readonly sourceLicense?: string
  readonly sourceHash?: string
  /** The program that wrote the file: name, version, profile, seed. */
  readonly tool?: string
  readonly extra?: Readonly<Record<string, string>>
}

/** A layer of words: its language and its own rights. */
export interface LyricsLayer {
  readonly id: string
  readonly name?: string
  /** BCP 47: `ru`, `ru-Latn`, `ru-fonipa`. */
  readonly lang: string
  readonly author?: string
  /** The layer above that this one translates or writes in another script. */
  readonly of?: string
  readonly license: string
  readonly source: string
  readonly status?: SongStatus
  readonly extra?: Readonly<Record<string, string>>
}

/** A line `"` under a bar: its layer, the sounding of the bar (absent — every one), the tokens. */
export interface LyricLine {
  readonly layer: string
  readonly stanza?: number
  readonly tokens: readonly string[]
}

/** The last block: the file is whole; its hash, when written. */
export interface WorkEnd {
  /** `sha256-…` of the head and the arrangement hashes; checked by the reader. */
  readonly hash?: string
}

/** One arrangement: a complete writing of the work for one track. */
export interface Arrangement<N = WorkNote> {
  readonly id: string
  /** The caption (`"Melody and bass"`). */
  readonly name?: string
  /** The id of its `track` block. */
  readonly track: string
  readonly notation: SongNotation
  readonly level?: SongLevel
  /** The arrangement (above in the file) whose skeleton this one repeats. */
  readonly follows?: string
  /** Overrides of the work's defaults (`tempo`/`meter` only without `follows`). */
  readonly key?: Key
  readonly tempo?: number
  readonly meter?: Meter
  readonly arranger?: string
  /** Absent — published. */
  readonly status?: SongStatus
  readonly review?: SongReview
  readonly from?: string
  readonly ops?: readonly string[]
  readonly computed?: readonly string[]
  readonly absent?: readonly string[]
  /** `sha256-…` of the canonical print of this block without the line itself; checked. */
  readonly hash?: string
  readonly extra?: Readonly<Record<string, string>>
  /** Of a follower: only the written sections (the rest are inherited along the chain). */
  readonly sections: readonly SongSection<N>[]
  /** Present iff there is no `follows`. */
  readonly form?: readonly string[]
}

/** The reserved signature block: kept, not verified by `muss 1`. */
export interface WorkSignature {
  readonly alg: string
  readonly keys: Readonly<Record<string, string>>
}

/** The file: `meta`, tracks, arrangements. */
export interface WorkDoc<N = WorkNote> {
  readonly formatVersion: typeof SONG_FORMAT
  readonly id: string
  readonly meta: WorkMeta
  /** The defaults of the arrangements. */
  readonly tempo: number
  readonly meter: Meter
  readonly key?: Key
  readonly tracks: readonly SongTrack[]
  /** In file order: the order of display. */
  readonly arrangements: readonly Arrangement<N>[]
  readonly extraBlocks?: readonly SongExtraBlock[]
  /**
   * Comments by the address of the element they belong to: `meta`, `meta.title`,
   * `t0`, `t0.tuning`, `l0`, `x0`, `x0/2`, `a0`, `a0.level`, `a0/s1`, `a0/s1/b3`, `a0/s1/b3/"`, `a0/form`,
   * `sig`, `end`, `end.hash`, `eof`. Not music: hashes, `rev` and the laws ignore them.
   */
  readonly comments?: Readonly<Record<string, SongComments>>
  readonly lyrics?: readonly LyricsLayer[]
  readonly signature?: WorkSignature
  readonly end?: WorkEnd
}

/** Limits of a `muss` file beyond those of a song. */
export const WORK_LIMITS: {
  readonly bytes: number
  readonly arrangements: number
  readonly tracks: number
  readonly lyrics: number
} = { bytes: 512 * 1024, arrangements: 16, tracks: 8, lyrics: 8 }
