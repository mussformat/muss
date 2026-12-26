# Changelog — mussformat (TypeScript)

## Unreleased

- Roman numerals (specification, Appendix E, non-normative): `parseNumeral` (`V7`, `bVII`,
  `iiø7`), `printNumeral`, `hasNumeral`, `scaleDegree` and `chordOfNumeral` (the
  chord of a numeral in a key). Reading and printing of works do not change.
- The grammar's `kit-atom` (the atoms of the reserved family `percussion`) also takes words joined
  by `-`, so the names of the General MIDI drum map (`hi-hat-closed`) fit it. Specification only; no
  reader behaviour changes (`percussion` has no module in version 1).

## 0.3.0

Versions are aligned from here on: the TypeScript package and the Rust crate share the minor
version (the same shared API and format), and each has its own patches. There is no 0.2.0 of the
TypeScript package.

The API that producers of `muss` (converters, editors) had to rebuild from private parts; the Rust
crate (0.3.0) has the same, and the differential harness holds the two equal. Reading and printing do
not change.

- `spellTicks(length, { at, unit })`: a length in ticks as tied durations the format spells, in time
  order — one piece when the length is allowed; else cut at the grid lines it crosses, each stretch in
  its fewest pieces (then the fewest tuplets, longest first), plain durations only on the plain
  lattice; `undefined` when nothing spells it or the length is over `SPELL_LIMIT` (64 whole notes). `checkTupletRuns(durs)`:
  the rule "tuplets in whole groups" (§5.6). `spellingTicks` (now `undefined` for a value not in
  `NOTE_VALUES` or dots other than 0, 1, 2), `tupletTime`, `TUPLETS`, `NOTE_VALUES` are exported.
- `keyFromSignature(sharps, minor)`: the key of a MIDI key signature, the inverse of `keySignature`.
  `parseKey`, `parsePitch`, `parseMeter`, `printKey`, `printPitch`, `printMeter` are exported.
- `barAttributes(before, ctx)`, `applyBarAttributes(bar, attrs)` (replaces a bar's context attributes
  and clears those not given) and `sectionStart(doc, section)`: the inverse of `barContexts` — the
  fewest attributes a bar writes so that, read after `before`, it means `ctx` (`undefined` when no bar
  can: a strum or a swing in effect is never unset).
- `atomMusic(doc, timeline?)`: the atoms of a song of any family in ticks, opaque families (drums)
  included; a played bar of the timeline the song does not have is left out. `toMusic` and
  `keyboardMusic` are unchanged.
- The instrument registry, non-normative (`spec/instruments.json`, specification Appendix C):
  `instrument(id)`, `instruments()`, `tuningOf`, `midiRange`. Built into the package; the JSON files
  ship in its `spec/`. Readers do not use it; `keyboardRange` (the range the reader checks) is
  exported.

## 0.1.2

- An opaque family's single-note beat with beat techniques (`(hi){x-acme-swell}`) prints as a group of
  one. It printed `hi`, losing the techniques; in the note's braces they would read back as the note's.
  The corpus case `valid/opaque-one-note-group` pins the print; found by the Rust reader's property
  tests.

## 0.1.1

Fixes found by the Rust port and the differential harness; each has a test, and those a reader
reports have a corpus case.

- Names of the author that are also names of `Object.prototype` (`constructor`, `toString`, …) are
  no longer taken as known: such a section or bar attribute is `unknown-attribute`, such an effect
  is `unknown-effect` and printed back, `hash: constructor-…` is `unsupported-hash`, and
  `instrument: constructor` has no keyboard range.
- Durations and tuplets with a leading zero (`:08`, `:8/03`) are refused (`bad-duration`,
  `bad-tuplet`), as the grammar always said; they used to be read as `:8` and `:8/3`.
- `parseChord` reports error positions in code points, as the specification says (a character
  outside the Basic Multilingual Plane counted 2).
- A chord mark is read as the symbol exactly: whitespace other than blanks inside the brackets
  (NBSP, U+3000, U+FEFF, …) is `bad-chord`, where `[\u00a0C]` read as C and the error of
  `[\u00a0Cx]` stood one column too far left.
- `mix` takes its choices as pairs or a `Map` (`MixChoice`), in the caller's order, the last choice
  of a section winning; a section named `constructor` no longer throws.
- The origin source cache is keyed on the whole reference, the arrangement included.
- The notes in ticks skip the notes of another family: a beat left without notes rests.
- The repository is laid out by language: the package lives in `ts/`; the specification and the
  license are copied into the package when it is packed.

## 0.1.0

The first release.
