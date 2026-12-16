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
`spec/` (`muss.md`, `muss.ebnf`, `codes.json`).

## Development

```sh
npm ci
npm run typecheck
npm run coverage   # the unit tests and the corpus in ../corpus, with coverage thresholds
npm run build
```

License: [MIT](https://github.com/mussformat/muss/blob/main/LICENSE).
