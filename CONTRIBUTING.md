# Contributing

This repository holds the `muss` music format: its specification, grammar, codes, conformance corpus
and readers (TypeScript today; others are planned).

- **English only.** The specification, comments, messages, commit messages and test data are in
  English.
- **The contract first.** A change of the format changes the specification, the grammar, `codes.json`
  and the corpus in the same pull request as every reader. A reader is conformant when it passes the corpus.
- **Compatibility.** Inside `muss 1` a reader keeps what it does not know: unknown keys, attributes,
  techniques and blocks are kept and printed back. What changes time, pitch or structure goes behind
  `requires:` or a new major version.
- **Codes grow.** A new code gets `since`; a consumer must accept a code it does not know. Every code
  has a corpus case.

Commit messages: one line, imperative, in English.
