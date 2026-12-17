# mussformat — Rust

A reader of the [`muss`](https://github.com/mussformat/muss) music format in Rust, ported from the
TypeScript reference reader. It passes the "reader and algebra" level of the conformance corpus:
read, check and print a work, its hashes and skeleton `rev`, the timeline and the notes in ticks
(`to_music`, `keyboard_music`), and — with the `algebra` feature (default) — the song algebra
(`slice`, `concat`, `concat_all`, `repeat_song`, `empty_song`, `mix`, `origin_of`,
`span_of_origin`).

Features: `std` (default; without it the crate needs only `alloc`), `nfc` (default), `algebra`
(default), `serde`, `cli`.

License: MIT.
