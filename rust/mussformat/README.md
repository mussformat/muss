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
