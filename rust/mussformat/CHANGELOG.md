# Changelog — mussformat (Rust)

## Unreleased

- Roman numerals (specification, Appendix E, non-normative): `parse_numeral` (`V7`, `bVII`,
  `iiø7`), `print_numeral`, `has_numeral`, `scale_degree` and `chord_of_numeral` (the
  chord of a numeral in a key). Reading and printing of works do not change.

## 0.3.1

- `exports_to_midi(track)`: whether the notes of a track are exported to MIDI (`fretted`, `keyboard`).
  The export asks the same function, so a tool that offers it cannot promise what it does not do. The
  files written do not change.
- The specification names `NOASSERTION` for a `license` that is not known (an imported file). Readers do
  not validate the value, as before.
- The grammar's `kit-atom` (the atoms of the reserved family `percussion`) also takes words joined
  by `-`, so the names of `spec/gm-drums.json` fit it; a test holds every name to the rule.
  Specification only; no reader behaviour changes (`percussion` has no module in version 1).

## 0.3.0

The API that producers of `muss` (converters, editors) had to rebuild from private parts. Every item
but the MIDI ones is also in the TypeScript package (0.3.0; the two share the minor version from here on), and the differential harness holds the
two equal. Reading and printing do not change.

- `spell_ticks(length, SpellGrid { at, unit })`: a length in ticks as tied durations the format
  spells, in time order — one piece when the length is allowed; else cut at the grid lines it crosses,
  each stretch in its fewest pieces (then the fewest tuplets, longest first), plain durations only on
  the plain lattice; `None` when nothing spells it or the length is over `SPELL_LIMIT` (64 whole
  notes).
  `check_tuplet_runs(durs)` (`IncompleteTuplet`): the rule "tuplets in whole groups" (§5.6), the one the
  reader reports as `incomplete-tuplet`. `spelling_ticks` (now `const`, and `None` for a value not in
  `NOTE_VALUES` or more than two dots), `tuplet_time`, `TUPLETS`, `NOTE_VALUES` are exported at the
  root. The table of spellings is built at compile time.
- `key_from_signature(sharps, minor)`: the key of a MIDI key signature, the inverse of
  `key_signature`. `parse_key`, `parse_pitch`, `parse_meter`, `print_key`, `print_pitch`,
  `print_meter` are exported at the root.
- `bar_attributes(before, ctx)` (`BarAttributes`, with `apply`, which replaces a bar's context
  attributes and clears those not given) and `section_start(doc, section)`: the
  inverse of `bar_contexts` — the fewest attributes a bar writes so that, read after `before`, it means
  `ctx` (`None` when no bar can: a strum or a swing in effect is never unset).
- `atom_music(doc, timeline)` (`AtomNote`): the atoms of a song of any family in ticks, opaque families
  (drums) included — onset, duration, voice, the atom and its techniques as written, the beat's
  techniques, the sounding pitch where the family gives one; a played bar of the timeline the song
  does not have is left out. `to_music` and `keyboard_music` are unchanged.
- The instrument registry, non-normative: `spec/instruments.json` (shape:
  `spec/instruments.schema.json`; specification Appendix C) — guitars (6, 7, 12 strings; tunings
  `standard`, `drop-d`, `eb-std`, `d-std`, `drop-c`, `open-g`, `dadgad`), basses (4, 5, 6 strings),
  ukulele, `piano-88`, `piano-61`. `instrument(id)`, `instruments()`, `Instrument`, `Tuning`
  (`default_tuning`, `tuning`, `midi_range`). Built into the crate; the JSON files ship in the crate's
  `spec/`. Readers do not use it; `keyboard_range` (the range the reader checks) is exported.
- MIDI: `smf_notes(&smf)` (`SmfNote`) pairs note-ons with note-offs, first in, first out per channel
  and key (rule in §19.2); `gm_drum(key)`, `gm_drum_key(name)`, `GM_DRUMS`: the General MIDI drum map,
  non-normative (`spec/gm-drums.json`, Appendix D); `MIDI_ERROR_CODES` and `MidiErrorCode::describe`.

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
