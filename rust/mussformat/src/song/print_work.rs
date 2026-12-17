//! The canonical text of a `muss` file: one spelling per model, so `parse_work(print_work(w))` gives
//! `w` back and the print is a fixed point. Layout: LF, a blank line between blocks, two-space
//! indented keys, a final newline; known keys in a fixed order, `x-…` and unknown ones sorted, `hash`
//! last; blocks `meta`, tracks, layers, unknown blocks (the head), arrangements in file order,
//! `signature`, `end`. Comments go back to the element they belong to (`WorkDoc::comments`).
//!
//! Hashes are taken over this print WITHOUT the `hash:` lines and without comments: an arrangement's
//! over its block, the file's over the head and then the arrangement hashes, one per line.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::bar::{BarPrintContext, print_bar};
use super::family::{OpaqueFamily, SongFamily};
use super::lyrics::print_lyric_line;
use super::print::{quote, section_header};
use super::read::{DEFAULT_FAMILIES, family_in};
use super::types::{Arrangement, CommentMap, LyricsLayer, SONG_FORMAT, SongTrack, WorkDoc};
use super::values::{print_key, print_meter, print_pitch, print_song_ref};
use crate::time::meter::Meter;

/// A printed line with the address of its element: `weave` puts the comments back by it.
struct Line {
    text: String,
    at: Option<String>,
}

impl Line {
    fn bare(text: impl Into<String>) -> Line {
        Line {
            text: text.into(),
            at: None,
        }
    }

    fn at(text: impl Into<String>, at: impl Into<String>) -> Line {
        Line {
            text: text.into(),
            at: Some(at.into()),
        }
    }
}

/// The lines of one block, addressed by the block's address.
struct Block {
    at: String,
    lines: Vec<Line>,
}

impl Block {
    fn new(at: &str, header: String) -> Block {
        Block {
            at: at.into(),
            lines: alloc::vec![Line::at(header, at)],
        }
    }

    fn kv(&mut self, k: &str, v: Option<impl core::fmt::Display>) {
        if let Some(v) = v {
            let at = format!("{}.{k}", self.at);
            self.lines.push(Line::at(format!("  {k}: {v}"), at));
        }
    }

    fn extras(&mut self, extra: &alloc::collections::BTreeMap<String, String>) {
        for (k, v) in extra {
            self.kv(k, Some(v));
        }
    }
}

fn texts(lines: Vec<Line>) -> Vec<String> {
    lines.into_iter().map(|l| l.text).collect()
}

/// The lines with the comments woven in: comment lines before their element, a trailing one after
/// it. The comments of a key this print leaves out (`notation: notes`, `hash:` without hashes) are
/// never dropped: they go before the next printed element after the block's keys — where a reader
/// puts them back, so the print stays a fixed point.
fn weave(lines: &[Line], notes: &CommentMap) -> Vec<String> {
    let get = |at: &str| notes.get(at);
    let printed = |at: &str| lines.iter().any(|l| l.at.as_deref() == Some(at));
    let mut orphans: Vec<(String, Vec<String>)> = Vec::new();
    for (at, c) in &notes.0 {
        let Some(dot) = at.find('.') else { continue };
        if printed(at) {
            continue;
        }
        let block = &at[..dot];
        match orphans.iter_mut().find(|(b, _)| b == block) {
            Some(entry) => entry.1.extend(c.before.iter().cloned()),
            None => orphans.push((block.into(), c.before.clone())),
        }
    }
    let orphans_of = |block: &str| -> Vec<String> {
        orphans
            .iter()
            .find(|(b, _)| b == block)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let mut out: Vec<String> = Vec::new();
    let mut keys_of: Option<String> = None;
    let mut carry: Vec<String> = Vec::new();
    for l in lines {
        if let Some(block) = &keys_of {
            let inside = l.at.as_deref().is_some_and(|at| {
                at.strip_prefix(block.as_str())
                    .is_some_and(|r| r.starts_with('.'))
            });
            if !inside {
                carry.extend(orphans_of(block));
                keys_of = None;
            }
        }
        if let Some(at) = &l.at {
            if !at.contains(['.', '/']) {
                keys_of = Some(at.clone());
            }
        }
        let c = l.at.as_deref().and_then(get);
        let indent = if l.text.starts_with("  ") { "  " } else { "" };
        if !l.text.is_empty() {
            for b in carry
                .drain(..)
                .chain(c.map(|c| c.before.clone()).unwrap_or_default())
            {
                out.push(format!("{indent}{b}"));
            }
        }
        match c.and_then(|c| c.trailing.as_ref()) {
            Some(t) => out.push(format!("{} {t}", l.text)),
            None => out.push(l.text.clone()),
        }
    }
    if let Some(block) = &keys_of {
        carry.extend(orphans_of(block));
    }
    out.extend(carry);
    if let Some(eof) = get("eof") {
        out.extend(eof.before.iter().cloned());
    }
    out
}

/// Options of the printer.
#[derive(Clone, Copy)]
pub struct PrintOptions<'a> {
    /// Print the `hash:` lines (default: true). Hashes are computed without them.
    pub hashes: bool,
    /// The family modules (default: [`DEFAULT_FAMILIES`]).
    pub families: &'a [&'a dyn SongFamily],
}

impl Default for PrintOptions<'_> {
    fn default() -> Self {
        PrintOptions {
            hashes: true,
            families: DEFAULT_FAMILIES,
        }
    }
}

fn head_lines(w: &WorkDoc) -> Vec<Line> {
    let mut b = Block::new("meta", String::from("meta"));
    let m = &w.meta;
    b.kv("id", Some(&w.id));
    b.kv("title", Some(&m.title));
    for (tag, title) in &m.titles {
        b.kv(&format!("title-{tag}"), Some(title));
    }
    b.kv("composer", m.composer.as_ref());
    b.kv("artist", m.artist.as_ref());
    b.kv("license", Some(&m.license));
    b.kv("source", Some(&m.source));
    b.kv("tempo", Some(w.tempo));
    b.kv("meter", Some(print_meter(w.meter)));
    b.kv("key", w.key.map(print_key));
    b.kv(
        "origin",
        m.origin
            .as_ref()
            .map(|o| o.iter().map(print_song_ref).collect::<Vec<_>>().join(" ")),
    );
    b.kv("level-scale", m.level_scale);
    b.kv("requires", m.requires.as_ref().map(|r| r.join(" ")));
    b.kv("source-kind", m.source_kind.as_ref());
    b.kv("source-license", m.source_license.as_ref());
    b.kv("source-hash", m.source_hash.as_ref());
    b.kv("tool", m.tool.as_ref());
    b.extras(&m.extra);
    let mut out = b.lines;
    for (k, t) in w.tracks.iter().enumerate() {
        out.push(Line::bare(""));
        out.extend(track_lines(t, &format!("t{k}")));
    }
    for (k, l) in w.lyrics.iter().enumerate() {
        out.push(Line::bare(""));
        out.extend(layer_lines(l, &format!("l{k}")));
    }
    for (k, x) in w.extra_blocks.iter().enumerate() {
        let at = format!("x{k}");
        out.push(Line::bare(""));
        let header = if x.head.is_empty() {
            x.word.clone()
        } else {
            format!("{} {}", x.word, x.head)
        };
        out.push(Line::at(header, at.as_str()));
        for (m, line) in x.lines.iter().enumerate() {
            out.push(Line::at(format!("  {line}"), format!("{at}/{m}")));
        }
    }
    out
}

/// `meta`, the tracks, the layers and the unknown blocks: what the file hash covers besides the
/// arrangements.
pub fn print_head(w: &WorkDoc) -> Vec<String> {
    texts(head_lines(w))
}

fn layer_lines(l: &LyricsLayer, at: &str) -> Vec<Line> {
    let header = match &l.name {
        None => format!("lyrics {}", l.id),
        Some(name) => format!("lyrics {} {}", l.id, quote(name)),
    };
    let mut b = Block::new(at, header);
    b.kv("lang", Some(&l.lang));
    b.kv("author", l.author.as_ref());
    b.kv("of", l.of.as_ref());
    b.kv("license", Some(&l.license));
    b.kv("source", Some(&l.source));
    b.kv("status", l.status.map(|s| s.as_str()));
    b.extras(&l.extra);
    b.lines
}

fn track_lines(t: &SongTrack, at: &str) -> Vec<Line> {
    let mut b = Block::new(at, format!("track {}", t.id));
    b.kv("family", Some(&t.family));
    b.kv("instrument", Some(&t.instrument));
    b.kv("voices", (!t.voices.is_empty()).then(|| t.voices.join(" ")));
    if t.family == "fretted" {
        let tuning: Vec<String> = t.tuning.iter().map(|p| print_pitch(*p)).collect();
        b.kv("tuning", Some(tuning.join(" ")));
        b.kv("capo", Some(t.capo));
        b.kv("frets", Some(t.frets));
    }
    b.extras(&t.extra);
    b.lines
}

fn arrangement_lines(
    w: &WorkDoc,
    a: &Arrangement,
    meter: Meter,
    opts: &PrintOptions<'_>,
    at: &str,
) -> Vec<Line> {
    let header = match &a.name {
        None => format!("arrangement {}", a.id),
        Some(name) => format!("arrangement {} {}", a.id, quote(name)),
    };
    let mut b = Block::new(at, header);
    b.kv("track", Some(&a.track));
    if a.notation == super::types::SongNotation::Chart {
        b.kv("notation", Some("chart"));
    }
    b.kv("level", a.level);
    b.kv("follows", a.follows.as_ref());
    b.kv("key", a.key.map(print_key));
    b.kv("tempo", a.tempo);
    b.kv("meter", a.meter.map(print_meter));
    b.kv("arranger", a.arranger.as_ref());
    b.kv("status", a.status.map(|s| s.as_str()));
    b.kv("review", a.review.map(|r| r.as_str()));
    b.kv("from", a.from.as_ref());
    b.kv("ops", a.ops.as_ref().map(|l| l.join(",")));
    b.kv("computed", a.computed.as_ref().map(|l| l.join(",")));
    b.kv("absent", a.absent.as_ref().map(|l| l.join(",")));
    b.extras(&a.extra);
    if opts.hashes {
        b.kv("hash", a.hash.as_ref());
    }
    // A work without the arrangement's track is outside the model's invariants: an opaque one.
    let fallback = SongTrack::default();
    let track = w
        .tracks
        .iter()
        .find(|t| t.id == a.track)
        .unwrap_or(&fallback);
    let opaque = OpaqueFamily::new(&track.family);
    let family: &dyn SongFamily = match family_in(opts.families, &track.family) {
        Some(f) => f,
        None => &opaque,
    };
    let ctx = BarPrintContext { family, track };
    let default_layer = w.lyrics.first().map(|l| l.id.as_str());
    let mut out = b.lines;
    for (i, s) in a.sections.iter().enumerate() {
        out.push(Line::at(section_header(s), format!("{at}/s{i}")));
        let mut in_effect = meter;
        for (j, bar) in s.bars.iter().enumerate() {
            let bar_at = format!("{at}/s{i}/b{j}");
            out.push(Line::at(print_bar(bar, &ctx, in_effect), bar_at.as_str()));
            for (k, l) in bar.lyrics.iter().enumerate() {
                let text = print_lyric_line(l, default_layer);
                out.push(if k == 0 {
                    Line::at(text, format!("{bar_at}/\""))
                } else {
                    Line::bare(text)
                });
            }
            in_effect = bar.meter.unwrap_or(in_effect);
        }
    }
    if let Some(form) = &a.form {
        out.push(Line::at(
            format!("form {}", form.join(" ")),
            format!("{at}/form"),
        ));
    }
    out
}

/// One `arrangement` block. `meter` — the meter its sections start with (the leader's for a
/// follower).
pub fn print_arrangement(
    w: &WorkDoc,
    a: &Arrangement,
    meter: Meter,
    opts: &PrintOptions<'_>,
) -> Vec<String> {
    texts(arrangement_lines(w, a, meter, opts, ""))
}

/// The meter every section of `a` starts with: its own, or along `follows`, or the work's.
pub fn start_meter(w: &WorkDoc, a: &Arrangement) -> Meter {
    let mut x = Some(a);
    // A chain is at most as long as the list (the reader refuses cycles; a model built otherwise
    // stops here).
    for _ in 0..=w.arrangements.len() {
        let Some(cur) = x else { break };
        match cur.follows.as_deref().filter(|f| !f.is_empty()) {
            None => return cur.meter.unwrap_or(w.meter),
            Some(lead) => x = w.arrangements.iter().find(|y| y.id == lead),
        }
    }
    w.meter
}

/// The canonical text of `w`.
pub fn print_work(w: &WorkDoc, opts: &PrintOptions<'_>) -> String {
    let mut out: Vec<Line> = alloc::vec![Line::bare(format!("muss {SONG_FORMAT}")), Line::bare("")];
    out.extend(head_lines(w));
    for (k, a) in w.arrangements.iter().enumerate() {
        out.push(Line::bare(""));
        out.extend(arrangement_lines(
            w,
            a,
            start_meter(w, a),
            opts,
            &format!("a{k}"),
        ));
    }
    if let Some(sig) = &w.signature {
        let mut b = Block::new("sig", format!("signature {}", sig.alg));
        for (k, v) in &sig.keys {
            b.kv(k, Some(v));
        }
        out.push(Line::bare(""));
        out.extend(b.lines);
    }
    if let Some(end) = &w.end {
        let mut b = Block::new("end", String::from("end"));
        if opts.hashes {
            b.kv("hash", end.hash.as_ref());
        }
        out.push(Line::bare(""));
        out.extend(b.lines);
    }
    let mut text = weave(&out, &w.comments).join("\n");
    text.push('\n');
    text
}
