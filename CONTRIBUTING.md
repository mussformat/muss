# Contributing

This repository holds the `muss` music format: its specification, grammar, codes, conformance corpus
and its readers: TypeScript in `ts/`, Rust in `rust/` (Python and Go are planned).

- **English only.** The specification, comments, messages, commit messages and test data are in
  English.
- **The contract first.** A change of the format starts with the specification, the grammar,
  `codes.json` and a corpus case, and changes every reader in the same pull request. CI fails when a
  reader does not pass the corpus.
- **Compatibility.** Inside `muss 1` a reader keeps what it does not know: unknown keys, attributes,
  techniques and blocks are kept and printed back. What changes time, pitch or structure goes behind
  `requires:` or a new major version.
- **Codes grow.** A new code gets `since`; a consumer must accept a code it does not know. Every code
  has a corpus case.

## Running the readers

```sh
(cd ts && npm ci && npm run coverage)                   # TypeScript: unit tests and the corpus
(cd rust && cargo test --all-features)                  # Rust: unit tests and the corpus
# Both readers agree (tools/diff/README.md); the harness runs the built readers:
(cd ts && npm run build)
(cd rust && cargo build --release --example diff --features serde)
node tools/diff/run.mjs --corpus --mutants 3000 --seed 1
```

The MIDI files of `corpus/midi/` are also read by mido, an independent reader: see
[`tools/midi-mido/README.md`](tools/midi-mido/README.md).

## Versions

The TypeScript package and the Rust crate share the **minor** version: the same minor means the same
shared API and the same format (the MIDI module is in Rust only for now). New shared API raises the
minor version of both at once; a fix in one reader raises only its patch version. The file header
`muss 1` is the format's own version and does not follow the packages.

Commit messages: one line, imperative, in English.
