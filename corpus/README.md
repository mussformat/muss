# The muss conformance corpus

A reader of `muss` in any language is conformant when it passes every case here. The cases are plain
files; nothing in them depends on the reference implementation's language.

The files are stored byte for byte (`.gitattributes`: `-text`): CR LF, a BOM and lone CRs are part of
some cases.

## `valid/` — files that read without errors

For a case `NAME`:

| File                 | What a reader must produce                                                           |
| -------------------- | ------------------------------------------------------------------------------------ |
| `NAME.muss`          | the input                                                                            |
| `NAME.expected.muss` | the canonical print of the work read from `NAME.muss`, byte for byte                 |
| `NAME.expected`      | the warnings, one per line, in order (absent or empty: none)                         |
| `NAME.facts.json`    | the arrangements in file order with their skeleton `rev` and hash, and the file hash |

Reading `NAME.expected.muss` again must give the same work, and printing it must give the same text
(the canonical print is a fixed point).

## `invalid/CODE/` — one defect per file

`CASE.muss` is the input; `CASE.expected` lists every issue the reader reports, one per line, in
order. Each directory is named after a code of `codes.json`, and that code is among the lines. Every
code of `codes.json` has a directory.

## `algebra/` — the song algebra

`NAME.muss` is a work; `NAME.span.json` is a span of played bars of its first arrangement
(`{ "from": Spot, "to": Spot, "ref"?: SongRef }`); `NAME.expected.muss` is the piece cut by `slice`,
embedded back into a work and printed canonically. It must read back without warnings.

## `midi/` — outside the format

MIDI is not part of `muss 1` (`spec/muss.md`, section 19). [`midi/`](midi/README.md) holds the expected
export of works to Standard MIDI Files and the cases of an SMF reader, for tools that implement them.

## The issue line

```
LINE:COLUMN:LENGTH SEVERITY CODE [ARG=VALUE ...]
```

- `LINE` from 1; `COLUMN` and `LENGTH` in Unicode code points, `COLUMN` from 1;
- `SEVERITY` is `error` or `warning`;
- the arguments are sorted by name; values are printed as they are (numbers in decimal);
- lines are ordered by line, column, code, then the arguments in code-point order.

The hint and the description of a code are not part of the contract: a reader words them as it
likes.

## Two levels of conformance

- **Reader:** `valid/`, `invalid/` and the facts.
- **Reader and algebra:** the above and `algebra/`.
