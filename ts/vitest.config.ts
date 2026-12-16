import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    environment: 'node',
    pool: 'threads',
    include: ['src/**/*.spec.ts'],
    coverage: {
      provider: 'v8',
      include: ['src/**/*.ts'],
      exclude: ['**/*.spec.ts', '**/*.spec-helpers.ts', '**/*.d.ts'],
      thresholds: {
        'src/**': { statements: 95, branches: 95, functions: 95, lines: 95 },
        'src/song/**': { statements: 100, branches: 98, functions: 100, lines: 100 },
      },
    },
  },
})
