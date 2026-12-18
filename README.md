# muss

**muss** is a plain-text format for music that people learn to play: tablature and notes for fretted
and keyboard instruments, chord charts with strumming patterns, lyrics, several difficulty levels of
one piece in one file — and an algebra to cut and join pieces of songs without losing their meaning.

```
muss 1

meta
  id: ode-to-joy
  title: Ode to Joy
  composer: Ludwig van Beethoven
  license: CC-BY-4.0
  source: Symphony No. 9, finale (1824), public domain; own arrangement
  tempo: 100
  meter: 4/4
  key: D major

track guitar
  family: fretted
  instrument: guitar-6-std
  tuning: E2 A2 D3 G3 B3 E4

arrangement melody "Melody"
  track: guitar
  level: 1
section theme "Theme" role=theme
|: dyn=mf :4 2.1 2.1 3.1 5.1
| :4 5.1 3.1 2.1 0.1 # fret.string — string 1 is the thinnest
| :4 3.2 3.2 0.1 2.1
| ending=1 :4. 2.1 :8 0.1 :2 0.1 :|
| ending=2 :4. 0.1 :8 3.2 :2 3.2
form theme

arrangement chords "Chords"
  track: guitar
  notation: chart
  follows: melody
section theme strum=D-DU-UDU
|: [D]
| [A]
| [D]
| ending=1 [D] [A] :|
| ending=2 [A] [D]
```

- **One file, one piece of music.** Arrangements for different instruments and levels live together;
  `follows:` makes an arrangement share the structure (sections, bars, repeats, meter, tempo) of
  another, and a reader checks that skeleton.
- **Readable and diff-friendly.** One bar per line, a canonical print that is a fixed point, comments
  kept where they were written.
- **Strict where it matters.** Every error has a code, a line and a column; a reader keeps what it
  does not know (unknown keys, techniques, blocks) and prints it back.
- **Integrity.** Optional SHA-256 hashes of each arrangement and of the file.
- **An algebra of songs.** A piece of a song is a song: `slice`, `concat`, `repeat` keep the meaning
  (meter, tempo, dynamics, key in effect) and obey laws checked by property tests.

## Status

`muss 1` — the first version of the format; the specification and the corpus are being prepared for
their first release. The file header `muss 1` will not change; the specification and the readers are
versioned separately.

## What is here

| Path | What |
| --- | --- |
| [`spec/muss.md`](spec/muss.md) | the specification |
| [`spec/muss.ebnf`](spec/muss.ebnf) | the grammar |
| [`spec/codes.json`](spec/codes.json) | every error and warning code a reader reports |
| [`spec/instruments.json`](spec/instruments.json) | the instrument registry, non-normative (readers do not resolve instrument ids): ids, strings, frets, tunings, ranges ([schema](spec/instruments.schema.json)) |
| [`spec/gm-drums.json`](spec/gm-drums.json) | the General MIDI drum map, non-normative: keys 35–81 and their names |
| [`corpus/`](corpus/README.md) | the conformance corpus: a reader in any language passes it |
| [`samples/`](samples/) | sample works |
| [`ts/`](ts/README.md) | the reference reader in TypeScript — npm [`mussformat`](https://www.npmjs.com/package/mussformat) |
| [`rust/`](rust/mussformat/README.md) | the reader in Rust — crate `mussformat`, MIDI export and reading, and the `muss` command line tool |
| [`tools/diff/`](tools/diff/README.md) | the differential harness: TypeScript and Rust on the same inputs |
| [`tools/registry/`](tools/registry/gen.mjs) | writes the registries of `spec/` into the readers' tables |

Readers in Python and Go are planned, in `python/` and `go/`; each passes the same corpus.

## Conformance

A reader is conformant at one of two levels:

- **reader** — `corpus/valid` and `corpus/invalid`: the canonical print, the warnings and errors, the
  skeleton `rev` and the hashes, byte for byte;
- **reader + algebra** — also `corpus/algebra`: `slice`, `concat` and `repeat` give the expected songs.

| Implementation | Level |
| --- | --- |
| TypeScript (`ts/`) | reader + algebra |
| Rust (`rust/`) | reader + algebra |

## TypeScript

```ts
import { parseWork, printWork, arrangement } from 'mussformat'

const result = parseWork(text)
if (!result.ok) {
  for (const issue of result.issues) console.log(`${issue.line}:${issue.col} ${issue.code}`)
} else {
  const song = arrangement(result.work, 'melody')! // one arrangement as a song
  console.log(printWork(result.work)) // the canonical text
}
```

No runtime dependencies; ES modules; types included. More in [`ts/README.md`](ts/README.md).

## License

The specification, the grammar, the codes, the corpus and the code: [MIT](LICENSE). Each sample work
in `samples/` states its own license in its `license:` key (CC BY 4.0 or CC0).
