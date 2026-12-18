# MIDI cases

MIDI is outside the format (`spec/muss.md`, section 19): these cases hold tools that export `muss` to
MIDI and read Standard MIDI Files to one behaviour. The Rust crate runs them
(`rust/mussformat/tests/midi.rs`); the TypeScript package does not implement MIDI yet. The files are
binary and stored byte for byte.

## `export.json` and `export/` — a song played into MIDI

`export.json` lists works (paths from the repository root): every sample of `samples/` and a selection
of `corpus/valid/`. For every arrangement `ARR` of a work `WORK.muss`, `export/WORK.ARR.mid` is the
export with the default options (format 1, 960 ticks per quarter, a conductor track and a track of
notes on channel 0, the program of the track's family), written by the canonical writer, byte for byte.

What the works cover:

| Work | Cases |
| --- | --- |
| `samples/a-guitar-levels`, `ode-to-joy`, `last-tram-home`, `rust-and-salt` | tab levels, a melody with a bass, chords in a tab, charts with strum and picking patterns, repeats with voltas, several sections and markers |
| `samples/b-piano-hands`, `corpus/valid/piano-ode-in-three-levels` | keyboard hands as voices, program 0 |
| `samples/c-drums-seam`, `samples/d-flute-seam` | families without a module: the conductor and a note track without notes, no program |
| `durations-and-tuplets` | dotted values and tuplets in ticks |
| `dynamics-and-strength` | `dyn=`, `acc`, `g`, `vel N`, a key change |
| `effects` | dead notes (short), harmonics and bends (sounding pitch), a tie, ghost notes, techniques that are lost |
| `house-of-the-rising-sun-chart`, `rising-sun-tab-and-chords` | a chart in 6/8, a tab and a chart of one skeleton |
| `keyboard-techniques` | staccato, ties, ghost notes, spellings that sound alike |
| `meter-and-tempo-changes` | time signatures and tempos by place, a form that returns |
| `repeats-and-voltas` | repeats and endings unrolled in play order |
| `seven-string-capo` | a seven-string tuning with a capo |
| `two-voices` | two voices on one track |

To rewrite the expected files after a deliberate change of the export:
`MUSS_BLESS_MIDI=1 cargo test --test midi` in `rust/`, then review the difference (`muss smf --json
FILE.mid` prints a file as text).

## `read/` — files the reader takes

`NAME.mid` is a hand-made file; `NAME.json` is the model the reader gives: `{ "format", "division",
"tracks": [ { "events": [ { "tick", "type", ... } ], "end" } ] }`, ticks absolute, one event a line (the
printer of `muss smf --json`).

| Case | What it holds |
| --- | --- |
| `running-status` | one status byte for six notes |
| `velocity-zero-note-off` | a note-on with velocity 0 ends a note (kept as a note-on), a note-off with a release velocity |
| `unknown-chunk` | chunks of unknown types before, between and after the tracks, and 3 bytes of padding |
| `format-0` | one track with every typed meta event, text events and every channel message |
| `sysex-and-meta` | system exclusive and escape kept as data, unknown meta events, text that is not UTF-8 (an array of bytes) |
| `format-2` | independent sequences, read as they are |
| `no-end-of-track` | a track without End of Track ends at its last event |
| `long-header` | an `MThd` of 10 bytes |
| `after-end-of-track` | a delta before End of Track is kept; bytes after it in the chunk are ignored |

## `invalid/` — files the reader refuses

`NAME.mid` is refused; `NAME.expected` is the code and the byte offset (from 0) of the first problem,
`CODE OFFSET`. Every code a file can show has a case (`too-many-tracks`: a header counting 1025
tracks, beyond the reader's 1024); `too-large` and `too-many-events` need files beyond the limits and
are tested with smaller limits instead.
