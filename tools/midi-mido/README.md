# MIDI cross-check with mido

An independent reader checks the crate's MIDI: [mido](https://github.com/mido/mido) reads every file of
`corpus/midi/` (the exports of `muss midi`, the files `read_smf` reads, the files it refuses), and the
script compares mido's reading with `muss smf --json`, event by event.

```sh
(cd rust && cargo build --release --features cli)
python3 -m venv .venv && .venv/bin/pip install -r tools/midi-mido/requirements.txt
.venv/bin/python tools/midi-mido/crosscheck.py rust/target/release/muss
```

Both readers must agree on every file, or both refuse it. Where they are expected to differ — mido is
stricter about unknown chunks and escaped sysex, more lenient about several malformed files — the case
is listed in `KNOWN` with its reason. A new difference fails the run, and so does a listed one that
disappears.
