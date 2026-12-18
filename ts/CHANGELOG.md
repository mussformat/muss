# Changelog — mussformat (TypeScript)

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
