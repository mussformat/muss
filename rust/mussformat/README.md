# mussformat — Rust

A reader of the [`muss`](https://github.com/mussformat/muss) music format in Rust, ported from the
TypeScript reference reader. It passes the "reader and algebra" level of the conformance corpus:
read, check and print a work, its hashes and skeleton `rev`, the timeline and the notes in ticks
(`to_music`, `keyboard_music`), and — with the `algebra` feature (default) — the song algebra
(`slice`, `concat`, `concat_all`, `repeat_song`, `empty_song`, `mix`, `origin_of`,
`span_of_origin`).

Features: `std` (default; without it the crate needs only `alloc`), `nfc` (default), `algebra`
(default), `serde`, `cli`.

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

## The `muss` command line tool

With the `cli` feature (`cargo install mussformat --features cli`):

```sh
muss check song.muss other.muss   # FILE:LINE:COL:LEN severity code k=v — exit 1 on errors
muss fmt song.muss                # the canonical text on stdout
muss fmt --write *.muss           # rewrite in place; --check: exit 1 if a file is not canonical
muss hash song.muss               # the arrangement revs and hashes and the file hash
muss check --json - < song.muss   # --json on every command; `-` is the standard input
```

License: MIT.
