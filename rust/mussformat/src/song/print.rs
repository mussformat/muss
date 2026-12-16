//! Pieces of the canonical print shared by the work printer.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::types::SongSection;
use super::values::print_origin;
use crate::js;

/// `"…"` with `\` before `"` and `\`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// `section ID "Name" role=… ring strum=… swing=… origin=… x=…`.
pub fn section_header(s: &SongSection) -> String {
    let mut parts: Vec<String> = alloc::vec![String::from("section"), s.id.clone()];
    if let Some(name) = &s.name {
        parts.push(quote(name));
    }
    if let Some(role) = &s.role {
        parts.push(format!("role={role}"));
    }
    if s.ring {
        parts.push(String::from("ring"));
    }
    if let Some(strum) = &s.strum {
        parts.push(format!("strum={strum}"));
    }
    if let Some(swing) = s.swing {
        parts.push(format!("swing={}", js::number(swing)));
    }
    if let Some(origin) = &s.origin {
        parts.push(format!("origin={}", print_origin(origin)));
    }
    for (k, v) in &s.extra {
        parts.push(if v.is_empty() {
            k.clone()
        } else {
            format!("{k}={v}")
        });
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes() {
        assert_eq!(quote("a \"b\" \\c"), "\"a \\\"b\\\" \\\\c\"");
    }
}
