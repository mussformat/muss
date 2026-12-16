import type { FamilyRegistry } from '../read'
import { FRETTED } from './fretted'
import { KEYBOARD } from './keyboard'

/**
 * Every family module of the core: what the corpus — the contract of the format — is
 * read with, and what a product with all instruments registers. `DEFAULT_FAMILIES` registers
 * `fretted` only, so a guitar-only product keeps `keyboard` out of its bundle.
 */
export const CORE_FAMILIES: FamilyRegistry = { fretted: FRETTED, keyboard: KEYBOARD }
