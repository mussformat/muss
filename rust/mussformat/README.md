# mussformat — Rust

A reader of the [`muss`](https://github.com/mussformat/muss) music format in Rust, ported from the
TypeScript reference reader. It passes the "reader and algebra" level of the conformance corpus:
read, check and print a work, its hashes and skeleton `rev`, the timeline and the notes in ticks
(`to_music`, `keyboard_music`), and — with the `algebra` feature (default) — the song algebra
(`slice`, `concat`, `concat_all`, `repeat_song`, `empty_song`, `mix`, `origin_of`,
`span_of_origin`). With the `midi` feature (default): Standard MIDI Files and the export of a song to
MIDI.

Features: `std` (default; without it the crate needs only `alloc`), `nfc` (default), `algebra`
(default), `midi` (default), `serde`, `cli`.

## Reading a work

```rust
use mussformat::{WorkParseOptions, WorkPrintOptions, arrangement, parse_work, print_work};

let text = "muss 1\n\nmeta\n  id: tiny\n  title: Tiny\n  composer: Example\n  license: CC0-1.0\n  source: an example\n  tempo: 100\n  meter: 4/4\n\ntrack guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement tab\n  track: guitar\nsection a\n| :4 0.6 0.5 0.4 0.3\nform a\n";
match parse_work(text, &WorkParseOptions::default()) {
    Err(issues) => {
        for issue in &issues {
            println!("{}", issue.line_text()); // LINE:COL:LEN severity code k=v
        }
    }
    Ok(parsed) => {
        let song = arrangement(&parsed.work, "tab").expect("an arrangement of the work");
        assert_eq!(song.sections.len(), 1);
        print!("{}", print_work(&parsed.work, &WorkPrintOptions::default())); // the canonical text
    }
}
```

Errors are data: every issue has a code, a line, a column and a length in code points, as the
corpus lists them. The crate is `no_std` with `alloc` when built without the `std` feature; without
the `nfc` feature, pass the host's normalization in `WorkParseOptions::normalize`.

## Writing `muss`: helpers for producers

A converter or an editor that builds a work needs what the reader knows. Every helper is also in the
TypeScript package, and the differential harness holds the two equal.

```rust
use mussformat::{
    SpellGrid, atom_music, bar_attributes, bar_contexts, check_tuplet_runs, instrument,
    key_from_signature, print_key, section_start, spell_ticks,
};

// A note of 2400 ticks from the second eighth of a 4/4 bar, tied on the beats: 8 ~ 4 ~ 4.
assert_eq!(spell_ticks(2400, SpellGrid { at: 480, unit: 960 }), Some(vec![480, 960, 960]));
// Tuplets come in whole groups (§5.6): three triplet eighths make a group, two do not.
assert!(check_tuplet_runs(&[320, 320, 320]).is_none());
assert!(check_tuplet_runs(&[320, 320, 960]).is_some());
// A MIDI key signature: three flats, major.
assert_eq!(print_key(key_from_signature(-3, false).unwrap()), "Eb major");
// The registry (non-normative): a bass and its tuning.
let bass = instrument("bass-4-std").unwrap();
assert_eq!(bass.default_tuning().unwrap().pitches.len(), 4);
# let _ = (atom_music, bar_attributes, bar_contexts, section_start);
```

- `spell_ticks(length, grid)` cuts a length into tied durations the format spells: one piece when the
  length is allowed, else cut at the grid lines it crosses, each stretch in its fewest pieces (plain
  durations only on the plain lattice). `check_tuplet_runs(durs)` is the rule "tuplets in whole groups";
  `spelling_ticks`, `tuplet_time`, `TUPLETS` and `NOTE_VALUES` are public.
- `key_from_signature(sharps, minor)`, `parse_key`, `parse_pitch`, `parse_meter` and their printers.
- `bar_attributes(before, ctx)` is the inverse of `bar_contexts`: the fewest attributes a bar writes so
  that, read after `before` (the bar before it, or `section_start(doc, section)`), it means `ctx`;
  `BarAttributes::apply` writes them on a bar, clearing the context attributes they leave out.
- `atom_music(doc, timeline)`: every atom of a song of any family, opaque ones (drums) included, with its
  onset and duration in ticks, voice, techniques and the sounding pitch where the family gives one.
- `instrument(id)`, `instruments()`: the non-normative registry `spec/instruments.json` (strings, frets
  and named tunings of fretted instruments, the range of keyboards), built into the crate and shipped
  in its `spec/`. Readers do not use it; `keyboard_range` is the one range the reader checks.

## MIDI

MIDI is outside the format; what the export maps to what is fixed in the specification, section 19
"MIDI (outside the format)".

```rust
use mussformat::{
    CORE_FAMILIES, MidiExportOptions, WorkParseOptions, arrangement, parse_work, read_smf,
    song_to_smf, write_smf,
};

let text = "muss 1\n\nmeta\n  id: tiny\n  title: Tiny\n  composer: Example\n  license: CC0-1.0\n  source: an example\n  tempo: 100\n  meter: 4/4\n\ntrack guitar\n  family: fretted\n  instrument: guitar-6-std\n  tuning: E2 A2 D3 G3 B3 E4\n\narrangement tab\n  track: guitar\nsection a\n|: :4 0.6 0.5 0.4 0.3 :|\nform a\n";
let work = parse_work(text, &WorkParseOptions::with_families(CORE_FAMILIES))
    .expect("a valid work")
    .work;
let song = arrangement(&work, "tab").expect("the arrangement");
// Format 1, 960 ticks per quarter: a conductor track and the notes, the repeat played twice.
let smf = song_to_smf(&song, &MidiExportOptions::default()).expect("a song with a timeline");
let bytes = write_smf(&smf); // canonical bytes: no running status
assert_eq!(read_smf(&bytes), Ok(smf.clone()));
let onsets = smf.tracks[1].events.iter().filter(|e| e.kind.is_note_on()).count();
assert_eq!(onsets, 8);
```

- `read_smf(bytes)` reads format 0, 1 and 2 with a division in ticks per quarter into `Smf { format,
  division, tracks: [Track { events: [Event { tick, kind }], end }] }`, ticks absolute. Errors are data:
  `MidiError { code, offset }`. It never panics and never allocates by a length a header claims; the
  limits (`SMF_LIMITS`, or `read_smf_with`) bound the bytes, tracks and events.
- `write_smf(&smf)` writes canonical bytes: one model, one byte string; `read_smf(&write_smf(x)) == x`
  for a valid `x`.
- `song_to_smf(&song, &options)` plays one arrangement: repeats and voltas unrolled, ties merged; tempo,
  meter, key and section markers on the conductor track; velocities from dynamics, `acc`, `g` and `vel`;
  charts strummed on a voicing of each chord. `songs_to_smf` puts arrangements that sound together on
  their own tracks and channels.
- `smf_json(&smf)` prints the model as JSON, as `muss smf --json` does.
- `smf_notes(&smf)` pairs note-ons with note-offs (first in, first out per channel and key; velocity
  0 ends a note; a note still sounding ends at its track's End of Track): the notes in ticks.
- `gm_drum(key)` names a General MIDI percussion key (`kick`, `snare`, `hi-hat-closed`; the
  non-normative `spec/gm-drums.json`), `gm_drum_key(name)` the other way.
- `MIDI_ERROR_CODES` lists the reader's codes; `MidiErrorCode::describe` gives each in English words.
- For a tool that builds `muss` from MIDI: `spell_midi(number, key)` spells a note number in a key,
  `sort_beat_notes(families, family, notes)` puts a beat's notes in the order the reader gives.

## The `muss` command line tool

With the `cli` feature (`cargo install mussformat --features cli`):

```sh
muss check song.muss other.muss   # FILE:LINE:COL:LEN severity code k=v — exit 1 on errors
muss fmt song.muss                # the canonical text on stdout
muss fmt --write *.muss           # rewrite in place; --check: exit 1 if a file is not canonical
muss hash song.muss               # the arrangement revs and hashes and the file hash
muss check --json - < song.muss   # --json on every command; `-` is the standard input
muss midi song.muss -o song.mid   # the first arrangement as MIDI; --arrangement ID picks one
muss midi --json song.muss        # the exported model as JSON
muss smf --json song.mid          # read a MIDI file: the model as JSON
```

License: MIT.
