# The `muss` music format, version 1

`muss` is a plain-text format for music that people practise and programs convert: one file holds one
**work** (a piece of music) with one or more **arrangements** of it — a guitar tab, a piano part, a chord
chart, the same melody at several levels of difficulty. The arrangements share the work's metadata and
may declare that they follow each other bar by bar.

```muss
muss 1

meta
  id: ode-to-joy
  title: Ode to Joy
  composer: Ludwig van Beethoven
  license: CC0-1.0
  source: Symphony No. 9, finale, public domain
  tempo: 100
  meter: 4/4
  key: D major

track guitar
  family: fretted
  instrument: guitar-6-std
  tuning: E2 A2 D3 G3 B3 E4

arrangement melody "Melody"
  track: guitar
  level: 1
section theme "Theme" role=theme
| :4 2.1 2.1 3.1 5.1
| :4 5.1 3.1 2.1 0.1
form theme

arrangement strum "Chords"
  track: guitar
  notation: chart
  level: 1
  follows: melody
section theme strum=>D-DU>D-DU
| [D]
| [A]
```

## Contents

1. [Status and versioning](#1-status-and-versioning)
2. [Conventions](#2-conventions)
3. [File and text](#3-file-and-text)
4. [Blocks](#4-blocks)
5. [Sections, bars and notes](#5-sections-bars-and-notes)
6. [Families](#6-families)
7. [Arrangements and levels](#7-arrangements-and-levels)
8. [Comments](#8-comments)
9. [Integrity](#9-integrity)
10. [Model](#10-model)
11. [Timeline](#11-timeline)
12. [Song algebra](#12-song-algebra)
13. [Errors and warnings](#13-errors-and-warnings)
14. [Limits](#14-limits)
15. [Canonical print](#15-canonical-print)
16. [Rules that must agree in every language](#16-rules-that-must-agree-in-every-language)
17. [Conformance](#17-conformance)
18. [Reserved for future versions](#18-reserved-for-future-versions)
19. [MIDI (outside the format)](#19-midi-outside-the-format)
- [Appendix A. Chord symbols](#appendix-a-chord-symbols)
- [Appendix B. Strum patterns](#appendix-b-strum-patterns)
- [Appendix C. Instrument registry (non-normative)](#appendix-c-instrument-registry-non-normative)
- [Appendix D. General MIDI drum map (non-normative)](#appendix-d-general-midi-drum-map-non-normative)
- [Appendix E. Roman numerals (non-normative)](#appendix-e-roman-numerals-non-normative)

---

## 1. Status and versioning

This document is edition 1 of the specification of `muss` format version 1. It is normative together
with three companion artifacts:

| Artifact | Role |
| --- | --- |
| `muss.ebnf` | the grammar (ISO 14977 EBNF): the normative syntax. Productions are cited here by name, e.g. `bar-line`. |
| `codes.json` | the closed list of issue codes a reader reports, with severity, phase, argument names, description and `since`. |
| the conformance corpus | input files with the exact print, issues and facts a reader must produce (§17). |

Where this text and the grammar disagree on syntax, the grammar wins; where they disagree on meaning,
this text wins; where either disagrees with the corpus, the disagreement is a defect to be fixed in all
three.

**Identification.**

- The first line of every file is the **version line** `muss 1`.
- File extension: `.muss`.
- Media type: `text/vnd.muss; version=1; charset=utf-8`. The `charset` parameter is mandatory. When the
  `version` parameter and line 1 disagree, line 1 wins.

**Versioning policy.**

- The version line carries the **major version only**. `muss 1.0` is not a valid version line
  (`bad-header`). There is no minor number: additions that a reader may ignore need none, and additions
  that change meaning are named more precisely by `requires:` (§4.2).
- Inside major version 1, new keys, attributes, techniques, closed-list values and blocks are
  **ignorable additions**: a reader that does not know them keeps them, prints them back and (unless
  their name starts with `x-`) warns.
- A feature that changes time, pitch or structure is introduced either behind a `requires:` feature name
  or by a new major version. A reader of version 1 refuses a file of a higher major version
  (`unsupported-version`).
- The specification has editions; the issue codes record the edition they appeared in (`since`, §13).
  The version of the tool that wrote a file goes in `meta` `tool:`.

## 2. Conventions

The key words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT, RECOMMENDED, MAY and
OPTIONAL are to be interpreted as described in RFC 2119 and RFC 8174 when, and only when, they appear in
all capitals.

- A **reader** turns a text into a work or a list of issues. A **writer** produces text. A **consumer**
  uses a reader's output (issues, models).
- `code` names an issue code from `codes.json`; `code { arg }` names its arguments.
- **Blank** means SPACE (U+0020) or TAB (U+0009). **EOL** means LF or CR LF.
- **Slug**: lower-case ASCII letters and digits in groups joined by single hyphens (`slug` in the
  grammar: `verse`, `pre-chorus`, `guitar-6-std`).
- **Key / word**: a lower-case letter followed by lower-case letters, digits and hyphens (`key`, `word`).
- **Extension name**: `x-` followed by a slug, conventionally `x-<vendor>-<name>` (`ext-name`).
- **Ticks**: musical time in integers, **PPQ 960** (960 ticks per quarter note; a whole note is 3840).
- Positions in text: lines count from 1; columns and lengths count **Unicode code points**, columns from
  1, TAB is one column.
- Examples are valid `muss` 1 unless marked otherwise.

## 3. File and text

### 3.1 Encoding and lines

- A text is UTF-8. A leading BOM (U+FEFF) is ignored.
- A text MUST NOT exceed 512 KiB (524 288 bytes of UTF-8): `too-large { bytes, limit }`, nothing else is
  read.
- Lines end with LF or CR LF. A lone CR is a control character (below). A text SHOULD end with an EOL
  (the canonical print always does).
- A line MUST NOT exceed 2000 code points: `line-too-long { length, limit }`; the line is then read as if
  empty.
- Control characters — U+0000–U+0008, U+000B–U+001F (everything in C0 but TAB), U+007F (DEL) and
  U+0080–U+009F (C1) — and the bidirectional embeddings, overrides and isolates U+202A–U+202E and U+2066–U+2069 are errors:
  `control-char { code }` with `code` written `U+XXXX` (upper-case hex, at least four digits). The
  reader goes on as if the character were a SPACE. LRM (U+200E) and RLM (U+200F) are allowed. Text is
  stored in logical order; its direction is a renderer's concern.
- **NFC.** A text that is not in Unicode Normalization Form C gets one warning `not-nfc` at the first
  line that changes under normalization (column 1, the whole line). The reader then reads, prints and
  hashes the NFC form of the text.

### 3.2 The version line

Line 1 is `header-line`: `muss`, blanks, the major version (`1`–`999999`, no leading zero), optional
trailing blanks.

| Line 1 | Result |
| --- | --- |
| `muss 1` | read on |
| `muss 2` (any higher major) | `unsupported-version { file, reader }`; nothing else is read |
| anything else — not a `muss` version line (`muss 1.0`, `MUSS 1`, another format, a binary file) | `bad-header`; nothing else is read |

A line other than line 1 that has `muss` at column 1 as its first word (followed by a blank or EOL, and
not a key line) is `misplaced-header`; reading stops there. Several works in one text form a *bundle*,
which version 1 does not define (§18).

### 3.3 Line kinds

After line 1, every line is one of:

| Kind | Recognised by |
| --- | --- |
| blank | only blanks |
| comment line | first non-blank character is `#` |
| block header | a keyword followed by a blank or EOL (`meta`, `track`, `lyrics`, `arrangement`, `section`, `form`, `signature`, `end`), or an unknown word at column 1 (§4.5) |
| key line | a word followed by `:` (`key-line`); whatever the word: `track: guitar` is a key, not a block |
| bar line | first non-blank character is `\|` (§5.3) |
| lyric line | first non-blank character is `"` (§5.9) |
| data line | first non-blank character is `>` inside an extension block (§4.5) |

Blank and comment lines MAY stand anywhere after line 1. Indentation is insignificant except where
stated.

**Column 1 belongs to the structure.** At column 1 stand the version line, block headers, keys, bar
lines, lyric lines and comments; free text (the lines of unknown blocks) is indented. At column 1 a
word followed by a blank heads a block, so a key at column 1 MUST have its colon right after the word:
`words :a` at column 1 is an unknown block named `words`, while `  key :value` (indented) is a key line.

**Keys.** `key-line` is `key: value`. The value is the rest of the line without surrounding blanks and
MUST NOT be empty (`empty-value { key }`). A `#` in a key value is part of the value. A key written twice
in one block is `duplicate-key { key }`. A known key of the current block written without its colon
(`tempo 100`, `  track guitar`) is `bad-key-line { key }` and is not also reported missing. A line that
belongs to no block is `unexpected-line`.

**Keywords.** A word at column 1 within a small edit distance of a keyword is `misspelled-block`
(optimal-string-alignment distance ≤ 2 for keywords longer than five letters, ≤ 1 otherwise). The
misspelled block is not read; a misspelled `section` or `form` does not cause further errors in its
arrangement.

## 4. Blocks

### 4.1 Order

```
muss 1
meta
track …            one or more
lyrics …           zero to eight
arrangement …      one or more, each with its sections and one form line
[signature …]
[end]
```

The order is given by `file`. A block out of order is `block-order { block }`; `meta` or `signature`
twice is `duplicate-block { block }`; a missing `meta`, `track` or `arrangement` (or an arrangement
without sections, `block=section`) is `missing-block { block }`. Unknown blocks (§4.5) MAY stand
between any blocks before `signature`; after `signature` an unknown block is `block-order`. After `end`
only blank lines, comment lines and the keys of `end` may follow; anything else is `content-after-end`
and reading stops.

`meta`, the tracks, the lyrics layers and the unknown blocks together are the **head** of the file.

### 4.2 `meta` — the work

`meta-block`. The header line is `meta` alone (other text: `unexpected-text`).

| Key | Value | Required |
| --- | --- | --- |
| `id` | slug; the work's identifier (conventionally the file name) | yes (`bad-id`) |
| `title` | text | yes |
| `title-<lang>` | the title in another language; `<lang>` is a BCP 47 tag in lower case (`title-fr`, `title-pt-br`); a malformed tag is `bad-lang` | no |
| `composer`, `artist` | text; at least one of the two is REQUIRED (`missing-meta { key: composer }` when both are absent) | one of them |
| `license` | SPDX identifier or `public-domain`; `NOASSERTION` when it is not known, as for an imported file (not validated) | yes |
| `source` | text: where the music comes from | yes |
| `tempo` | whole quarter notes per minute, 20–400, also in compound meters (`bad-tempo`) | yes |
| `meter` | `num/den`, num 1–64, den 1, 2, 4, 8, 16 or 32 (`bad-meter`) | yes |
| `key` | tonic and mode: `A minor`, `F# major`, `Bb major` (`key-signature`; `bad-key`) | no |
| `origin` | blank-separated `song-ref`s `SONG~ARR@REV`: what a fragment was cut from (§12.6; `bad-origin`) | no |
| `level-scale` | 1–255: the top of the scale this file's levels are written in; absent means 1–5 (`bad-level-scale`) | no |
| `requires` | blank-separated feature names (below) | no |
| `source-kind` | closed list (`source-kind`), or an `x-` name (`bad-list-value { key, value }`) | no |
| `source-license`, `tool` | text: licence of the source; the tool (and version) that wrote the file | no |
| `source-hash` | hash of the source bytes, `sha256-<64 hex>` (§9) | no |

A missing required key is `missing-meta { key }`. `tempo`, `meter` and `key` are the defaults of every
arrangement. A `hash` key in `meta` is `misplaced-key { key }` (the file hash belongs in `end`). Any
other key is kept and warned `unknown-meta { key }`; an `x-` key is kept silently.

**`requires:`** names features that change the meaning of a file. A reader MUST report
`unsupported-feature { feature }` (an error) for every feature it does not implement. Version 1 defines
no implemented features; the names `tracks`, `pickup`, `grace` and `microtones` are reserved (§18), so
every `requires:` value is currently an error. The work is refused; the reader MAY still report other
issues it finds in the same text.

The closed list of `source-kind`: `midi`, `midi-performance`, `guitar-pro`, `musicxml`, `mei`, `abc`,
`ascii-tab`, `manual`, `audio`, `chordpro`, `ultrastar`, `alphatex`, `powertab`, `tuxguitar`,
`tabledit`.

### 4.3 `track` — an instrument

`track-block`: `track <slug>` (`bad-id`, `duplicate-track { track }`; at most 8 tracks,
`too-many-tracks { limit }`).

| Key | Value |
| --- | --- |
| `family` | required, no default: the instrument family (§6) |
| `instrument` | required: an instrument identifier (`guitar-6-std`, `piano-88`); readers do not resolve it, except where a family says so. Tools find known ids in the non-normative registry (Appendix C) |
| `voices` | optional for any family: 1–4 distinct slugs, blank-separated (`bad-voices`); when present, every voice of every bar is labelled (§5.5) |

Other keys belong to the family (§6). A key the family does not define is `unknown-track-key { key }`
(kept); for an opaque family (§6.4) its keys are kept without a warning; `x-` keys are kept silently. A
missing required key is `missing-track-key { key }`. A track that no arrangement plays is
`unused-track { track }` (warning).

```muss
track piano
  family: keyboard
  instrument: piano-88
  voices: rh lh
```

### 4.4 `lyrics` — a layer of words

`lyrics-block`: `lyrics <layer-id> ["Caption"]`. The layer id is a slug that starts with a letter
(`bad-id`); ids are unique (`duplicate-lyrics { lyrics }`); at most 8 layers (`too-many-lyrics { limit }`).
The **first declared layer is the default layer**.

| Key | Value |
| --- | --- |
| `lang` | required: BCP 47 tag (`en`, `en-GB`, `sr-Latn`); checked by shape — 2–3 letters, then subtags of 1–8 letters or digits (`bad-lang`) |
| `license`, `source` | required: the rights to the words are separate from the rights to the music |
| `author` | text |
| `of` | the id of a layer declared above: this layer is its translation or transliteration (`bad-lyrics-of { of }`) |
| `status` | `draft` or `published` (`bad-status`) |

Missing required keys: `missing-lyrics-key { key }`. Unknown keys: `unknown-meta { key }`; `x-` silent.
The words themselves are lyric lines under bars (§5.9). Layers are part of the head and so of the file
hash.

### 4.5 Unknown and extension blocks

An **unknown block** (`unknown-block`) is a word at column 1 that is not a keyword and not a near miss
of one, optionally followed by a blank and any text (its *head*), then indented lines. The block runs to
the next block header or the next line with a word at column 1. A reader MUST keep it — word, head
(trimmed) and its non-blank, non-comment lines (trimmed) — warn `unknown-block { block }`, and print it
back in the head of the file after the lyrics layers, whatever its position in the input.

An unknown block whose word starts with `x-` is an **extension block** (`extension-block`): it is kept
silently and has a defined inner structure:

- **key lines** `key: value` (the value MAY be empty). Key lines and data lines MAY interleave; writers
  SHOULD put the key lines first. The format defines three keys:
  - `media-type`: a MIME type describing the data;
  - `encoding`: `text` (default) or `base64`; other values are `bad-list-value { key: encoding, value }`;
  - `hash`: `sha256-<64 lower-case hex>` of the data bytes; malformed is `bad-hash`, a mismatch is
    `extension-hash-mismatch { block, expected, actual }`.
  Other keys belong to the vendor.
- **data lines** `> data`: the data is what follows `>` and one optional blank. Data lines are
  **verbatim**: `#` in them is text, trailing blanks are kept.
- With `encoding: text` the data is the data lines joined with LF, as UTF-8 bytes. With `base64` it is
  the data lines concatenated and decoded as strict RFC 4648 base64: alphabet `A–Z a–z 0–9 + /`, length a
  multiple of 4, `=` padding only at the end, unused padding bits zero, no blanks; anything else is
  `bad-extension-data { block }`.

```muss
x-acme-recipe
  media-type: application/json
  > { "recipe": 1,
  >   "name": "midi-to-guitar" }
```

An extension block is part of the head and of the file hash. A reader MUST NOT execute, load or act on
extension data: a file **describes** music, it never controls anything (no device addresses, channels,
universes or network addresses belong in standard keys or atoms). The general limits (§14) apply; binary
data is meant to be small.

### 4.6 `arrangement` — one written part

`arrangement-block`: `arrangement <slug> ["Caption"]` (`bad-id`, `duplicate-arrangement { arrangement }`;
at most 16, `too-many-arrangements { limit }`), then key lines, then one or more sections (§5.1), then
the form line (§5.2). Key lines after the first section are `misplaced-key { key }`. The order of
arrangements in the file is their order of presentation.

| Key | Value |
| --- | --- |
| `track` | required (`missing-arrangement-key { key }`): the id of a track block (`unknown-track { track }`) |
| `notation` | `notes` (default) or `chart` (`bad-notation`); `chart` is `unsupported-notation { family }` for the families `percussion`, `voice`, `light`, `dance` |
| `level` | 1–255 (`bad-level`); above `level-scale` (default 5) is `level-above-scale { level, scale }` |
| `follows` | the id of an arrangement written **above** this one (§7.1; `bad-follows { follows }`) |
| `key` | this arrangement's key (`bad-key`) |
| `tempo`, `meter` | this arrangement's defaults; not allowed with `follows` (`misplaced-attribute { key }`) |
| `arranger` | text |
| `status` | `draft` or `published`; absent means published (`bad-status`) |
| `review` | `generated`, `reviewed` or `authored` (`bad-review`) |
| `from` | slug: the arrangement this one was derived from |
| `ops` | comma list of `op`: `import`, `quantize`, `position`, `hands`, `reduce`, `simplify`, `transpose` |
| `computed` | comma list of `aspect`s made by a program |
| `absent` | comma list of `aspect`s nobody filled |
| `hash` | the arrangement hash (§9.1) |

Aspects: `pitch`, `rhythm`, `position`, `fingering`, `hands`, `chords`, `techniques`, `dynamics`,
`lyrics`, `tuning`, `form`, `tempo`. Every closed list also accepts `x-` names; other values are
`bad-list-value { key, value }`. Unknown keys: `unknown-meta { key }`; `x-` silent.

An arrangement without `follows` MUST have a form line (`missing-form { arrangement }`); an arrangement
with `follows` MUST NOT (`follower-form`).

### 4.7 `signature` — reserved

`signature-block`: `signature <alg>` and key lines `key` (the publisher's key identifier) and `value`
(base64). The signature is over the computed file hash (§9.2), domain-separated by the context string
`muss`. Reserved algorithm identifiers (`sig-alg`, vocabulary for later editions): `ml-dsa-44`, `ml-dsa-65` (default), `ml-dsa-87` (FIPS 204),
`slh-dsa-sha2-128s`, `slh-dsa-sha2-256s` (FIPS 205), `ml-dsa-65+ed25519` (hybrid, transitional), or an
`x-` name.

A reader of version 1 does not verify signatures: whatever the algorithm text, listed or not, it MUST
warn `unsupported-signature { alg }`, keep the block and read the file as unsigned. An empty algorithm is `empty-value { key: signature }`.

### 4.8 `end` — the file is whole

`end-block`: `end` alone, then at most the key `hash` (the file hash, §9.2); other keys are
`misplaced-key`. `end` is optional in the grammar; it marks that the file was not cut off. Programs that
generate files (converters, generators) SHOULD write `end` with the file hash.

## 5. Sections, bars and notes

The bar is common to every family. Only the **atom** — how one note is written — and the vocabulary of
techniques belong to the family (§6).

### 5.1 Sections

`section-block`: `section <slug> ["Name"] {attribute}`, then one or more bar lines, each optionally
followed by lyric lines. A section without bars is `empty-section { section }`; a malformed header is
`bad-section-header`. Section ids live in the namespace of their arrangement; duplicates are
`duplicate-section { section }`. A section not used by the form is `unused-section { section }`
(warning).

Section attributes (`section-attr`), `key=value` or a bare flag:

| Attribute | Meaning |
| --- | --- |
| `role=` | one of `intro`, `verse`, `pre-chorus`, `chorus`, `post-chorus`, `bridge`, `interlude`, `instrumental`, `solo`, `riff`, `theme`, `variation`, `break`, `tag`, `coda`, `outro`; another value is kept and warned `unknown-role { role }` |
| `ring` | flag: every note of the section rings on (arpeggios); with a value it is `bad-section-header` |
| `strum=` | the strum pattern the section starts with (chart only, Appendix B) |
| `swing=` | the swing the section starts with, 0.5–0.75 (`bad-swing`); absent: straight (0.5) |
| `origin=` | where the section was cut from: `section-origin` (§12.6; `bad-origin`) |
| `x-…` | kept silently |

`meter=`, `tempo=` and `ending=` on a section line, or `role=`, `ring`, `origin=` on a bar line, are
`misplaced-attribute { key }`. An attribute twice is `duplicate-attribute { key }`; an empty value is
`empty-value { key }`. Unknown attributes are kept (a bare flag with an empty value) and warned
`unknown-attribute { key }`. A section line MAY end with a trailing comment (outside the quoted name).

### 5.2 Form

`form-line`: `form` followed by section ids — ONE line, the play order of the sections. D.S., D.C. and
codas are written out in it. It is required for an arrangement without `follows`. An id that names no
section is `unknown-section { section }`; no ids is `empty-form`; more than 256 entries is
`form-too-long { entries, limit }`; a second form line is `duplicate-block { block: form }`; a form line
before any section is `block-order`. A trailing comment is allowed.

```muss
form intro verse chorus verse chorus outro
```

### 5.3 Bar lines

`bar-line`: one bar per line. A bar line outside a section (in any other block) is
`bar-outside-section`.

```
|  or |:     attributes     content     [:| or :|xN]     [# comment]
```

- `|:` opens a repeat; `:|` closes one (2 passes); `:|xN` closes one with N passes in total, 2–16
  (`bad-repeat-count { limit }`). Nothing but a trailing comment may follow `:|` (`after-repeat-end`). A
  second `|` in the line is `bar-separator-in-line`.
- Attributes (`bar-attr`, `key=value`) come before the content (`attribute-after-content { key }`).
- A trailing comment starts with `#` after a blank; a `#` glued to a token is `unexpected-char`.
- An empty bar is `empty-bar`. A bar is self-contained: durations do not carry over from the previous
  bar, and ties name their note again.
- Any other unexpected character is `unexpected-char`.

**Bar attributes:**

| Attribute | Value | Kind |
| --- | --- | --- |
| `meter=` | `num/den` (`bad-meter`) | frame |
| `tempo=` | 20–400 (`bad-tempo`) | frame |
| `swing=` | 0.5–0.75 (`bad-swing`) | frame |
| `ending=` | ascending pass numbers `1,2` (`bad-ending`): a volta | frame |
| `strum=` | a strum pattern (chart only) | own |
| `key=` | `Tonic-mode` (`A-minor`, `F#-major`, `Bb-major`) or `none` (`bad-key`) | own |
| `dyn=` | `pp`, `p`, `mp`, `mf`, `f`, `ff`, `fff` (`bad-list-value { key, value }`) | own |
| `hairpin=` | `cresc`, `dim`, `none` (`bad-list-value { key, value }`) | own |
| `x-…` | kept silently | own |

The **frame** of a bar is its repeat marks (`|:`, `:|`, `:|xN`) and its `ending=`, `meter=`, `tempo=`,
`swing=`: what alignment between arrangements keeps (§7.1). Other attributes are kept and warned
`unknown-attribute { key }`. The attribute `doubt=` (reasons: `pitch`, `rhythm`, `position`, `fingering`,
`hands`, `chord`, `meter`, `lyrics`, or an `x-` name) is reserved for marking uncertain transcription; a
reader of version 1 treats it as an unknown attribute.

### 5.4 The positional rule

The meaning of a bar follows from its **place**, never from the history of playback:

- Every section starts from: the arrangement's `meter` and `tempo` (for a follower, those of the root of
  its chain, §7.1; else the work's), the section's own `strum=` and `swing=` (else none and 0.5), the
  arrangement's `key` (else the work's), the dynamic `mf` and no hairpin.
- A bar's `meter=`, `tempo=`, `strum=`, `swing=`, `key=`, `dyn=` and `hairpin=` hold from that bar to the
  end of its section, **in written order**. `ending=` applies to its own bar only.
- Repeats and voltas carry no history: a bar means the same on every pass.

So a section — or a section cut at any bar, provided the first bar carries the attributes in effect —
means the same wherever it stands. The song algebra (§12) relies on this.

**Key changes** (`key=`) affect spelling only. `key=none` means "no key from here" (what a cut writes
where its source had none).

**Dynamics.** `dyn=` sets the dynamic. `hairpin=cresc|dim` starts a hairpin at its bar that leads to the
next bar of the same section that writes `dyn=`; that `dyn=` ends it, and any `dyn=` without its own
`hairpin=` sets the hairpin in effect to `none`. A hairpin that ends otherwise (`hairpin=none`, the end
of the section, a repeat return, or a `dyn=` equal to the current one) changes nothing.

**Tempo** is always in quarter notes per minute (also in 6/8). **Swing** is the share of a pair of equal
subdivisions given to the first one: 0.5 straight, 0.67 triplet feel, 0.75 dotted.

### 5.5 Voices and labels

`bar-body` in an arrangement with `notation: notes` is one to four voices separated by ` & `
(`too-many-voices { limit }`). Each voice needs at least one beat (`empty-voice`).

If the track declares `voices:`, every voice of every bar MUST start with a **label** `name:` — one of
the declared names, each at most once per bar:

| Situation | Code |
| --- | --- |
| a voice without its label | `missing-voice-label` |
| a label on a track without `voices:` | `unexpected-voice-label { label }` |
| a label not declared | `unknown-voice { label }` |
| a label twice in one bar | `duplicate-voice-label { label }` |
| a label not first in its voice | `misplaced-voice-label { label }` |

A labelled voice is identified by its label, not its position in the bar: `lh:` may be written first in
one bar and second in the next, and ties and voice continuity follow the label.

```muss
| rh: :4 E4 E4 F4 G4 & lh: :1 C3
```

### 5.6 Durations

`duration` precedes the beats it applies to and holds until the next duration in the same voice. The
first beat of each voice MUST have one (`missing-duration`).

- Values `:1 :2 :4 :8 :16 :32 :64` (`bad-duration`).
- Up to two dots: `.` multiplies by 3/2, `..` by 7/4.
- Tuplets `/3 /5 /6 /7 /9`: n notes in the time of m, with m = 2, 4, 4, 4, 8 respectively (`bad-tuplet`).
- The result MUST be a whole number of ticks at PPQ 960 (`uneven-tuplet`).
- Numbers are spelled exactly as listed, without a leading zero: `:08` is `bad-duration`, `:8/03` is
  `bad-tuplet`.

| Spelling | Ticks |
| --- | --- |
| `:1` `:2` `:4` `:8` `:16` `:32` `:64` | 3840 1920 960 480 240 120 60 |
| `:4.` `:8..` | 1440 840 |
| `:8/3` `:4/3` `:16/5` | 320 640 192 |

The model keeps ticks. Several spellings may give the same ticks (`:8/6` and `:8/3` are both 320);
the canonical spelling of a tick value is the first match searching tuplets in the order none, 3, 5, 6,
7, 9; within that, dots 0, 1, 2; within that, values 1, 2, 4, … 64.

**Musical rules:**

- Every voice fills its bar in the meter in effect: `bad-bar-length { actual, expected }` (ticks).
- **Tuplets in whole groups:** a maximal run of consecutive beats of a voice spelled with the same
  tuplet `/n` (n notes in the time of m) MUST last a whole multiple of m times the shortest plain value
  in the run (a beat's spelling without its tuplet): three triplet eighths make one quarter. The first
  incomplete run of a voice is `incomplete-tuplet { tuplet }`.

### 5.7 Beats, chord marks and techniques

`item` is a duration, a chord mark, or a beat:

- `r` — a rest (alone; `ride`, `rh` are atoms of some families).
- a note: an **atom** with optional techniques `{ … }` (`note`, `effects`).
- a group `( note note … )` with optional beat techniques after `)` — notes sounding together. An
  empty group is `empty-paren`; an unclosed one `unclosed-paren`.

**Atom boundaries** are common to all families (`atom`): an atom is a run of non-blank characters other
than `( ) [ ] { } | & : =`; it is neither `r` nor `-` and does not start with `#`. What the atom means is
the family's (§6).

**Techniques** (`effects`): `{` names with optional numbers, blank-separated `}`. A name is ASCII letters
(`b`, `pm`) or an extension name (`x-acme-glide`); a number is digits with an optional fraction, at most
3 + 3 digits (`bad-effect { effect }`). `{}` is `empty-effects`; an unclosed brace `unclosed-effects`;
a technique twice `duplicate-effect { effect }`. Techniques belong to the note or to the beat:

- on a single-note beat, note and beat techniques share the note's braces: `0.6{pm sd}`;
- in a group, note techniques go inside on their note and beat techniques after `)`:
  `(0.5{g} 2.4 2.3){bu}`; a beat technique inside is `beat-effect-in-chord-note { effect }`, a note
  technique after `)` is `note-effect-on-beat { effect }`.

An unknown technique is kept and warned `unknown-effect { effect }`; `x-` techniques are kept silently.

**Note strength** — techniques of every family:

- `acc` — an accent (no number).
- `vel N` — the exact strength, 1–127 as a MIDI velocity, which wins over the dynamic in effect. Written
  mostly by converters. Anything else is `bad-effect { effect }`.

**Ties.** The technique `t` is one rule for every family: a tied note is no new onset; it continues the
same note (by the family's notion of "same": string and fret, sounding pitch) from the previous beat of
its voice in **play order** (through repeats, from every bar that can precede it), never across a section
boundary. A tie with no such note is `tie-without-origin { fret, string, pitch }` (the arguments the
family uses to name a note). Families without a module do not check ties.

**Chord marks** (`chord-mark`): `[symbol]` (no blanks inside; `unclosed-chord`), where the symbol is a
chord symbol (Appendix A) or `N.C.` (no chord). The text between the brackets is the symbol exactly:
nothing is trimmed, so other whitespace in it (NBSP, U+3000, …) is `bad-chord`. In a `notes` bar a chord mark MUST immediately precede a
beat (`chord-without-beat`) and sits at that beat's onset; two marks on one onset are `duplicate-chord`.
A mark that does not parse is `bad-chord { reason }` (Appendix A).

### 5.8 Chart notation

In an arrangement with `notation: chart` a bar is a row of **slots** (`slot`): chord marks `[Am]` and
holds `-`, which divide the bar **equally**. The bar's ticks MUST divide evenly by the number of slots
(`uneven-slots { slots, ticks }`). A bar that mixes durations or beats with slots is `mixed-bar`; a `-`
in a notes bar is `hold-in-tab-bar`.

```muss
section verse strum=D-DU-UDU
|: [Am]
| [Dm] - [G] -
| [E] - [Am] - :|
```

- A chord holds until the next mark, across bar lines, within one form entry; nothing holds from one
  form entry into the next.
- Every chart section MUST start with a chord at the start of its first bar
  (`chart-section-without-chord`).
- The right hand is the **strum pattern** in effect (`strum=` on the section or an earlier bar of it;
  Appendix B). A chart bar without one is `missing-strum` (once per section). A pattern of n bars plays
  its bar k mod n in the k-th played bar of a form entry (counted from 0, repeats included).
- The pattern is checked against the meter at the first bar, wherever `strum=` changes and wherever the
  meter changes: a pattern that does not parse or fit is `bad-strum { offset, reason }`; a stroke against
  the natural motion of the hand is `against-pendulum { expected, offset }` (warning).
- A chart bar with beats is `beats-in-chart`; `strum=` in a notes arrangement is `strum-in-tab`; a notes
  bar without beats is `missing-beats`.

### 5.9 Lyric lines

Words are layers of text over the bars (§4.4). Under a bar line — or under another lyric line of the same
bar — stand lyric lines (`lyric-line`); elsewhere a lyric line is `lyric-outside-bar`.

```
"[tag] token token …
```

The **tag** follows the quote with no blank (`lyric-tag`):

| Tag | Meaning |
| --- | --- |
| none | the default layer, every sounding of the bar |
| `2` | the default layer, the 2nd sounding of the bar |
| `fr` | layer `fr`, every sounding |
| `fr.1` | layer `fr`, the 1st sounding |

A stanza number is 1–99, no leading zero. The n-th **sounding** of a bar counts its plays in play order —
repeat passes and form entries — and so depends on the skeleton only (§7.2). A malformed tag is
`bad-lyric-tag`; a layer not declared (or any lyric line when no layer is declared) is
`unknown-lyrics { layer }` (`layer` is `"` for an untagged line). A bar with the same layer and stanza
twice is `duplicate-lyric-line`. Lyric lines have no trailing comment: `#` is text.

**Tokens** (`lyric-token`), kept verbatim:

| Token | Meaning |
| --- | --- |
| syllable | a trailing `-`: the word goes on (`Co- lor`); `=`: a written hyphen and the word goes on (`some= one`); `~` joins words on one note; `\` escapes the next character |
| `_` | an onset without a new syllable (melisma) |
| `*` | an onset without words |
| `/`, `//` | end of a verse line, end of a stanza; they take no onset |

A lone `-` or `=`, a token ending in an unescaped `\`, and a token starting with `:` and a digit
(reserved for a line with its own rhythm) are `bad-lyric-token { token }`.

**Meaning** (not checked in version 1; checks will be warnings only): the tokens take, in order, the
onsets of the first voice of the bar — beats with notes that are not ties. Text is in logical order
whatever the script. A follower inherits words bar by bar along `follows`, so "chords over words" is a
chart arrangement that follows the melody. Words are not part of `rev`; they are part of the arrangement
hash.

```muss
|: :4 A3 C4 :2 E4
" Co- lor fades,
"2 Long- er day,
"gb.1 Co- lour fades,
```

## 6. Families

`family` names how the atoms of a track are written and read.

| `family` | Status | Atom |
| --- | --- | --- |
| `fretted` | defined (§6.1) | position `fret.string` |
| `keyboard` | defined (§6.2) | sounding pitch, spelled |
| `wind` | reserved | sounding pitch, spelled (`pitch-atom`) |
| `percussion` | reserved | a kit piece: `bd`, `sn`, `kick`, `hi-hat-closed` (`kit-atom`: lower-case letters and digits, words joined by `-`) |
| `bowed` | reserved | — |
| `voice` | reserved | sounding pitch, or `x` for unpitched speech (`voice-atom`); techniques `t sl v breath fal sp st ac` |
| `light` | reserved | looks, haze and fog |
| `dance` | reserved | moves and counts |
| `x-<vendor>-<name>` | extension | the vendor's |

There is one source of truth for pitch per family: a fretted atom is a position (pitch follows from
tuning and capo), a keyboard atom is a pitch.

A reader has a **registry** of family modules. A conforming reader MUST have modules for `fretted` and
`keyboard` (§17). Any family name without a module in the registry is **opaque** (§6.4).

`notation: chart` is undefined for `percussion`, `voice`, `light` and `dance` (`unsupported-notation`).
Time in a file is only musical time; time code and milliseconds are the output of a player.

### 6.1 `fretted`

Track keys:

| Key | Value |
| --- | --- |
| `tuning` | required (even for a reader without the module): 2–12 pitches from the **bass** string up, blank-separated (`E2 A2 D3 G3 B3 E4`; `bad-pitch`, `bad-tuning { strings }`) |
| `capo` | 0–24, default 0 (`bad-capo { max }`) |
| `frets` | 1–36, default 24 (`bad-frets { max }`) |

Pitch syntax (`pitch`): step `A`–`G`, accidentals `##`, `#`, `bb`, `b`, octave −9…9 (`C4` is middle C,
MIDI 60; `C-1` is MIDI 0).

**Atom** (`fretted-atom`): `fret.string` — fret 0–99 (at most two digits, `bad-fret { limit }`), string
label 1–99 (at most two digits) where **1 is the highest string** (`no-such-string { string, strings }`).
`x.3` is a dead note on string 3. A malformed atom is `bad-note`. Frets count from the capo:
`fret + capo ≤ frets` (`fret-out-of-range { capo, fret, frets }`), and `capo ≤ frets`
(`capo-out-of-range { capo, frets }`). The same string twice in one beat is `string-twice { string }`.

| Note technique | Meaning |
| --- | --- |
| `t` | tie (same string and fret) |
| `x` | dead note, keeping its fret (`5.5{x}`) |
| `g` | ghost note |
| `acc`, `vel N` | strength (§5.7) |
| `h` | hammer-on / pull-off to the next note on the string |
| `sl` | slide |
| `b N`, `br N` | bend, bend and release, by N semitones, 0.5–4 in halves (`bad-bend`); at most one bend |
| `v` | vibrato |
| `nh` | natural harmonic; on a fret other than 3, 4, 5, 7, 9, 12, 16, 19, 24 it is `harmonic-off-node { fret }` (warning) |
| `pm` | palm mute |
| `lr` | let ring |

| Beat technique | Meaning |
| --- | --- |
| `bd`, `bu` | brush (strummed chord) down, up; on a single note: `brush-on-single-note` (warning) |
| `sd`, `su` | pick stroke down, up |

At most one brush and one pick mark per beat; techniques other than `b`, `br`, `vel` take no number
(`bad-effect`).

### 6.2 `keyboard`

Track keys: `voices` is **required** and its names are hands: `rh`, `lh`, and `rh2`, `lh2` for a second
voice in a hand (`bad-voices`). No other keys.

**Atom** (`pitch-atom`): the sounding pitch with its spelling (`F#4`, `Bb2`, `C-1`). The spelling is
kept: `B#3` is not written `C4`, though both sound as one key. A malformed pitch is `bad-note`; the same
sounding pitch twice in one beat is `pitch-twice { pitch }`. When the instrument's range is known the
pitch MUST lie in it (`pitch-out-of-range { pitch, low, high }`, `low`/`high` spelled with sharps); the
instrument `piano-88` has the range A0–C8 (MIDI 21–108).

| Technique | Meaning |
| --- | --- |
| `t` | tie (same sounding pitch) |
| `f N` | finger 1–5 (`bad-finger { finger }`) |
| `st` | staccato |
| `g` | ghost note |
| `acc`, `vel N` | strength |
| `roll` (beat) | arpeggiated chord, low to high |

Any other technique (a pedal, for instance) is kept and warned `unknown-effect`.

### 6.3 Reserved families

`wind`, `percussion`, `bowed`, `voice`, `light` and `dance` are reserved names: their atoms and modules
will be defined in later editions; version 1 readers read them as opaque. A show (music, light, dance) is
a set of arrangements with an equal `rev` (§7.2); it needs no ensemble feature.

### 6.4 Opaque families

A legal family without a module in the reader's registry — a reserved family, an `x-` family, or any
other slug — is **opaque**. A new standard family therefore never breaks an older reader, provided its
name is chosen outside the near-miss neighbourhood below.

- The reader reports `opaque-family { family }` (warning) **once per file**, at the first such track.
- Atoms and techniques are kept as text: an atom is the text between the common boundaries (§5.7); a
  technique is its name followed by its numbers, each printed in shortest decimal form, separated by one
  blank.
- Bar lengths, repeats, voltas, chords, the skeleton and hashes are still checked; ties are not.
- The print of the bars is the identity (modulo the common canonical rules, §15); projection and printing
  work.
- Track keys other than `family`, `instrument`, `voices` belong to the family and are kept without a
  warning.

`unknown-family { family }` (an error, with a hint) is reserved for three cases:

1. a misspelling of a family defined by this specification (`fretted`, `keyboard`, `wind`, `percussion`,
   `bowed`, `voice`, `light`, `dance`): optimal-string-alignment distance ≤ 2 from a name longer than five
   letters, ≤ 1 otherwise;
2. an instrument word in place of a family: `guitar`, `bass`, `ukulele`, `banjo`, `mandolin` (meaning
   `fretted`), `piano`, `keys`, `organ`, `synth` (`keyboard`), `drums` (`percussion`), `flute` (`wind`),
   `violin`, `cello` (`bowed`), `vocals` (`voice`);
3. a name that is not a slug.

### 6.5 What a family module defines

For implementers adding a family: a module defines which track keys it owns and requires, which voice
names `voices:` may use, where a note may start, how an atom and its techniques read and print, which
techniques belong to the beat, the canonical order of notes in a beat and of techniques, what "the same
note" means for ties, and the arguments that name a note in an issue. The container, the bar structure
and everything in §5 stay common.

## 7. Arrangements and levels

### 7.1 `follows` and the skeleton

An arrangement with `follows: <id>` is a **follower** of the named arrangement (its **leader**), which
MUST be written above it (`bad-follows`, which also rules out cycles). Following is transitive: the
**chain** of an arrangement is it, its leader, its leader's leader, …, up to the **root** (an arrangement
without `follows`).

A follower repeats the **skeleton** of its leader:

- its sections are sections of the leader, in the leader's order; any MAY be skipped
  (`skeleton-sections { section }`);
- each written section has as many bars as the leader's (`skeleton-bars { section, actual, expected }`);
- every bar has the same frame — `|:`, `:|`, `:|xN`, `ending=`, `meter=`, `tempo=`, `swing=` — and a
  section's `swing=` equals the leader's (`skeleton-frame { section, bar, attr }`; `bar` counts from 1, 0
  for the section line; `attr` is one of `repeat-start`, `repeat-end`, `ending`, `meter`, `tempo`,
  `swing`);
- it writes no form, no `tempo`, no `meter`, and its sections have no name and no `role=`
  (`follower-form`, `misplaced-attribute`): these are inherited.

`key`, `notation`, the track (instrument and family), techniques and words do not affect alignment. A
follower's own `strum=` and `ring` are its own. Unaligned arrangements are legal in one file.

A **skipped section** is inherited from the nearest arrangement up the chain that writes it; it MUST
come from the same track and notation (`inherit-mismatch { section }`).

A broken skeleton is reported alone: the projection of that arrangement is not checked further.

### 7.2 `rev` — the skeleton fingerprint

The **revision** `rev` of an arrangement is 16 lower-case hex digits: the first 64 bits of SHA-256 over
the skeleton of its projection (§10.3). It is not a hash of the text: editing notes, chords, techniques,
key, instrument, notation or words does not change it. Equal `rev` means: loops, cursors and selections
expressed in play positions carry over from one arrangement to the other. `rev` is the key of journals
and of origin records (§12.6).

The fingerprint input is these lines joined with LF (no final LF), as UTF-8:

1. the song meter `num/den`;
2. the song tempo, decimal;
3. the form ids joined with one SPACE;
4. one line per section, in section order: `<id> <swing>: <frames>`, where `<swing>` is the section's
   `swing=` value or empty, and `<frames>` is the frames of its bars joined with ` ; ` (SPACE, `;`,
   SPACE). The frame of a bar is six fields joined with one SPACE: `|:` or `|`; the endings joined with
   `,` or empty; the bar `meter=` or empty; the bar `tempo=` or empty; the bar `swing=` or empty; the
   repeat pass count (`2` for `:|`) or empty.

Numbers are printed in shortest decimal form (§16). Example: a 4/4 song at tempo 100 with form `theme`
and one section `theme` of two plain bars (no swing) gives this input, where `·` stands for one SPACE:

```
4/4
100
theme
theme·:·|······;·|·····
```

and the `rev` `1274c7b3e964429f`.

### 7.3 Levels

`level` is an optional difficulty, 1–255, on the scale named by the file's `level-scale` (absent: 1–5).
A converter from a system with its own scale writes its numbers and names the scale. An arrangement
without `level` is unrated; consumers that order by level SHOULD place unrated arrangements after rated
ones.

### 7.4 Provenance

For converters and generators: `meta` `source-kind`, `source-license`, `source-hash`, `tool`; arrangement
`status`, `review`, `from`, `ops`, `computed`, `absent` (§4.6). Checking a conversion (reference pitches,
playability, determinism) is the business of the pipeline, not of the format. Consumers SHOULD NOT
present generated, unreviewed arrangements as authored ones.

## 8. Comments

A **comment line** is a line whose first non-blank character is `#`; its text runs from `#` to the end
of the line without trailing blanks. A **trailing comment** — a blank, `#`, any text — is allowed on bar
lines, on the form line and on section lines (outside the quoted name). In key lines `#` is part of the
value; in lyric lines it is text; in extension data lines it is data.

Comments are **kept**:

- a comment line belongs to the **next element**: a block header, a key line, a section line, a bar
  line, the lyric lines of a bar (all of them share one place: their comments gather before the first
  lyric line), the form line, a line of an unknown block; comment lines after the last element belong to
  the end of the file;
- a trailing comment belongs to its line.

The canonical print (§15) puts each comment back at its element. Comments are outside every hash, outside
`rev`, outside the algebra and its laws, and are not carried by the projection of an arrangement.

```muss
# Before the track.
track guitar
  family: fretted
  # Before the instrument.
  instrument: guitar-6-std
  tuning: E2 A2 D3 G3 B3 E4
```

## 9. Integrity

Integrity is optional. A file without hashes is **free** and reads normally. A hash protects against
corruption, not forgery: authenticity needs a signature (§4.7).

Hash values (`hash-value`) are `<alg>-<hex>`. Version 1 knows `sha256` with exactly 64 lower-case hex
digits. Another shape is `bad-hash`; another algorithm is `unsupported-hash { alg }`. When a hash is
present the reader MUST verify it: a mismatch is `hash-mismatch { arrangement, expected, actual }` for an
arrangement and `hash-mismatch { expected, actual }` for the file.

### 9.1 Arrangement hash

The `hash:` key of an arrangement is `sha256-` and the SHA-256 of the canonical print (§15) of its
arrangement block **without** its `hash:` line and without comments, lines joined with LF, **no final
LF**. It covers everything the block writes (keys, sections, bars, lyric lines, form); edits of blanks and
comments do not change it. It does not cover what the arrangement inherits.

### 9.2 File hash

The `hash:` key of `end` is `sha256-` and the SHA-256 of:

- the canonical print of the head — `meta`, the tracks, the lyrics layers, the unknown blocks, separated
  by one empty line, without the version line, without hash lines and without comments — followed by
- the arrangement hashes (`sha256-…`, computed, whether written or not) in file order, one per line,

all lines joined with LF, no final LF. The head part covers tunings, defaults and titles that the
arrangement hashes alone would not. `signature` and `end` are not covered.

### 9.3 Extension data hash

`hash:` in an extension block is the SHA-256 of the data bytes (§4.5).

## 10. Model

A reader produces two kinds of immutable plain data. Every field is either written in the text or
follows from its place (§5.4); there is no derived state.

### 10.1 Work

The **work** is the file: its `id`; `meta` (title, titles by language, composer, artist, licence,
source, origin, level scale, requires, provenance keys, unknown keys); default `tempo`, `meter`, `key`;
tracks; lyrics layers; arrangements (a follower holds only the sections it writes and no form);
unknown blocks; the signature block; the `end` block; comments by element. Unknown keys, attributes,
techniques and blocks are kept so that they print back.

### 10.2 Song

The **song** is one arrangement as something to play: the work id; the arrangement id; the notation;
song metadata (title, titles, composer, artist, the arrangement's caption, level, level scale, status,
review, arranger, licence, source, origin, unknown `meta` keys); the resolved `tempo`, `meter`, `key`;
one track; every section; the form; the unknown blocks and lyrics layers of the work.

A fragment of a song is a song too (§12).

**Invariants of a song**: strings are trimmed, non-empty and free of control characters; ids are slugs;
notes of a beat are in the family's order (fretted: by string, bass first; keyboard: by sounding pitch,
low first) and distinct; techniques are in canonical order; chord marks are sorted by onset, distinct,
inside the bar and — in a notes bar — on a beat onset; durations are spellable (§5.6).

### 10.3 Projection and embedding

`arrangement(work, id)` projects arrangement `id` to a song:

- **sections**: those of the chain's root, in its order; each is taken from the nearest arrangement in
  the chain that writes it. For a section written by a non-root arrangement, its name, `role=` and
  `swing=` are the root's; its `ring`, `strum=`, `origin=`, unknown attributes and bars are its own;
- **form**, **tempo**, **meter**: the root's (tempo and meter falling back to the work's);
- **key**: the arrangement's, else the work's;
- **track**: the arrangement's track;
- metadata as in §10.2; the arrangement's own unknown keys stay in the work.

`embed(song)` is the work of that one arrangement — how a song or fragment is written as a file: the
song's metadata in `meta`, its tempo, meter and key as the work defaults, its one track, unknown blocks
and lyrics layers, and one arrangement with the song's id, caption, track, notation, level, arranger,
status, review, sections and form.

**Law W1**: `arrangement(embed(s), s.arrangement)` equals `s`.

## 11. Timeline

### 11.1 Play order

The **play order** of a section unrolls its repeats:

- A **repeat group** ends at a bar with `:|` (N passes). It starts at the last `|:` before it, or — when
  there is none — at the start of the section or right after the previous group. The bars with `ending=`
  that directly follow the `:|` bar are the group's **last ending**.
- For pass p = 1…N, the bars from the start to the `:|` bar play if they have no `ending=` or their
  `ending=` includes p; after the last pass, the last ending plays.
- Bars outside groups play once, with pass 1.

**Layout rules** (each group is checked once):

| Rule | Code |
| --- | --- |
| repeats do not nest | `nested-repeat` |
| every `\|:` is closed | `unclosed-repeat` |
| inside a group, the endings are one run of bars with equal passes, up to the `:\|` bar; the last ending's bars have equal passes and no repeat marks | `ending-layout` |
| no bar without `ending=` between endings | `bar-between-endings` |
| the last ending exists if there are endings inside, and includes pass N | `last-ending-pass { pass }` |
| inner and last endings together cover passes 1…N once each | `bad-endings { times }` |
| every ending belongs to a repeat | `ending-outside-repeat` |

```muss
section voltas
|: :2 0.6
| ending=1,2 :2 5.5
| ending=1,2 :2 5.5{t} :|x3
| ending=3 :2 0.4
```

plays bars 1 2 3 1 2 3 1 4 (passes 1 1 1 2 2 2 3 3).

The play order of the song is the form's entries in order, each entry playing its section's play order.
A song plays at most 4000 bars (`song-too-long { bars, limit }`).

### 11.2 Played bars and two tick systems

Each **played bar** records: the form entry (from 0), the occurrence of its section id in the form
(from 1), the section, the written bar (from 0), the pass (from 1), its start, duration, and the meter,
tempo, strum, swing, key, dynamic and hairpin in effect (§5.4).

Two tick systems exist and MUST NOT be confused:

- **performance ticks**: from 0 at the first form entry, bars in play order — what sounds, loops and
  transport positions use;
- **document ticks**: the sections in written order, each once, bars as written, a repeat once — what a
  score or tab view shows and selects.

A performance tick maps to exactly one document tick (the played bar sounding at that tick, plus the
offset into it); a document tick maps to every performance tick that plays it (a bar in a repeat plays
more than once). Seconds follow from the tempo in effect: one tick lasts 60 / (tempo × 960) seconds.

### 11.3 Spots and spans

A **spot** `{ at, bar, pass }` is the start of a played bar: form entry `at` (from 0), written bar `bar`
(from 0), pass `pass` (from 1). The end of a song is the spot `{ at: form length, bar: 0, pass: 1 }`.
A **span** `{ from, to }` is the played bars from `from` (included) to `to` (excluded), in play order.
`whole(song)` is `{ from: {0, 0, 1}, to: {form length, 0, 1} }`. A spot that is not a played bar is an
error of the caller.

Spans are plain data: they serialise to JSON (the corpus uses
`{ "from": Spot, "to": Spot, "ref"?: SongRef }`).

## 12. Song algebra

A piece of a song is a song: it prints, reads, checks, unrolls and plays with the same functions as a
whole one. The algebra is defined on songs (§10.2). Its operations are pure and their errors are data.

### 12.1 `slice(song, span, ref?)`

The played bars `span` of `song` as a song:

1. Every form entry the span touches becomes **one section** of the result, in order; the result's form
   lists them. Section ids keep the source id; a later occurrence takes the first free of `id-2`,
   `id-3`, ….
2. An entry the span covers entirely is copied as is. An entry the span cuts keeps the played steps
   `[a, b)` of its section's play order:
   - a repeat group all of whose played steps lie within `[a, b)` is kept as written, with `|:` written
     on its first bar — unless it begins the cut and the cut's first bar *leans* on the bar before it
     (below), in which case it is unrolled;
   - every other played step becomes a plain bar (no `|:`, `:|`, `ending=`).
3. When the cut does not start at the entry's start (`a > 0`), the first bar *leans* if, in a chart, it
   has no chord at its start, or, in notes, the first beat of some voice has a tied note. Then:
   - chart: the chord sounding at the end of the previous played step (the last mark found scanning
     back) is written at the start of the first bar;
   - notes: the ties in the first beat of every voice of the first bar are removed — a tie whose origin
     is cut off becomes a struck note.
4. **Stamping** (the positional rule, §5.4): for each bar of a cut section, compare the value in effect
   in the new section (written on the bar, else carried from the previous bar of the new section, else
   the section start) with the value in effect at the bar's source place; where they differ, write the
   source value on the bar. This applies to `meter=`, `tempo=`, `strum=`, `swing=` (straight is 0.5),
   `key=` (`key=none` where the source had no key but the new place would have one), `dyn=` and
   `hairpin=`.
5. **Strum rotation**: every strum pattern of a cut section (the section's and the bars', stamped ones
   included) has its bars rotated left by `a mod n` (n = the pattern's bars), so each played bar keeps the
   pattern bar it had.
6. **Origin**: with `ref` (the source's `SONG~ARR@REV`), every section records
   `origin=REF:SECTION#OCC/BAR[*PASS]` — the source section id, its occurrence in the source form, the
   written bar and pass of its first played step (`*PASS` only when the pass is above 1) — and the
   result's `meta` origin is `[ref]`. Without `ref`, whole entries keep the origin they had and cut ones
   have none.

### 12.2 `concat(a, b)`

`b` after `a`. Errors (data): `incompatible-notation` when the notations differ, then
`incompatible-track` when the tracks differ in family, instrument, capo or tuning (frets may differ).
Otherwise:

- an empty `b` gives `a`; an empty `a` gives `b`;
- the form is `a.form` followed by `b.form`; sections of `b` whose ids `a` uses are renamed to the first
  free `id-2`, `id-3`, …;
- `b`'s sections keep their meaning: on the first bar of each, where that bar does not write the
  attribute, `meter=` and `tempo=` are stamped when `b`'s song meter or tempo differs from `a`'s, and
  `key=` is stamped with `b`'s key when it differs from `a`'s (`key=none` when `b` has no key and `a`
  has one);
- metadata is `a`'s, with origins the union of both (`a`'s first, duplicates removed); lyrics layers are
  the union by id, `a`'s first; the track is `a`'s with `frets` the larger of the two.

### 12.3 `empty`, `repeat`, `whole`

- `empty(like)`: `like` with no sections and an empty form — the identity of `concat` (its track and
  notation still count).
- `repeat(song, n)`, n ≥ 0: the form repeated n times; `repeat(song, 0)` is `empty(song)`.
- `concatAll(s1, s2, …)`: `concat` from the left, stopping at the first error.
- `whole(song)`: §11.3.

### 12.4 Laws

`≡` means: the same timeline (§11) and the same notes, strokes and chords at the same times.

1. `slice(d, whole(d)) ≡ d`.
2. `concat` is associative; `empty` is its identity on both sides.
3. `concat(slice(d, [x, y)), slice(d, [y, z))) ≡ slice(d, [x, z))`, except a tie across `y`, which the cut
   strikes.
4. Durations add: the ticks of `concat(a, b)` are those of `a` plus those of `b`; the ticks of a slice
   are those of its played bars.
5. A slice prints as a file: the canonical print of `embed(slice(…))` reads back without errors into an
   equal model.
6. The music of `slice(d, s)` is the music of `d` within `s`, shifted to 0.

**Laws of the work:**

- **W1** embedding: `arrangement(embed(s), s.arrangement) = s`.
- **W2** the projection of a valid work is a valid song, and `embed` of it prints as a file that reads.
- **W3** a follower has its leader's `rev` and the same play order (strum aside).
- **W4** `mix` is the concatenation of slices (§12.5) — this law is its definition.
- **W5** a skipped section of a follower is its leader's section.
- **W6** reading the canonical print gives the same work, and the canonical print is a fixed point.

Algebra results are not checked against the limits (§14): printing a large concatenation may produce a
text that a reader refuses.

### 12.5 `mix(work, base, { section: arrangement })`

A song of the work with some sections taken from other arrangements: the form of `base`, each listed
section from the named arrangement. Errors (data, with the offending name in `at`):
`unknown-arrangement`, `unknown-section` (not a section of `base`), `unaligned` (a different `rev`),
`incompatible-notation`, `incompatible-track`. Definition: cut the form of `base` into maximal runs of
consecutive entries that come from one arrangement; `slice` each run from that arrangement's projection
with `ref = work~arrangement@rev`; `concatAll` the pieces.

*Note.* The definitions in this section are generic over families. The reference implementation defines
`mix`, and the music in ticks it relies on, for the `fretted` family only; other families follow with
their modules.

### 12.6 Origin records

A **song reference** `song-ref` is `SONG~ARR@REV`: the work id, the arrangement id, the `rev`. A
reference without `~ARR` is `bad-origin`. A **section origin** `section-origin` is
`REF:SECTION#OCC/BAR[*PASS][+TICK]`: occurrence from 1, written bar from 0, pass from 2 (absent: 1).
`+TICK` (ticks into the bar, from 1) is reserved: version 1 cuts whole bars and never writes it, but a
reader MUST accept and keep it.

Because a cut repeat is unrolled, the k-th played bar of a fragment section is the k-th played bar of
the source counted from its origin; resolving an origin needs the source song. Given a function from a
reference to a song (or nothing):

- **origin of a position**: for the played bar of the fragment at a performance tick, find the source
  timeline of its section's origin, the source form entry with that section id and occurrence, and in it
  the played bar with the origin's bar and pass; step forward by the played bar's index within its
  fragment entry. A missing origin, a missing source, an occurrence not found, or a step past the entry
  gives nothing.
- **spans of origin**: map every played bar of the fragment this way and merge consecutive bars of the
  same reference with consecutive source positions into runs; the result is a list of (reference, span)
  — one for a slice, one per contiguous piece for a concatenation — or nothing if any bar is unmapped.

## 13. Errors and warnings

### 13.1 Issues

Every problem is data: an **issue** has a severity (`error` or `warning`), a code from `codes.json`, a
place (line, column, length ≥ 1, in code points), arguments (name → value, values without blanks), and
optionally a hint (what the author probably meant). A reader MUST NOT fail in any other way (no
exceptions, no crash) on any input.

- **Error**: the text is refused; the reader returns the full list of issues.
- **Warning**: the text is read; the reader returns the work and the warnings.

Issues are sorted by line, then column, then code, then the argument text — the arguments as
`name=value` sorted by name and joined with one SPACE — all strings compared in code-point order (§16).
The exact place of each issue is fixed by the corpus.

### 13.2 Phases

1. **Lexis**: size (`too-large`), BOM, NFC (`not-nfc`), the version line (`bad-header`,
   `unsupported-version`). A failure here ends reading with that single issue.
2. **Syntax**, line by line with recovery: line length and control characters, blocks, keys, sections,
   bars (an error in a bar stops only that line), lyric lines, family atoms, and checks of single values
   and references between blocks (among them `unknown-track` and `bad-follows`). Issues already reported do not cause cascades of `missing-…` issues.
3. Only when phase 2 found no error — **checks of the work**: `unused-track`, `level-above-scale`, the
   skeleton of followers (§7.1); then the musical rules (§5, §11.1) on the projection of every arrangement
   whose skeleton is sound (a problem in a section inherited by several arrangements is reported once,
   at the arrangement that writes it); then the hashes (§9).

### 13.3 The code list

`codes.json` is the closed list of codes for this edition:
`{ "format": 1, "codes": [ { "code", "severity", "phase", "args", "description", "since" } ] }`.
A reader MUST NOT report a code outside the list, MUST report each code with its listed severity, and
MUST use only its declared argument names.

**The list grows.** A code is an output of readers, not an input of the format, so a new code does not
break files. Each code records in `since` the edition of this specification that introduced it. A program
that shows or processes codes MUST accept a code it does not know (showing its description, or a generic
text by severity). No code is added in advance: every code has a corpus case.

Hints and descriptions are not part of the contract: a reader words them as it likes, in any language.

## 14. Limits

The input is untrusted; beyond these limits a text is refused, not played.

| What | Limit | Code |
| --- | ---: | --- |
| text (UTF-8 bytes) | 512 KiB | `too-large` |
| line | 2000 code points | `line-too-long` |
| arrangements / tracks / lyrics layers | 16 / 8 / 8 | `too-many-arrangements`, `too-many-tracks`, `too-many-lyrics` |
| voices in a bar; declared voices | 4; 1–4 | `too-many-voices`; `bad-voices` |
| passes of `:\|xN` | 2–16 | `bad-repeat-count` |
| form entries | 256 | `form-too-long` |
| played bars (repeats × form) | 4000 | `song-too-long` |
| tempo; meter numerator | 20–400; 1–64 | `bad-tempo`; `bad-meter` |
| level; level-scale | 1–255 | `bad-level`; `bad-level-scale` |
| swing | 0.5–0.75 | `bad-swing` |
| tuning strings; capo; frets | 2–12; 0–24; 1–36 | `bad-tuning`; `bad-capo`; `bad-frets` |

Every number has a bounded number of digits (§16).

## 15. Canonical print

Every work has exactly one canonical text. Reading the canonical print of a work gives the same work, and
printing it again gives the same text (W6). Hashes are computed over it (§9).

**Layout.**

- `muss 1`, LF as line end, one empty line between blocks, LF after the last line.
- Block order: `meta`, the tracks, the lyrics layers, the unknown blocks (the head), the arrangements in
  file order, `signature`, `end`.
- Keys of `meta`, `track`, `lyrics`, `arrangement`, `signature` and `end` are indented by two spaces and
  written `key: value`.
- Sections, bars, lyric lines and the form line of an arrangement are not indented and have no empty
  lines between them.
- Unknown and extension blocks: the word, a SPACE and the head (if any); then each kept line indented by
  two spaces.

**Key order.** Known keys in the order below; then unknown and `x-` keys sorted (code-point order).

| Block | Order |
| --- | --- |
| `meta` | `id`, `title`, `title-<lang>` (by tag), `composer`, `artist`, `license`, `source`, `tempo`, `meter`, `key`, `origin`, `level-scale`, `requires`, `source-kind`, `source-license`, `source-hash`, `tool` |
| `track` | `family`, `instrument`, `voices`; for `fretted` only: `tuning`, `capo`, `frets` (always printed, defaults included) |
| `lyrics` | `lang`, `author`, `of`, `license`, `source`, `status` |
| `arrangement` | `track`, `notation` (only when `chart`), `level`, `follows`, `key`, `tempo`, `meter`, `arranger`, `status`, `review`, `from`, `ops`, `computed`, `absent`, then unknown keys, then `hash` last |
| `signature` | all keys sorted |
| `end` | `hash` |

Values: `key: D major` (tonic, SPACE, mode); `meter: 6/8`; lists in `ops`, `computed`, `absent` joined by
`,` without blanks; `requires`, `voices`, `tuning`, `origin` joined by one SPACE. Captions and section
names are quoted with `\` before `"` and `\`.

**Section line**: `section`, id, quoted name, then `role=`, `ring`, `strum=`, `swing=`, `origin=`, then
unknown attributes sorted (a bare flag without `=`), separated by one SPACE.

**Bar line**: `|` or `|:`, then attributes in the order `ending=`, `meter=`, `tempo=`, `strum=`, `swing=`,
`key=`, `dyn=`, `hairpin=`, then unknown attributes sorted; then the content; then `:|` (2 passes) or
`:|xN`; all separated by one SPACE. `key=` is written `Tonic-mode` or `none`.

- **Notes bar**: voices joined by ` & `. A voice: its label, then its items. A duration is written before
  the first beat and wherever it changes, in canonical spelling (§5.6). A chord mark is written before
  the first beat, in voice order, whose onset it sits on, once. Notes of a group in family order (§10.2);
  techniques in family order (below).
- **Chart bar**: the slots on the coarsest grid that places every chord mark: the slot length is the
  greatest common divisor of the bar's ticks and every mark's onset; a slot is the mark at its onset or
  `-`. (`[Dm] - [G] -` prints `[Dm] [G]`.)
- **Chord marks**: the canonical ASCII symbol (Appendix A) or `[N.C.]`.
- **Numbers**: shortest decimal form (§16).

**Techniques.**

- `fretted`, on a note: `t`, `x` (only when the fret is not 0; a dead note on fret 0 prints `x.N`), `g`,
  `acc`, `vel N`, then `h`, `sl`, `b N` / `br N`, `v`, `nh`, `pm`, `lr`, then unknown techniques sorted by
  text; beat techniques after them: `bd`/`bu`, then `sd`/`su`.
- `keyboard`, on a note: `t`, `f N`, `st`, `g`, `acc`, `vel N`, then unknown techniques as written; then
  the beat technique `roll`.
- opaque families: as written.
- A single-note beat prints its beat techniques in the note's braces; a group prints them after `)`. In
  an opaque family, whose reader cannot tell a note's techniques from the beat's, a single-note beat with
  beat techniques prints as a group of one: `(hi){x-acme-swell}` (in the braces of `hi` they would read
  back as the note's).

**Lyric lines**: under their bar, in the order of the declared layers, within a layer the line without a
stanza first, then by stanza; the default layer is written without its id: `"`, `"2`, `"fr`, `"fr.1`;
tokens separated by one SPACE.

**Comments** (§8): a comment line is printed right before its element, indented like it (two spaces
before a key line or a line of an unknown block, none otherwise); comments of a block header come after
the empty line that separates blocks. A trailing comment follows its line after one SPACE. Comments of a
key that the print omits (`notation: notes`; `hash:` when printing without hashes) are printed before the
next printed element after the block's keys. Comments of the end of the file follow the last line, with
no empty line before them.

Repositories that hold content SHOULD keep files in canonical print; comments are allowed in it.

## 16. Rules that must agree in every language

Five places where implementations in different languages drift apart unless the rule is stated:

1. **Order by code point.** Every string comparison the format defines (issue ordering, sorted keys and
   attributes, title tags) compares Unicode code points — as UTF-8 bytes compare — not UTF-16 code units.
2. **Bounded numbers.** Every number in the text has a bounded count of digits, so it fits a 32-bit
   integer and prints without an exponent; a longer number is the code of its place, never an overflow:
   fret and string label ≤ 2 digits (`bad-fret`, `bad-note`); technique numbers ≤ 3 integer + 3 fraction
   digits (`bad-effect`); repeat passes, tempo and level ≤ 3 digits; the version number ≤ 6 digits;
   `swing` ≤ 3 + 6 digits; origin occurrence and bar ≤ 4 digits, pass ≤ 2, tick ≤ 6; `rev` 1–64 hex
   digits. Decimals are printed in shortest form: no leading zeros in the integer part (`0` before a
   point), no trailing zeros in the fraction, no point without a fraction (`0.60` prints `0.6`, `2.0`
   prints `2`).
3. **Line ends.** LF or CR LF. A lone CR is `control-char { code: U+000D }`, and the line reads on with a
   SPACE in its place.
4. **NFC by the host's Unicode.** Normalization uses the host's Unicode tables. The corpus uses only
   characters assigned long ago (before Unicode 13), on which all implementations agree; on newer
   characters the verdict of `not-nfc` may depend on the host's Unicode version.
5. **Hints and words are outside the contract.** The corpus compares place, code, severity and
   arguments; the hint and the description are the implementation's choice.

## 17. Conformance

### 17.1 Levels

- **Reader**: reads and prints `muss 1` with the families `fretted` and `keyboard`, and passes the
  `valid/` and `invalid/` cases of the corpus and their facts.
- **Reader and algebra**: also implements §12 and passes the `algebra/` cases.

A reader MAY register further family modules; the corpus is read with exactly `fretted` and `keyboard`.
The canonical print of an opaque family keeps atoms and techniques as written, so a reader without a
family module prints and hashes a canonical file identically to one that has the module.

### 17.2 The corpus

Files are stored byte for byte: CR LF, BOMs and lone CRs are part of some cases.

- **`valid/NAME.muss`** reads without errors. `NAME.expected.muss` is the canonical print of the work,
  byte for byte, and reads back to the same work and print. `NAME.expected` lists the warnings (absent or
  empty: none). `NAME.facts.json` gives every arrangement in file order with its `rev` and computed hash,
  and the computed file hash: `{ "arrangements": [ { "id", "rev", "hash" } ], "hash" }`.
- **`invalid/CODE/CASE.muss`** has one defect. `CASE.expected` lists every issue the reader reports, in
  order. The directory is named after a code, which is among the lines; every code of `codes.json` has a
  directory.
- **`algebra/NAME.muss`** is a work; `NAME.span.json` is a span of played bars of its first arrangement
  (`{ "from": Spot, "to": Spot, "ref"?: SongRef }`, SongRef `{ "song", "arrangement", "rev" }`);
  `NAME.expected.muss` is `slice` of that arrangement's projection, embedded and printed canonically. It
  reads back without warnings.

### 17.3 The issue line

```
LINE:COLUMN:LENGTH SEVERITY CODE [NAME=VALUE ...]
```

`LINE` from 1; `COLUMN` (from 1) and `LENGTH` in code points; `SEVERITY` is `error` or `warning`;
arguments sorted by name, values printed as they are (numbers in decimal); lines in the order of §13.1.

Examples (hash values abbreviated here; real lines carry them in full):

```
19:3:4 error hash-mismatch actual=sha256-b988…b3 arrangement=tab expected=sha256-0000…00
15:11:5 warning opaque-family family=voice
```

## 18. Reserved for future versions

Named now so that later editions do not break readers of today. None of these is defined by version 1.

- **`requires:` features**: `tracks` (an ensemble: several tracks in one arrangement), `pickup` (an
  anacrusis), `grace` (grace notes), `microtones` (pitch deviation in cents; a model of pitch SHOULD leave
  room for it), and fractional tempo. Pieces smaller than a bar belong here too: version 1's algebra unit
  is the whole bar, and origin `+TICK` is reserved for them.
- **Signatures**: verification of `signature` blocks over the file hash (§4.7).
- **Bundles**: several works in one text, `.mussb`, `text/vnd.muss-bundle`, joined at their version
  lines. Nothing passes between works: each work in a bundle is a byte-for-byte copy whose meaning, hashes
  and signature do not depend on its neighbours. A streaming reader relies on `end`.
- **Families**: modules for `wind`, `percussion`, `bowed`, `voice`, `light`, `dance` (§6.3). A new family
  is a module for its atom, not a new format.
- **Words**: the checks of §5.9 (as warnings), renumbering of stanzas by `slice`, and lyric lines with
  their own rhythm (tokens starting `:N`).
- **`doubt=`** parsing (§5.3).
- **A lossless syntax tree** for editors (order and comments beyond §8).
- **Version 2**: any change of time, pitch or structure without `requires:`; an upgrade function from
  version 1 text.

## 19. MIDI (outside the format)

MIDI is not part of `muss 1`: a reader conforms without it, and nothing here changes what a file means.
This section fixes what the export of a song to a Standard MIDI File (SMF) gives, so that tools agree on
it, and what an SMF reader of a `muss` toolchain takes. The Rust crate implements both (`read_smf`,
`write_smf`, `song_to_smf`); `corpus/midi/` holds the expected files. The import of MIDI into `muss`
(quantization, voices, fretting) is outside this specification.

### 19.1 Export

`song_to_smf(song, options)` plays one arrangement's song (§10.2) into an SMF of **format 1**, division
**960** ticks per quarter (the ticks of §11), so a tick of the timeline is a tick of the file:

| `muss` | MIDI |
| --- | --- |
| the timeline (§11): form, repeats and voltas | played in order, unrolled: the file has the performance ticks |
| track 0, the conductor | track name = the work's `title` |
| the meter of the played bars | time signature (meta 0x58) at bar 0 and wherever it changes; clocks per click 96/den, 8 thirty-seconds a quarter |
| the key in effect (`key:`, `key=`) | key signature (meta 0x59) where it is first given and wherever it changes; `key=none` after a key writes C major; a key of more than 7 accidentals is not written |
| the tempo of the played bars | tempo (meta 0x51) at 0 and wherever it changes, 60 000 000 / tempo microseconds a quarter, rounded |
| every entry of the form | marker (meta 0x06): the section's name, else its id |
| track 1, the notes | track name = the arrangement's name, else its id; a program change at 0; channel 0 |
| a `fretted` note | the sounding pitch of its position (tuning, capo, fret; `nh` the harmonic; a bend its held target, rounded to the semitone) |
| a `keyboard` note | its sounding pitch |
| ties `t` | one note: a tied note lengthens the note it continues (joined at the written end of the chain) |
| the dynamic in effect | velocity `pp` 33, `p` 49, `mp` 64, `mf` 80, `f` 96, `ff` 112, `fff` 127 |
| `g`, `acc` | velocity × 9/16, × 5/4 (the ratios of a pattern's ghost and accented strokes to a plain one), at most 127 |
| `vel N` | velocity N, whatever the dynamic |
| `x` (dead note) | at most a thirty-second long; in a tied chain, the last note's part only |
| `st` (staccato) | half its length; in a tied chain, the last note's part only (`C4{st} C4{t}` is one note of the whole length) |
| a chart (§5.8) | the strum pattern in effect strikes a voicing of the chord in effect (below) |

Every track ends (End of Track) at the end of the song. Note-offs are written as `8n key 64`; at one tick
note-offs come before note-ons, each in key order. A key never sounds twice at once on a channel: an onset
while it sounds ends the earlier note there (two onsets at one tick are one note, the louder).

**Programs** (General MIDI, from 0): `fretted` 25 (steel-string guitar), 24 when the instrument id names
`nylon` or `classical`, 33 when it names `bass`; `keyboard` 0. An option sets another program and the
channel. A track without notes (a family without a module) has no program change, whatever the option.

**Charts.** The voicing of a chord on a `fretted` track: from the lowest string that reaches the bass (the
slash bass, else the root) within frets 0–4 above the capo, every string at its lowest fret 0–4 that
sounds a chord tone; strings below it, and strings with no tone in reach, are silent (`C` is x32010, `D`
xx0232). On a `keyboard` track: the bass in octave 3, every chord tone once in octave 4. N.C. is silent.
A down strum strikes every string of the voicing (or the `n` thinnest with `:n`), an up strum the `n`
thinnest (4 unless written); a pick strikes the lowest string (`p`), the next one up (`p'`) or the rank
from the top (`a`, `m`, `i`, `1`–`9`). Velocity = the dynamic's velocity × the stroke's loudness / 0.8. A
struck string rings until it is struck again, a muted hit or a damp, a change of the chord's voicing or
the end of the form entry; a muted hit (`x`) sounds a thirty-second at most; a miss strikes nothing.

**Lost**: hairpins, swing, articulations without an entry above (`h`, `sl`, `v`, `pm`, `lr`, `f N`,
`roll`, pick and brush directions), the brush spread, lyrics, comments, levels and every other
arrangement. Families without a module (§6.4), `percussion` among them, export the conductor and a note
track without notes. Arrangements of one work are alternatives, not parts: an export plays one;
`songs_to_smf` puts several (a part each, the conductor from the first) on channels from the option's,
skipping 9 unless it is the first; a song for which no channel is left (past 15, or 16 from channel 9) is
an error, never a shared channel.

### 19.2 Reading

`read_smf(bytes)` takes an SMF of format 0 (exactly one track), 1 or 2 (tracks read as they are, as
independent sequences) with a division in ticks per quarter, and gives every track's events at
**absolute ticks** and the tick of its End of Track:

- chunks: `MThd` first (at least 6 bytes, more skipped), then exactly as many `MTrk` chunks as the header
  counts; chunks of other types are skipped wherever they stand; fewer than 8 bytes at the end are
  ignored;
- events: delta times of at most 4 bytes; running status (a meta or system exclusive event cancels it);
  note-off and note-on (velocity 0 is kept as a note-on and ends the note), polyphonic and channel
  pressure, control change, program change, pitch bend; system exclusive (`F0`) and escape (`F7`) kept as
  data; meta events: tempo, time and key signature typed, text events (types 0x01–0x0F) as their bytes,
  any other meta event as data. End of Track ends the track (the bytes after it in its chunk are ignored);
  a track without one ends at its last event.

A file that does not satisfy this is refused with the first problem found: a code and the byte offset,
from 0. The codes: `not-smf`, `bad-header`, `bad-format`, `smpte-division`, `bad-division`, `track-count`,
`too-many-tracks`, `truncated`, `bad-vlq`, `no-running-status`, `bad-status` (0xF1–0xF6, 0xF8–0xFE),
`bad-data`, `bad-meta` (End of Track with data; tempo, time or key signature of the wrong length; a tempo
of 0; a key of more than 7 accidentals or a mode other than 0, 1), and the limits: `too-large` (16 MiB),
`too-many-tracks` (1024), `too-many-events` (4 194 304 in all). A reader never allocates by a length or a
count it was told rather than one it has read.

**Notes.** `smf_notes(smf)` pairs note-ons with note-offs, each track on its own: a note starts at a
note-on with a velocity above 0 and ends at a note-off of the same channel and key (a note-off event, or a
note-on with velocity 0); first in, first out — a note-off ends the earliest note of its channel and key
still sounding, so a key struck twice before its note-off sounds twice; a note-off with no such note is
ignored; a note still sounding at the end of its track ends at its End of Track; a note-off at the tick of
its note-on gives a note of length 0. The notes are ordered by their start, then by track, then as their
note-ons stand in the file.

The writer is canonical: the header of 6 bytes, every event with its full status byte (no running
status), delta times in the shortest form, End of Track at the track's end. Reading what it wrote gives the
same events. It never writes what a reader refuses: values out of range are masked or brought into range
(a tempo to 1–0xFFFFFF, a key to −7…7, format 0 with other than one track as format 1), and a text or
other meta event carrying the number of End of Track, tempo, time or key signature is not written.

---

## Appendix A. Chord symbols

A chord mark holds `N.C.` or a chord symbol in international letter notation:

```
symbol  = root quality [ "/" bass ]
root    = letter [ accidentals ]          letter: A B C D E F G
bass    = letter [ accidentals ]
accidentals = up to two of one kind: "#" or "♯" (sharps), "b" or "♭" (flats)
```

Parsing has no guesswork:

1. the root: the letter and up to two accidentals of one kind (`C#b` stops after `#`);
2. the bass: scanning `/` from the right, the first `/` followed by a complete note (and nothing else) is
   the bass separator (`6/9/E` is `6/9` over E);
3. the quality: the rest, normalised by replacing `♭`, `♯` with `b`, `#` and dropping `(` and `)`, MUST
   match exactly one accepted spelling below (case matters: `M7` is not `m7`; no prefix matching).

The chord MUST be spellable: every tone must need at most two accidentals (`Cbdim7` is not). Errors,
given as `bad-chord { reason }` at the offending part: `empty`, `unknown-root`, `unknown-quality`,
`unspellable`. Equality is written equality: `C#` and `Db` differ.

The canonical print is the root, the canonical symbol in ASCII (`♭` → `b`, `♯` → `#`), and `/bass`.

| Canonical (ASCII) | Intervals | Also accepted |
| --- | --- | --- |
| *(empty)* | 1P 3M 5P | `M` `maj` `Maj` |
| `m` | 1P 3m 5P | `min` `mi` `-` |
| `5` | 1P 5P | |
| `dim` | 1P 3m 5d | `°` `o` |
| `aug` | 1P 3M 5A | `+` `+5` |
| `sus2` | 1P 2M 5P | |
| `sus4` | 1P 4P 5P | `sus` |
| `6` | 1P 3M 5P 6M | `M6` |
| `m6` | 1P 3m 5P 6M | `min6` `-6` |
| `7` | 1P 3M 5P 7m | `dom7` |
| `maj7` | 1P 3M 5P 7M | `M7` `Maj7` `ma7` `Δ` `Δ7` |
| `m7` | 1P 3m 5P 7m | `min7` `mi7` `-7` |
| `m7b5` | 1P 3m 5d 7m | `ø` `ø7` `m7-5` `-7b5` `min7b5` |
| `dim7` | 1P 3m 5d 7d | `°7` `o7` |
| `7sus4` | 1P 4P 5P 7m | `7sus` |
| `add9` | 1P 3M 5P 9M | |
| `9` | 1P 3M 5P 7m 9M | |
| `m(maj7)` | 1P 3m 5P 7M | `mMaj7` `mM7` `-maj7` `minmaj7` |
| `m(add9)` | 1P 3m 5P 9M | |
| `m9` | 1P 3m 5P 7m 9M | `-9` |
| `maj9` | 1P 3M 5P 7M 9M | `M9` `Δ9` |
| `6/9` | 1P 3M 5P 6M 9M | `69` `6add9` |
| `m6/9` | 1P 3m 5P 6M 9M | `m69` `-69` |
| `7b5` | 1P 3M 5d 7m | `7-5` |
| `7#5` | 1P 3M 5A 7m | `aug7` `+7` `7+5` `7+` |
| `7b9` | 1P 3M 5P 7m 9m | `7-9` |
| `7#9` | 1P 3M 5P 7m 9A | `7+9` |
| `9b5` | 1P 3M 5d 7m 9M | `9-5` |
| `9#5` | 1P 3M 5A 7m 9M | `aug9` `9+5` `+9` |
| `9#11` | 1P 3M 5P 7m 9M 11A | |
| `7#11` | 1P 3M 5P 7m 11A | |
| `11` | 1P 3M 5P 7m 9M 11P | |
| `m11` | 1P 3m 5P 7m 9M 11P | `-11` |
| `maj11` | 1P 3M 5P 7M 9M 11P | |
| `13` | 1P 3M 5P 7m 9M 13M | |
| `maj13` | 1P 3M 5P 7M 9M 13M | |
| `maj7b5` | 1P 3M 5d 7M | |
| `maj7#5` | 1P 3M 5A 7M | `+maj7` `maj7+5` |
| `m(maj7)b5` | 1P 3m 5d 7M | |
| `m(maj9)` | 1P 3m 5P 7M 9M | |
| `m(maj11)` | 1P 3m 5P 7M 9M 11P | |

The canonical symbol and its ASCII form are always accepted (so `m7♭5`, `7♯9` read too). Interval names:
number and quality (P perfect, M major, m minor, A augmented, d diminished).

## Appendix B. Strum patterns

The value of `strum=` describes the right hand in a chart. A pattern bar is divided **equally** among its
steps, so durations are never written: `D-DU-UDU` is eight eighths in 4/4, `>DDDD` four quarters.

```
pattern = bar { "|" bar }
bar     = step { step }
step    = [ ">" ] ( atom | group )          ">" — accent
group   = "[" layer { "," layer } "]"       layers sound together; each layer divides the step equally
layer   = step { step }
atom    = strum [ ":" n ] | "x" [ ":" n ] | pick | "-" | "."
strum   = "D" | "U" | "d" | "u"             lower case: ghost strokes
pick    = "p" [ "'" ] | "i" | "m" | "a" | n
n       = "1" … "9"
```

| Symbol | Meaning |
| --- | --- |
| `D`, `U` | strum down, up; `:n` — only the n thinnest strings |
| `d`, `u` | ghost strum down, up |
| `x` | muted hit; its direction follows the hand |
| `p`, `p'` | bass, alternate bass |
| `a`, `m`, `i`, `1`–`9` | treble string by rank: `a` = 1 (highest), `m` = 2, `i` = 3 |
| `-` | a miss (the hand passes over the strings) in a bar with strums; a rest in a picking bar |
| `.` | damp the strings |

Blanks inside a pattern are SPACE and TAB only (U+0020, U+0009) and are insignificant; no other
character counts as whitespace. In `muss` a strum value contains no blanks (it is an attribute value).
The canonical text of a pattern has no whitespace; readers of `muss` keep the written value as is.

**Errors** (the `reason` of `bad-strum`, with `offset` the 0-based position in the pattern text):
`empty`, `unknown-symbol`, `unclosed-group`, `stray-close`, `empty-group`, `empty-bar`,
`dangling-accent`, `bad-count` (`:n` must be one digit 1–9), `uneven-bar` (the bar's ticks do not divide
by its steps), `uneven-group` (a step's ticks do not divide by a layer's steps), `bar-in-group`,
`bad-meter`.

**The pendulum.** A strumming hand swings down and up on a steady unit whether it hits the strings or
not: down strokes land on even multiples of the unit, up strokes on odd ones. For each pattern bar, the
hand strokes are the strums and muted hits. The unit is the first of eighth (480 ticks), sixteenth (240),
thirty-second (120), quarter (960) on whose multiples every hand stroke lies with every written direction
matching its parity. When no unit fits, the grid is the first of those units on which every hand stroke
lies (else the bar's step length); each strum on that grid whose direction differs from the hand's
direction there (down on even multiples) is `against-pendulum { expected, offset }`, `expected` being
`down` or `up`.

---

## Appendix C. Instrument registry (non-normative)

This appendix is **non-normative**: a reader conforms without it, and nothing here changes what a file
means. Readers do not resolve the track key `instrument:` (§4.3); the only id a reader knows is
`piano-88`, whose range the `keyboard` family checks (§6.2).

`spec/instruments.json` (its shape: `spec/instruments.schema.json`) lists instrument ids and their facts
for tools that pick, describe or set up an instrument — a converter that needs a bass, an editor's tuning
menu. Each instrument has an `id` (a slug, what `instrument:` writes), its `family` and an English `name`;
a `fretted` one has `strings`, `frets` and `tunings` — named tunings, each an `id`, a `name` and `pitches`
(the open strings from the bass string up, exactly as `tuning:` writes them), the default first; a
`keyboard` one has its `range`, the lowest and the highest key.

| Id | Family | Facts |
| --- | --- | --- |
| `guitar-6-std` | fretted | 6 strings, 24 frets; `standard` E2 A2 D3 G3 B3 E4, `drop-d`, `eb-std` (half step down), `d-std`, `drop-c`, `open-g`, `dadgad` |
| `guitar-7-std` | fretted | 7 strings, 24 frets; `standard` B1 E2 A2 D3 G3 B3 E4, `drop-a` |
| `guitar-12-std` | fretted | 12 strings in 6 courses, 20 frets; `standard` E3 E2 A3 A2 D4 D3 G4 G3 B3 B3 E4 E4 |
| `bass-4-std` | fretted | 4 strings, 24 frets; `standard` E1 A1 D2 G2, `drop-d` |
| `bass-5-std` | fretted | 5 strings, 24 frets; `standard` B0 E1 A1 D2 G2 |
| `bass-6-std` | fretted | 6 strings, 24 frets; `standard` B0 E1 A1 D2 G2 C3 |
| `ukulele-std` | fretted | 4 strings, 18 frets; `standard` G4 C4 E4 A4 (re-entrant), `low-g` |
| `piano-88` | keyboard | A0–C8 (MIDI 21–108) |
| `piano-61` | keyboard | C2–C7 (MIDI 36–96) |

The readers carry the registry as data (`instrument(id)`, `instruments()`); the JSON file is the source
and a test of each reader holds its table equal to it. Ids are added, never renamed; an id a tool does not
find is not an error of the file.

## Appendix D. General MIDI drum map (non-normative)

This appendix is **non-normative**, like §19: it serves tools that read or write drums in MIDI. The atoms
of the reserved family `percussion` are not defined by version 1 (§6.3).

`spec/gm-drums.json` names every key 35–81 of the General MIDI percussion channel (channel 10, `9` from 0)
with a short kebab-case name, and gives the name General MIDI uses. Every name is a `kit-atom` of the
grammar. The Rust crate looks it up with
`gm_drum(key)` and `gm_drum_key(name)`.

| Keys | Names |
| --- | --- |
| 35–40 | `kick-acoustic`, `kick`, `side-stick`, `snare`, `clap`, `snare-electric` |
| 41–48 | `tom-floor-low`, `hi-hat-closed`, `tom-floor-high`, `hi-hat-pedal`, `tom-low`, `hi-hat-open`, `tom-low-mid`, `tom-high-mid` |
| 49–59 | `crash`, `tom-high`, `ride`, `china`, `ride-bell`, `tambourine`, `splash`, `cowbell`, `crash-2`, `vibraslap`, `ride-2` |
| 60–70 | `bongo-high`, `bongo-low`, `conga-high-mute`, `conga-high-open`, `conga-low`, `timbale-high`, `timbale-low`, `agogo-high`, `agogo-low`, `cabasa`, `maracas` |
| 71–81 | `whistle-short`, `whistle-long`, `guiro-short`, `guiro-long`, `claves`, `wood-block-high`, `wood-block-low`, `cuica-mute`, `cuica-open`, `triangle-mute`, `triangle-open` |

## Appendix E. Roman numerals (non-normative)

A progression apart from any key is written in roman numerals. No file of `muss 1` holds them; the
packages read and print them so that tools which share progressions spell them alike.

```
numeral    = [ accidental ] roman [ suffix ]
accidental = "b" | "♭" | "#" | "♯"
roman      = "I" … "VII" | "i" … "vii"          one case throughout
```

- The root is the degree of the **natural** scale of the key's mode (major, or natural minor), moved by
  the accidental: in A minor `VI` is F and `VII` is G, without a flat; `V` is E major.
- The case is the third: upper is major, lower is minor or diminished; a chord without a third (`5`, `sus`) is
  upper. The suffix gives the rest:

| Suffix | Upper | Lower |
| --- | --- | --- |
| none | `maj` | `m` |
| `5` | `5` |  |
| `+` | `aug` |  |
| `°` `o` |  | `dim` |
| `°7` `o7` |  | `dim7` |
| `ø7` `ø` |  | `m7b5` |
| `6` | `6` | `m6` |
| `7` | `7` | `m7` |
| `maj7` | `maj7` | `mmaj7` |
| `9` | `9` | `m9` |
| `maj9` | `maj9` | `mmaj9` |
| `11` | `11` | `m11` |
| `13` | `13` |  |
| `add9` | `add9` | `madd9` |
| `sus2` | `sus2` |  |
| `sus4` | `sus4` |  |
| `7sus4` | `7sus4` |  |

  The cells are chord type ids (Appendix A). The first suffix of a row is the canonical one. A type that is not
  in the table has no numeral.
- A root that would need a double accidental is respelled: `bIII` in B♭ minor is C.
