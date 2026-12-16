import type { SongIssue, SongIssueCode } from './codes'
import { argsText } from './codes'

/**
 * English words for song issues — for the CLI, tests and the dev console. The app does not
 * import this: users see three states (no song, a newer format, a broken song), not codes. The same
 * words and argument names are in `spec/codes.json` (a test keeps them equal).
 */
export const SONG_ISSUE_WORDS: Readonly<
  Record<SongIssueCode, { readonly text: string; readonly args: readonly string[] }>
> = {
  'too-large': { text: 'the text is larger than the limit', args: ['bytes', 'limit'] },
  'unsupported-version': { text: 'the file needs a newer reader', args: ['file', 'reader'] },
  'line-too-long': { text: 'the line is longer than the limit', args: ['length', 'limit'] },
  'control-char': { text: 'a control character (only TAB is allowed)', args: ['code'] },
  'block-order': {
    text: 'blocks go in the order meta, track…, lyrics…, arrangement…, signature, end',
    args: ['block'],
  },
  'duplicate-block': { text: 'the block is written twice', args: ['block'] },
  'missing-block': { text: 'a mandatory block is missing', args: ['block'] },
  'misspelled-block': { text: 'a misspelled block keyword', args: [] },
  'unknown-block': { text: 'unknown block (kept)', args: ['block'] },
  'unexpected-line': { text: 'this line belongs to no block', args: [] },
  'unexpected-text': { text: 'unexpected text after the keyword', args: [] },
  'bar-outside-section': { text: 'a bar line outside a section', args: [] },
  'bad-key-line': { text: 'a key line needs a colon: `key: value`', args: ['key'] },
  'duplicate-key': { text: 'the key is written twice', args: ['key'] },
  'empty-value': { text: 'the value is empty', args: ['key'] },
  'missing-meta': { text: 'a mandatory meta key is missing', args: ['key'] },
  'unknown-meta': { text: 'unknown meta key (kept)', args: ['key'] },
  'bad-id': { text: 'an id is lower-case letters and digits with single hyphens', args: [] },
  'bad-tempo': { text: 'tempo is whole quarter notes per minute, 20–400', args: [] },
  'bad-meter': { text: 'meter is `num/den`, num 1–64, den 1, 2, 4, 8, 16 or 32', args: [] },
  'bad-key': { text: 'key is a tonic and a mode: `A minor`, `F# major`', args: [] },
  'bad-status': { text: 'status is `draft` or `published`', args: [] },
  'bad-level': { text: 'level is a whole number, 1–255', args: [] },
  'bad-origin': {
    text: 'origin is `SONG~ARR@REV` (meta) or `SONG~ARR@REV:SECTION#OCC/BAR[*PASS][+TICK]` (section)',
    args: [],
  },
  'missing-track-key': { text: 'a mandatory track key is missing', args: ['key'] },
  'unknown-track-key': { text: 'unknown track key (kept)', args: ['key'] },
  'bad-pitch': { text: 'a pitch is a step, accidentals and an octave: `E2`, `F#3`', args: [] },
  'bad-tuning': { text: 'a tuning has 2–12 strings', args: ['strings'] },
  'bad-capo': { text: 'capo is a whole number of frets', args: ['max'] },
  'bad-frets': { text: 'frets is a whole number', args: ['max'] },
  'bad-section-header': { text: 'a section line is `section ID ["Name"] {attr}`', args: [] },
  'unknown-attribute': { text: 'unknown attribute (kept)', args: ['key'] },
  'misplaced-attribute': {
    text: 'the attribute belongs to the other line (section or bar)',
    args: ['key'],
  },
  'duplicate-attribute': { text: 'the attribute is written twice', args: ['key'] },
  'unknown-role': { text: 'unknown section role (kept)', args: ['role'] },
  'bad-swing': { text: 'swing is the share of the pair, 0.5–0.75', args: [] },
  'empty-section': { text: 'a section without bars', args: ['section'] },
  'empty-form': { text: 'the form lists no sections', args: [] },
  'form-too-long': { text: 'the form has more entries than the limit', args: ['entries', 'limit'] },
  'unexpected-char': { text: 'unexpected character', args: [] },
  'bar-separator-in-line': { text: 'a second bar on the same line — one bar per line', args: [] },
  'after-repeat-end': { text: 'nothing but a comment may follow `:|`', args: [] },
  'bad-repeat-count': { text: 'a repeat plays 2 to the limit times', args: ['limit'] },
  'attribute-after-content': { text: 'attributes come before the beats', args: ['key'] },
  'bad-ending': { text: 'an ending lists passes in ascending order: `1,2`', args: [] },
  'bad-duration': { text: 'a duration is `:1` … `:64`, up to two dots', args: [] },
  'bad-tuplet': { text: 'a tuplet is /3, /5, /6, /7 or /9', args: [] },
  'uneven-tuplet': { text: 'the tuplet is not a whole number of ticks (PPQ 960)', args: [] },
  'missing-duration': { text: 'the first beat of a voice needs a duration', args: [] },
  'unclosed-chord': { text: 'a chord mark is `[symbol]` without blanks', args: [] },
  'bad-chord': { text: 'not a chord symbol', args: ['reason'] },
  'chord-without-beat': { text: 'a chord mark in a tab bar must precede a beat', args: [] },
  'duplicate-chord': { text: 'two chords on the same beat', args: [] },
  'mixed-bar': { text: 'a bar has either beats or chart slots', args: [] },
  'hold-in-tab-bar': { text: '`-` (hold) belongs to chart bars', args: [] },
  'empty-voice': { text: 'a voice without beats', args: [] },
  'too-many-voices': { text: 'more voices than the limit', args: ['limit'] },
  'empty-bar': { text: 'a bar without beats or slots', args: [] },
  'uneven-slots': {
    text: 'the slots do not divide the bar into whole ticks',
    args: ['slots', 'ticks'],
  },
  'bad-note': { text: 'a note is `fret.string`', args: [] },
  'bad-fret': { text: 'a fret has at most two digits', args: ['limit'] },
  'no-such-string': { text: 'no such string on this track', args: ['string', 'strings'] },
  'string-twice': { text: 'the same string twice in one beat', args: ['string'] },
  'unclosed-paren': { text: 'a chord beat opened with `(` is not closed', args: [] },
  'empty-paren': { text: 'a chord beat without notes', args: [] },
  'beat-effect-in-chord-note': { text: 'a beat effect goes after `)`', args: ['effect'] },
  'note-effect-on-beat': { text: 'a note effect goes on the note inside `( )`', args: ['effect'] },
  'duplicate-effect': { text: 'the effect is written twice', args: ['effect'] },
  'bad-bend': { text: 'a bend is 0.5–4 semitones in halves: `b 1`', args: [] },
  'unclosed-effects': { text: 'effects opened with `{` are not closed', args: [] },
  'empty-effects': { text: 'empty effects `{}`', args: [] },
  'bad-effect': { text: 'an effect is a name and numbers: `b 1.5`', args: ['effect'] },
  'unknown-effect': { text: 'unknown effect (kept)', args: ['effect'] },
  'bad-bar-length': { text: 'the voice does not fill the bar', args: ['actual', 'expected'] },
  'fret-out-of-range': {
    text: 'the fret is beyond the neck (capo included)',
    args: ['capo', 'fret', 'frets'],
  },
  'capo-out-of-range': { text: 'the capo is beyond the neck', args: ['capo', 'frets'] },
  'tie-without-origin': {
    text: 'a tie without the same note in the previous beat (in play order)',
    args: ['fret', 'string', 'pitch'],
  },
  'nested-repeat': { text: 'repeats do not nest', args: [] },
  'unclosed-repeat': { text: '`|:` without `:|`', args: [] },
  'bad-endings': { text: 'endings must cover passes 1…n once each', args: ['times'] },
  'last-ending-pass': { text: 'the ending after `:|` must include the last pass', args: ['pass'] },
  'ending-outside-repeat': { text: 'an ending without a repeat it belongs to', args: [] },
  'bar-between-endings': { text: 'a bar without an ending between endings', args: [] },
  'ending-layout': { text: 'one group of endings before `:|`, the last one after it', args: [] },
  'incomplete-tuplet': { text: 'the tuplet group is not complete', args: ['tuplet'] },
  'duplicate-section': { text: 'two sections with the same id', args: ['section'] },
  'unknown-section': {
    text: 'the form refers to a section that does not exist',
    args: ['section'],
  },
  'unused-section': { text: 'the section is not in the form', args: ['section'] },
  'beats-in-chart': { text: 'a chart arrangement has no beats in its bars', args: [] },
  'missing-beats': { text: 'a tab bar needs beats', args: [] },
  'strum-in-tab': { text: '`strum=` belongs to chart arrangements', args: [] },
  'missing-strum': {
    text: 'a chart bar needs a strum (on the section or an earlier bar)',
    args: [],
  },
  'bad-strum': { text: 'the strum does not fit the bar', args: ['offset', 'reason'] },
  'against-pendulum': {
    text: 'a strum against the pendulum of the hand',
    args: ['expected', 'offset'],
  },
  'chart-section-without-chord': { text: 'a chart section starts with a chord', args: [] },
  'harmonic-off-node': { text: 'no natural harmonic on this fret', args: ['fret'] },
  'brush-on-single-note': { text: 'a brush on one note', args: [] },
  'song-too-long': { text: 'more played bars than the limit', args: ['bars', 'limit'] },
  'bad-header': { text: 'the first line must be `muss <major version>`, as `muss 1`', args: [] },
  'unsupported-feature': {
    text: '`requires:` names a feature this reader does not know',
    args: ['feature'],
  },
  'misplaced-key': {
    text: 'the key is out of place: an arrangement key goes before its first section, the file hash into `end`',
    args: ['key'],
  },
  'missing-arrangement-key': { text: 'a mandatory arrangement key is missing', args: ['key'] },
  'duplicate-arrangement': { text: 'two arrangements with the same id', args: ['arrangement'] },
  'too-many-arrangements': { text: 'more arrangements than the limit', args: ['limit'] },
  'too-many-tracks': { text: 'more tracks than the limit', args: ['limit'] },
  'duplicate-track': { text: 'two tracks with the same id', args: ['track'] },
  'follower-form': {
    text: 'an arrangement that follows another has no form: it is inherited',
    args: [],
  },
  'missing-form': { text: 'an arrangement without `follows` needs a form', args: ['arrangement'] },
  'bad-notation': { text: 'notation is `notes` or `chart`', args: [] },
  'bad-level-scale': { text: 'level-scale is a whole number, 1–255', args: [] },
  'bad-review': { text: 'review is `generated`, `reviewed` or `authored`', args: [] },
  'bad-list-value': {
    text: 'a value outside the closed list (or an `x-…` name)',
    args: ['key', 'value'],
  },
  'unknown-family': {
    text: 'not a family: a misspelled family, an instrument named in its place, or not a name (the hint names the family)',
    args: ['family'],
  },
  'opaque-family': {
    text: 'this reader has no module for the family: its notes are kept as text',
    args: ['family'],
  },
  'unsupported-notation': {
    text: '`notation: chart` is not defined for this family',
    args: ['family'],
  },
  'bad-voices': {
    text: 'voices are 1–4 distinct labels (keyboard: the hands rh lh rh2 lh2)',
    args: [],
  },
  'missing-voice-label': {
    text: 'the track declares voices: every voice starts with its label',
    args: [],
  },
  'unexpected-voice-label': { text: 'the track declares no voices', args: ['label'] },
  'unknown-voice': { text: 'the label is not among the voices of the track', args: ['label'] },
  'duplicate-voice-label': { text: 'the label is written twice in the bar', args: ['label'] },
  'misplaced-voice-label': { text: 'the voice label goes first in its voice', args: ['label'] },
  'bad-hash': { text: 'a hash is `<algorithm>-<hex digits>`', args: [] },
  'unsupported-hash': { text: 'a hash algorithm this reader does not know', args: ['alg'] },
  'unsupported-signature': {
    text: 'the signature is kept, not verified: the file reads as unsigned',
    args: ['alg'],
  },
  'bad-extension-data': {
    text: 'the data of an extension block is not the base64 its `encoding:` says',
    args: ['block'],
  },
  'extension-hash-mismatch': {
    text: 'the `hash:` of an extension block does not match its data',
    args: ['block', 'expected', 'actual'],
  },
  'unknown-track': { text: 'the arrangement names a track that does not exist', args: ['track'] },
  'unused-track': { text: 'no arrangement plays this track', args: ['track'] },
  'bad-follows': { text: '`follows:` names an arrangement above this one', args: ['follows'] },
  'skeleton-sections': {
    text: 'a following arrangement has the sections of its leader, in their order',
    args: ['section'],
  },
  'skeleton-bars': {
    text: 'the section has another number of bars than in the leader',
    args: ['section', 'actual', 'expected'],
  },
  'skeleton-frame': {
    text: 'the frame of the bar differs from the leader',
    args: ['section', 'bar', 'attr'],
  },
  'inherit-mismatch': {
    text: 'a skipped section is inherited only from the same track and notation',
    args: ['section'],
  },
  'level-above-scale': {
    text: 'the level is above the scale of the file',
    args: ['level', 'scale'],
  },
  'hash-mismatch': {
    text: 'the hash does not match the content',
    args: ['arrangement', 'expected', 'actual'],
  },
  'pitch-out-of-range': {
    text: 'keyboard: the pitch is outside the range of the instrument',
    args: ['pitch', 'low', 'high'],
  },
  'pitch-twice': { text: 'keyboard: one pitch twice in a chord', args: ['pitch'] },
  'bad-finger': { text: 'a finger is 1–5 (keys)', args: ['finger'] },
  'missing-lyrics-key': {
    text: 'a mandatory key of a `lyrics` layer is missing: lang, license, source',
    args: ['key'],
  },
  'bad-lang': { text: '`lang` is not a BCP 47 language tag', args: [] },
  'duplicate-lyrics': { text: 'two `lyrics` layers with the same id', args: ['lyrics'] },
  'too-many-lyrics': { text: 'more `lyrics` layers than the limit', args: ['limit'] },
  'bad-lyrics-of': { text: '`of:` names no layer above this one', args: ['of'] },
  'lyric-outside-bar': {
    text: 'a lyric line stands under a bar line or another lyric line',
    args: [],
  },
  'unknown-lyrics': { text: 'the lyric line names no declared `lyrics` layer', args: ['layer'] },
  'bad-lyric-tag': {
    text: 'a lyric line starts with a quote, a layer, a stanza or both, as `"2` or `"ru.2`',
    args: [],
  },
  'bad-lyric-token': { text: 'not a syllable or `_ * / //`; `:N` is reserved', args: ['token'] },
  'duplicate-lyric-line': { text: 'the bar has this layer and stanza twice', args: [] },
  'misplaced-header': {
    text: 'a `muss` header line stands on line 1 only: several works in one text are a bundle',
    args: [],
  },
  'content-after-end': {
    text: 'after the block `end` only blank lines and comments may follow',
    args: [],
  },
  'not-nfc': {
    text: 'the text is not in Unicode NFC: it is read, printed and hashed in NFC',
    args: [],
  },
}

/** `12:5: error bad-bar-length: the voice does not fill the bar (actual=4320 expected=3840)`. */
export function describeIssue(issue: SongIssue): string {
  const args = argsText(issue.args)
  return (
    `${issue.line}:${issue.col}: ${issue.severity} ${issue.code}: ${SONG_ISSUE_WORDS[issue.code].text}` +
    (args ? ` (${args})` : '') +
    (issue.hint === undefined ? '' : ` — did you mean \`${issue.hint}\`?`)
  )
}
