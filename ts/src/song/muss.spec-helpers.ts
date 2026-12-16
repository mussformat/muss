/** Shared by the specs of `muss`: a minimal file and the list of invalid corpus cases. */

/** A minimal valid `muss` file; parts are replaced by the cases. */
export function mussText(
  p: {
    readonly head?: string
    readonly meta?: string
    readonly tracks?: string
    readonly arrangements?: string
    readonly tail?: string
  } = {},
): string {
  return [
    p.head ?? 'muss 1',
    '',
    p.meta ??
      [
        'meta',
        '  id: case',
        '  title: Case',
        '  composer: Traditional',
        '  license: CC0-1.0',
        '  source: own',
        '  tempo: 100',
        '  meter: 4/4',
      ].join('\n'),
    '',
    p.tracks ??
      [
        'track guitar',
        '  family: fretted',
        '  instrument: guitar-6-std',
        '  tuning: E2 A2 D3 G3 B3 E4',
      ].join('\n'),
    '',
    p.arrangements ??
      ['arrangement tab', '  track: guitar', 'section a', '| :1 0.6', 'form a'].join('\n'),
    p.tail ?? '',
  ].join('\n')
}

/** `code/case` of every invalid file of the `muss` corpus. */
export const MUSS_INVALID_CASES: readonly string[] = Object.keys(
  import.meta.glob<string>('../../../corpus/invalid/*/*.muss', {
    eager: true,
    import: 'default',
    query: '?raw',
  }),
).map((k) => k.replace(/^.*\/invalid\//, '').replace(/\.muss$/, ''))
