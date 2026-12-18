# mussformat — TypeScript

The reference reader of the [`muss`](https://github.com/mussformat/muss) music format: read, check and
print a work, its hashes and skeleton `rev`, the song algebra (`slice`, `concat`, `repeat`, `mix`,
origins), the timeline and the notes in ticks. It passes the whole conformance corpus at both levels,
"reader" and "reader + algebra".

```sh
npm install mussformat
```

```ts
import { arrangement, parseWork, printWork } from 'mussformat'

const result = parseWork(text)
if (!result.ok) {
  for (const issue of result.issues) console.log(`${issue.line}:${issue.col} ${issue.code}`)
} else {
  const song = arrangement(result.work, 'melody')! // one arrangement as a song
  console.log(printWork(result.work)) // the canonical text
}
```

No runtime dependencies; ES modules; types included. The specification ships with the package in
`spec/` (`muss.md`, `muss.ebnf`, `codes.json`, and the non-normative registries `instruments.json`,
`instruments.schema.json`, `gm-drums.json`).

## Writing `muss`: helpers for producers

```ts
import { checkTupletRuns, instrument, keyFromSignature, printKey, spellTicks } from 'mussformat'

spellTicks(2400, { at: 480, unit: 960 }) // [480, 960, 960]: 8 ~ 4 ~ 4 from the second eighth
checkTupletRuns([320, 320]) // { beat: 0, tuplet: 3 }: tuplets come in whole groups
printKey(keyFromSignature(-3, false)!) // 'Eb major'
instrument('bass-4-std')?.tunings?.[0] // the standard tuning, E1 A1 D2 G2
```

- `spellTicks(length, { at, unit })` cuts a length into tied durations the format spells;
  `checkTupletRuns(durs)` is the rule "tuplets in whole groups"; `spellingTicks`, `tupletTime`,
  `TUPLETS`, `NOTE_VALUES` are public.
- `keyFromSignature(sharps, minor)`, `parseKey`, `parsePitch`, `parseMeter` and their printers.
- `barAttributes(before, ctx)` is the inverse of `barContexts`: the fewest attributes a bar writes so
  that, read after `before` (the bar before it, or `sectionStart(doc, section)`), it means `ctx`;
  `applyBarAttributes(bar, attrs)` writes them, clearing the context attributes they leave out.
- `atomMusic(doc)`: every atom of a song of any family, opaque ones (drums) included, in ticks.
- `instrument(id)`, `instruments()`, `tuningOf`, `midiRange`: the non-normative instrument registry.
  Readers do not use it; `keyboardRange` is the one range the reader checks.

## Development

```sh
npm ci
npm run typecheck
npm run coverage   # the unit tests and the corpus in ../corpus, with coverage thresholds
npm run build
```

License: [MIT](https://github.com/mussformat/muss/blob/main/LICENSE).
