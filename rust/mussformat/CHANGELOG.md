# Changelog — mussformat (Rust)

## 0.2.0

MIDI, outside the format, with the feature `midi` (default; `no_std` with `alloc`):

- `read_smf`, `read_smf_with`: a Standard MIDI File (format 0, 1, 2; ticks per quarter) into a small
  model, `Smf`, `Track`, `Event`, `EventKind`, with absolute ticks: running status, note-on with
  velocity 0, every channel message, system exclusive and escape as data, meta events (tempo, time and
  key signature typed, text as bytes, others as data), unknown chunks skipped. Errors are data
  (`MidiError`: a code and a byte offset); limits on bytes, tracks and events (`SmfLimits`); no panic, no
  allocation by a claimed size.
- `write_smf`: the canonical writer (no running status); `read_smf(&write_smf(x)) == x` for a valid
  model.
- `song_to_smf`, `songs_to_smf`, `MidiExportOptions`, `default_program`: a song played into a format 1
  file at 960 ticks per quarter — the conductor track (title, time and key signatures, tempos, section
  markers), the notes in play order with repeats and voltas unrolled, ties merged, velocities from the
  dynamics, `acc`, `g` and `vel`; charts strummed on a voicing of each chord. The mapping is in the
  specification, section 19. `MidiExportError`: no timeline, no song, more songs than channels, notes
  that do not perform.
- `smf_json`: the model as JSON; serde for the model with the `serde` feature (the same document).
- The `muss` tool: `muss midi FILE -o OUT [--arrangement ID]...` (or `--json`) and `muss smf [--json]
  FILE`. The `cli` feature now requires `midi`.
- The corpus `corpus/midi/`: the export of every sample and of a selection of valid works byte for byte,
  hand-made files read into the model, invalid files with their codes.

Fixed, in both readers (TypeScript 0.1.2): an opaque family's single-note beat with beat techniques
(`(hi){x-acme-swell}`) prints as a group of one; it printed `hi`, losing the techniques, so the print
was not a fixed point. The corpus case `valid/opaque-one-note-group` pins it.

For tools that build `muss` from MIDI:

- `spell_midi(number, key)`: a MIDI note number as a spelled `Pitch`, octave included — the key's
  scale spelling (the signature's accidentals, the raised seventh in minor), other notes with sharps
  in a key of sharps or none and with flats in a key of flats; sharps without a key.
  `midi(spell_midi(n, k)) == n`.
- `SongFamily::order_notes` and `sort_beat_notes(families, family, notes)`: the canonical order of a
  beat's notes, the one the reader gives and the printer writes (`fretted` by string from the bass,
  `keyboard` by sounding pitch; an opaque family as written). The family modules order their beats
  through it.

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
