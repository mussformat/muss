import { sha256, sha256Bytes } from './sha256'
import type { SongExtraBlock } from './types'

/**
 * The data of an extension block: `key: value` lines, then data
 * lines marked `>` — kept verbatim, a `#` in them is text, not a comment. `encoding: text` (the default)
 * joins the data lines with LF; `base64` decodes them. `hash: sha256-…` is of the data bytes. The reader
 * runs nothing: an extension is a description, never a program.
 *
 *     x-acme-recipe
 *       media-type: application/json
 *       hash: sha256-…
 *       > { "recipe": 1 }
 */
export interface ExtensionData {
  readonly keys: ReadonlyMap<string, string>
  /** The data lines without their `>` and one blank after it. */
  readonly lines: readonly string[]
}

const KEY = /^([a-z][a-z0-9-]*):[ \t]*(.*)$/

export function extensionData(block: SongExtraBlock): ExtensionData {
  const keys = new Map<string, string>()
  const lines: string[] = []
  for (const line of block.lines)
    if (line.startsWith('>')) lines.push(line.slice(line.startsWith('> ') ? 2 : 1))
    else {
      const m = KEY.exec(line)
      if (m && !keys.has(m[1]!)) keys.set(m[1]!, m[2]!.trimEnd())
    }
  return { keys, lines }
}

const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'

/** Strict base64 (RFC 4648, padded, no blanks): the bytes, or undefined. */
export function decodeBase64(text: string): Uint8Array | undefined {
  if (text.length % 4 !== 0 || !/^[A-Za-z0-9+/]*={0,2}$/.test(text)) return undefined
  const pad = text.endsWith('==') ? 2 : text.endsWith('=') ? 1 : 0
  // Canonical: the bits the padding leaves unused are zero (RFC 4648 §3.5), as strict decoders demand.
  const last = pad === 0 ? 0 : B64.indexOf(text[text.length - pad - 1]!)
  if ((pad === 2 && (last & 15) !== 0) || (pad === 1 && (last & 3) !== 0)) return undefined
  const out = new Uint8Array((text.length / 4) * 3 - pad)
  let o = 0
  for (let i = 0; i < text.length; i += 4) {
    const n = [0, 1, 2, 3].map((k) => (text[i + k] === '=' ? 0 : B64.indexOf(text[i + k]!)))
    const v = (n[0]! << 18) | (n[1]! << 12) | (n[2]! << 6) | n[3]!
    for (const b of [v >> 16, (v >> 8) & 255, v & 255]) if (o < out.length) out[o++] = b
  }
  return out
}

/** What is wrong with the data of an extension, if anything: a bad encoding or data, a wrong hash. */
export type ExtensionFault =
  | { readonly kind: 'encoding'; readonly value: string }
  | { readonly kind: 'data' }
  | { readonly kind: 'hash'; readonly expected: string; readonly actual: string }

export function extensionFault(data: ExtensionData): ExtensionFault | undefined {
  const encoding = data.keys.get('encoding') ?? 'text'
  if (encoding !== 'text' && encoding !== 'base64') return { kind: 'encoding', value: encoding }
  const bytes = encoding === 'base64' ? decodeBase64(data.lines.join('')) : undefined
  if (encoding === 'base64' && !bytes) return { kind: 'data' }
  const hash = data.keys.get('hash')
  if (hash === undefined) return undefined
  const actual = `sha256-${bytes ? sha256Bytes(bytes) : sha256(data.lines.join('\n'))}`
  return hash !== actual ? { kind: 'hash', expected: hash, actual } : undefined
}
