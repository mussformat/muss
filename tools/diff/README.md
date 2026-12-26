# The differential harness: TypeScript ↔ Rust

The corpus says what a reader must do on the cases someone wrote. This harness asks both readers
about many more texts — the corpus, the samples and mutants of them — and fails when they answer
differently. A difference is a bug in one of them (or a gap in the specification): find out which
side follows `spec/`, fix the other, and add a corpus case so every reader is held to it.

## What is compared

For every input, each side prints one JSON line `{ "file": …, "out": [entry, …] }`:

- a text with errors: its issue lines (`LINE:COL:LEN severity code k=v`, as in the corpus);
- a work: its warnings, its canonical print, the facts (arrangement `rev`s and hashes, the file
  hash) and whether the print reads back;
- for every arrangement of a work: the notes in ticks (`toMusic`, `keyboardMusic`), the chart bars,
  and on spans between a few played bars (the ends, a third, a half): `slice` (with and without a
  `ref`), `spanOfOrigin`, `originOf` of every played bar, `repeat`, `concat` of two halves,
  `concatAll`;
- `mix` of the first arrangement with every section (and with the first one) from each other one,
  and the origins of the mix;
- for every arrangement, of any family: its atoms in ticks (`atomMusic`), also with the timeline of
  the first arrangement and, cut short, with its own (stale timelines: bars the song does not have
  are left out), and every bar's attributes
  (`barAttributes`) after the bar before it (or `sectionStart`), after nothing, and after the next bar.

One more entry, `@api`, is no file: both sides answer what does not depend on one — `spellTicks`
over every length to 7680 ticks on eight grids, `spellingTicks` and `tupletTime` over their
arguments, `checkTupletRuns` on 3000 generated voices, `keyFromSignature` from −9 to 9 sharps,
`parsePitch` and `parseKey` on chosen words, roman numerals (every accidental, numeral and suffix, good
and bad, with their chords in all 42 keys), and the instrument registry (`instruments`,
`instrument`, `keyboardRange`). It is reported apart from the files.

A crash on either side is a difference too. The entries are compared as JSON values (`1` and `1.0`
are equal).

| File                                     | What it is                                                     |
| ---------------------------------------- | -------------------------------------------------------------- |
| `ts.mjs`                                 | the TypeScript side; imports the built package (`ts/dist`)     |
| `../../rust/mussformat/examples/diff.rs` | the Rust side (an example: the `muss` tool stays clean)        |
| `mutate.mjs`                             | the deterministic mutator: mutant `index` of `seed`, as bytes  |
| `run.mjs`                                | runs both sides, compares, reports, saves the differing inputs |

## Running it

```sh
(cd ts && npm ci && npm run build)
(cd rust && cargo build --release --example diff --features serde)
node tools/diff/run.mjs --corpus --mutants 3000 --seed 1      # what CI runs
node tools/diff/run.mjs --mutants 100000 --seed 7             # a long local run
```

Options: `--batch B` files per process (500), `--jobs J` batches at a time (half the CPUs),
`--out DIR` (`tools/diff/out`), `--rust BIN`, `--show K` differences described (5).

Half the mutants are rough (characters and tokens inserted or deleted, lines moved, digits changed,
now and then bytes that are not UTF-8): they exercise the issues. Half are gentle (bars, attributes,
repeats and forms of valid works changed): most stay valid, so the algebra runs on them.

## When they differ

`run.mjs` prints the first different entry of the first files and exits 1. Each differing input is
saved in `--out` with both outputs (`NAME.ts.json`, `NAME.rust.json`). To reproduce one mutant
alone:

```sh
node tools/diff/mutate.mjs --seed 1 --index 1520 > m.muss
node tools/diff/ts.mjs m.muss
rust/target/release/examples/diff m.muss
```

The two sides must stay in step: a probe added to one is added to the other, in the same place and
with the same shape.
