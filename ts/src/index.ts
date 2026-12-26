/**
 * The `muss` music format (MIT): read, check and print a work, its hashes and skeleton, the song
 * algebra (slice, concat, repeat, mix, origins), the timeline and the notes in ticks; the music model
 * and the theory it needs (pitches, keys, chords in INTL, meters, tempo, ticks).
 *
 * `repeat` and `empty` of songs are `repeatSong` and `emptySong`, apart from `Music`'s; the step of
 * a strum pattern is `PatternStep`, apart from a pitch's `Step`.
 */
export type { Alter, Pitch, PitchClass, Step } from './theory/pitch'
export {
  chroma,
  midi,
  pitchClassOf,
  samePitchClass,
  sameSounding,
  sameWritten,
  sharpSpelling,
  STEPS,
} from './theory/pitch'
export type { Interval } from './theory/interval'
export {
  addIntervals,
  between,
  interval,
  negate,
  respell,
  sameInterval,
  transposePitch,
  transposePitchClass,
  UNISON,
} from './theory/interval'
export type { Key } from './theory/key'
export { intervalInKey, keyFromSignature, keySignature, sameKey } from './theory/key'
export type { ChordTypeId, ChordTypeRow } from './theory/chord-types'
export { CHORD_TYPES, chordType, isChordTypeId } from './theory/chord-types'
export type { Chord } from './theory/chord'
export { chordIntervals, chordTones, isSpellable, sameChord, transposeChord } from './theory/chord'
export type { Dialect } from './theory/dialects'
export { INTL, LETTERS } from './theory/dialects'
export type { ParseError, ParseErrorCode, ParseResult, PrintOptions } from './theory/symbol'
export { parseChord, printChord, printNote, qualitySymbol } from './theory/symbol'
export { chordFromId, chordToId, rootToId } from './theory/chord-id'
export type {
  Degree,
  Numeral,
  NumeralError,
  NumeralErrorCode,
  NumeralResult,
} from './theory/numeral'
export {
  chordOfNumeral,
  hasNumeral,
  parseNumeral,
  printNumeral,
  scaleDegree,
} from './theory/numeral'
export type { Ticks } from './time/ticks'
export type { Swing, TempoMap, TempoPoint } from './time/tempo'
export {
  checkTempoMap,
  scaleTempo,
  secondsAt,
  swingTick,
  tempoAt,
  tempoMap,
  ticksAt,
} from './time/tempo'
export type { BarPosition, Meter, MeterChange, MeterMap, MeterPoint, Pulse } from './time/meter'
export {
  barAt,
  barStart,
  barTicks,
  checkMeter,
  COMMON_TIME,
  constantMeter,
  isMeter,
  meterAt,
  meterMap,
  pulse,
  sameMeter,
} from './time/meter'
export { dotted, EIGHTH, HALF, PPQ, QUARTER, SIXTEENTH, tuplet, WHOLE } from './time/ticks'
export type { Control, Music } from './music/music'
export { duration, mapMusic, mark, note, par, repeat, rest, seq, transpose } from './music/music'
export type { MusicEvent, Performance, PerformOptions, Section, Transposer } from './music/perform'
export { perform } from './music/perform'
export type {
  Atom,
  BarGrid,
  Pattern,
  PatternError,
  PatternErrorCode,
  PatternIssue,
  PatternResult,
  Step as PatternStep,
} from './patterns/notation'
export { parsePattern, printPattern, VELOCITY } from './patterns/notation'
export type { HandStroke } from './patterns/pendulum'
export { alignedUnit, handDirection, PENDULUM_UNITS, pendulumUnit } from './patterns/pendulum'
export type {
  ChordMark,
  SectionOrigin,
  SongBar,
  SongBeat,
  SongDoc,
  SongExtraBlock,
  SongNotation,
  SongLevel,
  SongMeta,
  SongRef,
  SongSection,
  SongStatus,
  SongTrack,
  TabEffect,
  TabNote,
  Arrangement,
  KeyNote,
  LyricsLayer,
  LyricLine,
  WorkDoc,
  WorkMeta,
  WorkNote,
  Dynamic,
  Hairpin,
  SongComments,
} from './song/types'
export {
  DYNAMICS,
  HAIRPINS,
  SECTION_ROLES,
  SONG_FORMAT,
  SONG_LIMITS,
  TAB_EFFECT_ORDER,
  WORK_LIMITS,
} from './song/types'
export type {
  SongIssue,
  SongIssueArgs,
  SongIssueCode,
  SongResult,
  SongSeverity,
} from './song/codes'
export { SONG_ISSUE_CODES, SONG_ISSUE_TABLE } from './song/codes'
export type { DurationSpelling, IncompleteTuplet, SpellGrid } from './song/durations'
export {
  ALLOWED_DURATIONS,
  checkTupletRuns,
  durationSpelling,
  NOTE_VALUES,
  printDuration,
  SPELL_LIMIT,
  spellingTicks,
  spellTicks,
  TUPLETS,
  tupletTime,
} from './song/durations'
export { parseKey, parseMeter, parsePitch, printKey, printMeter, printPitch } from './song/values'
export type { SongPath, SongProblem } from './song/check'
export { checkSong } from './song/check'
export { describeIssue, SONG_ISSUE_WORDS } from './song/describe'
export type {
  BarAttributes,
  BarContext,
  PlayedBar,
  PlayStep,
  RepeatGroup,
  SectionSpan,
  SongTimeline,
} from './song/timeline'
export {
  applyBarAttributes,
  barAttributes,
  barContexts,
  playedBarAt,
  repeatGroups,
  sectionStart,
  songTimeline,
  toDocTick,
  toPerfTicks,
  unroll,
} from './song/timeline'
export type { ChartMusic, ChordRef, NoteRef, SongChord, SongMusic, SongNote } from './song/to-music'
export { toMusic } from './song/to-music'
export type { AtomNote } from './song/atom-music'
export { atomMusic } from './song/atom-music'
export type { Span, Spot } from './song/span'
export { spanOfBars, spanOfEntries, spotAt, spotIndex, whole } from './song/span'
export type { ConcatError, ConcatResult } from './song/algebra'
export { concat, concatAll, empty as emptySong, repeat as repeatSong, slice } from './song/algebra'
export type { OriginSpan, SongPlace, SongSource } from './song/origin'
export { originOf, spanOfOrigin } from './song/origin'
export type { WorkParseOptions, WorkResult } from './song/parse-work'
export { parseWork, withHashes, workHashes } from './song/parse-work'
export type { PrintOptions as WorkPrintOptions } from './song/print-work'
export { printWork } from './song/print-work'
export { arrangement, chainOf, embed, skeletonRev } from './song/project'
export type { MixChoice, MixError, MixResult } from './song/mix'
export { mix } from './song/mix'
export type { FamilyRegistry } from './song/read'
export { DEFAULT_FAMILIES } from './song/read'
export type { SongFamily } from './song/family'
export { CORE_FAMILIES } from './song/families/core'
// The families' music: what a reader and a player of the format need.
export { FRETTED } from './song/families/fretted'
export { pitchOf } from './song/families/fretted-pitch'
export { chartBars, chartMusic, tabMusic } from './song/families/fretted-music'
export type { ChartBar } from './song/families/fretted-music'
export { KEYBOARD, keyboardRange, keyPitchOf } from './song/families/keyboard'
export { keyboardMusic } from './song/families/keyboard-music'
export type { Stroke, StringTarget } from './fretted/stroke'
export type { NoteStrength } from './song/family'
export type { ExtensionData, ExtensionFault } from './song/extension'
export { decodeBase64, extensionData, extensionFault } from './song/extension'
export type { Instrument, Tuning } from './instruments'
export { instrument, instruments, midiRange, tuningOf } from './instruments'
