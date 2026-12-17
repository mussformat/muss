# Changelog — mussformat (Rust)

## 0.1.0

The first release: a port of the TypeScript reference reader `mussformat@0.1.1`, passing the whole
conformance corpus at the "reader + algebra" level.

- Read, check and print a `muss 1` work (`parse_work`, `print_work`), comments kept and printed back;
  every issue as data with its code, line, column and length in code points.
- The projection of an arrangement (`arrangement`, `chain_of`, `embed`), the skeleton `rev`, SHA-256
  hashes (`work_hashes`, `with_hashes`).
- The timeline and the notes in ticks (`song_timeline`, `to_music`, `chart_music`, `tab_music`,
  `keyboard_music`); the families `fretted` and `keyboard`, a host can add its own (`SongFamily`).
- With the `algebra` feature (default): `Span`, `Spot`, `slice`, `concat`, `concat_all`,
  `repeat_song`, `empty_song`, `mix`, `origin_of`, `span_of_origin`.
- `no_std` with `alloc`; NFC with the `nfc` feature (default) or the host's normalization; `serde`
  for the model and spans; the `muss` command line tool with the `cli` feature (`check`, `fmt`,
  `hash`, `--json`).
- As `mussformat@0.1.1` does, a chord mark is the symbol exactly: whitespace other than blanks
  inside the brackets is `bad-chord` (`parse_chord` itself still trims its input).
- `Pitch` is `#[non_exhaustive]` (build it with `Pitch::new`): a deviation in cents can join it
  when the format gives `requires: microtones` a meaning.
