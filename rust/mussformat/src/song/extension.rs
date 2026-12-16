//! The data of an extension block: `key: value` lines, then data lines marked `>` — kept verbatim, a
//! `#` in them is text, not a comment. `encoding: text` (the default) joins the data lines with LF;
//! `base64` decodes them. `hash: sha256-…` is of the data bytes. The reader runs nothing: an
//! extension is a description, never a program.
//!
//! ```text
//! x-acme-recipe
//!   media-type: application/json
//!   hash: sha256-…
//!   > { "recipe": 1 }
//! ```

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::sha256::{sha256, sha256_bytes};
use super::types::SongExtraBlock;
use crate::js;

/// The keys and the data lines of an extension block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtensionData {
    /// The `key: value` lines (the first of a key wins).
    pub keys: BTreeMap<String, String>,
    /// The data lines without their `>` and one blank after it.
    pub lines: Vec<String>,
}

/// A JavaScript line terminator: what `.` in a regular expression does not match.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `^([a-z][a-z0-9-]*):[ \t]*(.*)$`: the key and the value.
fn key_line(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(':')?;
    if !super::values::is_name(key) {
        return None;
    }
    let value = rest.trim_start_matches([' ', '\t']);
    if value.chars().any(is_line_terminator) {
        return None;
    }
    Some((key, value))
}

/// The keys and data of an extension block.
pub fn extension_data(block: &SongExtraBlock) -> ExtensionData {
    let mut out = ExtensionData::default();
    for line in &block.lines {
        if let Some(data) = line.strip_prefix('>') {
            out.lines
                .push(String::from(data.strip_prefix(' ').unwrap_or(data)));
        } else if let Some((k, v)) = key_line(line) {
            if !out.keys.contains_key(k) {
                out.keys.insert(k.into(), js::trim_end(v).into());
            }
        }
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn sextet(c: u8) -> Option<u32> {
    B64.iter().position(|&x| x == c).map(|p| p as u32)
}

/// Strict base64 (RFC 4648, padded, no blanks): the bytes, or `None`.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let b = text.as_bytes();
    if b.len() % 4 != 0 {
        return None;
    }
    let pad = b.iter().rev().take_while(|&&c| c == b'=').count();
    if pad > 2 || b[..b.len() - pad].iter().any(|&c| sextet(c).is_none()) {
        return None;
    }
    // Canonical: the bits the padding leaves unused are zero (RFC 4648 §3.5).
    if pad > 0 {
        let last = sextet(b[b.len() - pad - 1])?;
        if (pad == 2 && last & 15 != 0) || (pad == 1 && last & 3 != 0) {
            return None;
        }
    }
    let size = b.len() / 4 * 3 - pad;
    let mut out = Vec::with_capacity(size);
    for quad in b.chunks_exact(4) {
        let mut v = 0u32;
        for &c in quad {
            v = (v << 6) | if c == b'=' { 0 } else { sextet(c)? };
        }
        for byte in [(v >> 16) as u8, (v >> 8) as u8, v as u8] {
            if out.len() < size {
                out.push(byte);
            }
        }
    }
    Some(out)
}

/// What is wrong with the data of an extension, if anything: a bad encoding or data, a wrong hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionFault {
    /// An encoding other than `text` and `base64`.
    Encoding {
        /// The value of `encoding:`.
        value: String,
    },
    /// `base64` data that does not decode.
    Data,
    /// The data does not have the written hash.
    Hash {
        /// The written hash.
        expected: String,
        /// The hash of the data.
        actual: String,
    },
}

/// The fault of an extension's data, if any.
pub fn extension_fault(data: &ExtensionData) -> Option<ExtensionFault> {
    let encoding = data.keys.get("encoding").map_or("text", String::as_str);
    if encoding != "text" && encoding != "base64" {
        return Some(ExtensionFault::Encoding {
            value: encoding.into(),
        });
    }
    let bytes = if encoding == "base64" {
        match decode_base64(&data.lines.concat()) {
            Some(b) => Some(b),
            None => return Some(ExtensionFault::Data),
        }
    } else {
        None
    };
    let hash = data.keys.get("hash")?;
    let digest = match &bytes {
        Some(b) => sha256_bytes(b),
        None => sha256(&data.lines.join("\n")),
    };
    let actual = format!("sha256-{digest}");
    (*hash != actual).then(|| ExtensionFault::Hash {
        expected: hash.clone(),
        actual,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn decodes_strict_base64() {
        assert_eq!(decode_base64("").as_deref(), Some(&b""[..]));
        assert_eq!(decode_base64("TWFu").as_deref(), Some(&b"Man"[..]));
        assert_eq!(decode_base64("TWE=").as_deref(), Some(&b"Ma"[..]));
        assert_eq!(decode_base64("TQ==").as_deref(), Some(&b"M"[..]));
        // Unused bits set, wrong length, blanks, padding inside.
        for bad in ["TR==", "TWF=", "TWF", "TW Fu", "T=Fu", "TQ===", "===="] {
            assert_eq!(decode_base64(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_keys_and_data_lines() {
        let block = SongExtraBlock {
            word: "x-acme".into(),
            head: String::new(),
            lines: vec![
                "encoding: text".into(),
                "encoding: base64".into(),
                ">  two blanks".into(),
                ">x".into(),
                "not a key".into(),
            ],
        };
        let data = extension_data(&block);
        assert_eq!(data.keys.get("encoding").map(String::as_str), Some("text"));
        assert_eq!(data.lines, vec![String::from(" two blanks"), "x".into()]);
        assert_eq!(extension_fault(&data), None);
    }

    #[test]
    fn finds_faults() {
        let data = |keys: &[(&str, &str)], lines: &[&str]| ExtensionData {
            keys: keys
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
            lines: lines.iter().map(|l| (*l).into()).collect(),
        };
        assert_eq!(
            extension_fault(&data(&[("encoding", "hex")], &[])),
            Some(ExtensionFault::Encoding {
                value: "hex".into()
            })
        );
        assert_eq!(
            extension_fault(&data(&[("encoding", "base64")], &["@@"])),
            Some(ExtensionFault::Data)
        );
        let good = format!("sha256-{}", sha256("a\nb"));
        assert_eq!(
            extension_fault(&data(&[("hash", &good)], &["a", "b"])),
            None
        );
        let bytes = format!("sha256-{}", sha256("Man"));
        assert_eq!(
            extension_fault(&data(
                &[("encoding", "base64"), ("hash", &bytes)],
                &["TW", "Fu"]
            )),
            None
        );
        assert!(matches!(
            extension_fault(&data(&[("hash", "sha256-00")], &["a"])),
            Some(ExtensionFault::Hash { .. })
        ));
    }
}
