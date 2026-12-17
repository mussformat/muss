/**
 * A stroke of the right hand — the content of a `Music<Stroke>` note. Types
 * only: the format reads strokes in `strum=` patterns, the sound realises them (`strokes.ts`).
 */
export type Stroke =
  /**
   * A sweep over the sounding strings. `down` hits all of them, or only the `strings` thinnest
   * (`D:4`); `up` hits the `strings` thinnest, 4 by default.
   */
  | {
      readonly kind: 'strum'
      readonly dir: 'down' | 'up'
      readonly velocity: number
      readonly strings?: number
    }
  /** The same sweep with the left hand muting: short, dark hits (`x`). */
  | {
      readonly kind: 'mute'
      readonly dir: 'down' | 'up'
      readonly velocity: number
      readonly strings?: number
    }
  /** The hand passes the strings without touching them: no sound, a cell of the grid. */
  | { readonly kind: 'miss'; readonly dir: 'down' | 'up' }
  /** The sounding strings fall silent (`.`, a reggae chop): zero-velocity notes on every string. */
  | { readonly kind: 'damp' }
  /** One string by its role in the shape. */
  | { readonly kind: 'pluck'; readonly target: StringTarget; readonly velocity: number }

/**
 * `bass` — the lowest sounding string; `alt-bass` — the alternate bass (`altBassString`);
 * `treble` rank 1 — the highest, 2 — the next one down.
 */
export type StringTarget =
  | { readonly role: 'bass' }
  | { readonly role: 'alt-bass' }
  | { readonly role: 'treble'; readonly rank: number }
