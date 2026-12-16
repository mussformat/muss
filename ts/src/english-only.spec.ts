import { describe, expect, it } from 'vitest'

/**
 * The open format is in English only: no letters of another script in its sources (TypeScript and
 * Rust), tests, docs, grammar, codes or corpus. Latin letters of other languages are caught by review, not here.
 * Symbols, emoji and marks (`♯`, `🎸`, a combining accent) are not letters and stay allowed; so do the
 * Greek letters used as symbols: `Δ` (a major seventh, `CΔ7`) and `Σ` (a sum).
 */
const FILES = {
  ...import.meta.glob<string>('./**/*.ts', { eager: true, query: '?raw', import: 'default' }),
  ...import.meta.glob<string>([
      '../../*.md',
      '../../spec/*',
      '../../corpus/**/*',
      '../../samples/*',
      '../../rust/**/*.{rs,toml,md}',
      '!../../rust/target/**',
    ], {
    eager: true,
    query: '?raw',
    import: 'default',
  }),
}

describe('English only', () => {
  it('has the files', () => {
    expect(Object.keys(FILES).length).toBeGreaterThan(300)
  })

  it.each(Object.keys(FILES))('%s', (path) => {
    const foreign = [...FILES[path]!.matchAll(/(?=\p{L})(?!\p{Script=Latin})[^ΔΣ]/gu)].map(
      (m) => m[0],
    )
    expect(foreign.join('')).toBe('')
  })
})
