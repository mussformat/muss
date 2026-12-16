/**
 * The one Vite API the core specs use: `import.meta.glob` reads the corpus without Node's
 * `fs` (the package compiles with `types: []`). Declared here instead of `vite/client` so no DOM or
 * Vite types leak into the core.
 */
interface ImportMeta {
  glob<T = unknown>(
    pattern: string | readonly string[],
    options: { readonly eager: true; readonly import: 'default'; readonly query?: '?raw' },
  ): Record<string, T>
}
