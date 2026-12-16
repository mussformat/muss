//! Reader of `muss 1`: `meta`, one or more `track`, one or more `arrangement` with their sections and
//! form, an optional `signature`, unknown blocks (kept). Line-oriented with recovery: a bad line is
//! reported and reading goes on. The lexis (size, line length, control characters, the header) is
//! checked before, by `parse_work`. What spans several arrangements (the skeleton of followers) and
//! the music of each arrangement are checked after, on the model.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::bar::{BarReadContext, BarSource, parse_bar};
use super::codes::{SongIssue, SongIssueArgs, SongIssueCode, SongSeverity};
use super::extension::{ExtensionFault, extension_data, extension_fault};
use super::families::fretted::FRETTED;
use super::family::{OpaqueFamily, SongFamily};
use super::lyrics::{compare_lyric_lines, read_lyric_line};
use super::read_lines::{
    FormEntry, KeyLine, RawSection, cut, end_of, form_ids, in_range, indent_of, is_blank, key_line,
    parse_refs, section_header, split_blanks, trailing_comment,
};
use super::source::{SourceSpan, issue_at, span_of};
use super::types::{
    Arrangement, CommentMap, LyricLine, LyricsLayer, SongBar, SongComments, SongExtraBlock,
    SongNotation, SongReview, SongSection, SongStatus, SongTrack, WORK_LIMITS, WorkDoc, WorkEnd,
    WorkMeta, WorkSignature,
};
use super::values::{
    RefStyle, edit_distance, is_extension, is_slug, parse_key, parse_meter, parse_pitch,
    parse_whole,
};
use crate::theory::pitch::Pitch;
use crate::time::meter::{COMMON_TIME, Meter};

/// Families with a module, by their `id()`; any other legal family is opaque.
pub type FamilyRegistry<'a> = &'a [&'a dyn SongFamily];

/// `fretted` only: a guitar-only product keeps `keyboard` out.
pub static DEFAULT_FAMILIES: &[&dyn SongFamily] = &[&FRETTED];

/// The module of a family, if registered.
pub fn family_in<'a>(families: &[&'a dyn SongFamily], name: &str) -> Option<&'a dyn SongFamily> {
    families.iter().copied().find(|f| f.id() == name)
}

/// The block keywords.
pub const MUSS_KEYWORDS: [&str; 8] = [
    "meta",
    "track",
    "arrangement",
    "section",
    "form",
    "signature",
    "end",
    "lyrics",
];

fn order_of(keyword: &str) -> i32 {
    match keyword {
        "meta" => 0,
        "track" => 1,
        "lyrics" => 2,
        "arrangement" => 3,
        "signature" => 4,
        _ => 5,
    }
}

const SIGNATURE_ORDER: i32 = 4;

/// The keys of `meta`.
pub const WORK_META_KEYS: [&str; 16] = [
    "id",
    "title",
    "composer",
    "artist",
    "license",
    "source",
    "tempo",
    "meter",
    "key",
    "origin",
    "level-scale",
    "requires",
    "source-kind",
    "source-license",
    "source-hash",
    "tool",
];
const MANDATORY_META: [&str; 6] = ["id", "title", "license", "source", "tempo", "meter"];

/// The keys of `arrangement`.
pub const ARRANGEMENT_KEYS: [&str; 15] = [
    "track", "notation", "level", "follows", "key", "tempo", "meter", "arranger", "status",
    "review", "from", "ops", "computed", "absent", "hash",
];

/// Families defined by the format (`keyboard` reads as opaque until its module is registered).
pub const KNOWN_FAMILIES: [&str; 8] = [
    "fretted",
    "keyboard",
    "wind",
    "percussion",
    "bowed",
    "voice",
    // Reserved: a show is arrangements with one `rev`.
    "light",
    "dance",
];

/// Instrument words written where a family belongs: the error names the family.
fn instrument_family(word: &str) -> Option<&'static str> {
    Some(match word {
        "guitar" | "bass" | "ukulele" | "banjo" | "mandolin" => "fretted",
        "piano" | "keys" | "organ" | "synth" => "keyboard",
        "drums" => "percussion",
        "flute" => "wind",
        "violin" | "cello" => "bowed",
        "vocals" => "voice",
        _ => return None,
    })
}

/// The family a misspelled or mistaken name meant: two edits from a known one (one for short names).
fn meant_family(name: &str) -> Option<&'static str> {
    KNOWN_FAMILIES
        .iter()
        .copied()
        .find(|k| *k != name && edit_distance(name, k) <= if k.len() > 5 { 2 } else { 1 })
        .or_else(|| instrument_family(name))
}

/// Families with no chord chart.
const NO_CHART: [&str; 4] = ["percussion", "voice", "light", "dance"];

/// The closed lists of values: `source-kind`, `ops`, `computed` (and `absent`, of the aspects).
pub fn closed_list(key: &str) -> &'static [&'static str] {
    match key {
        "source-kind" => &[
            "midi",
            "midi-performance",
            "guitar-pro",
            "musicxml",
            "mei",
            "abc",
            "ascii-tab",
            "manual",
            "audio",
            "chordpro",
            "ultrastar",
            "alphatex",
            "powertab",
            "tuxguitar",
            "tabledit",
        ],
        "ops" => &[
            "import",
            "quantize",
            "position",
            "hands",
            "reduce",
            "simplify",
            "transpose",
        ],
        "computed" | "absent" => &[
            "pitch",
            "rhythm",
            "position",
            "fingering",
            "hands",
            "chords",
            "techniques",
            "dynamics",
            "lyrics",
            "tuning",
            "form",
            "tempo",
        ],
        _ => &[],
    }
}

const LYRICS_KEYS: [&str; 6] = ["lang", "author", "of", "license", "source", "status"];

/// A BCP 47 tag, by its shape: a language, then subtags of 1–8 letters or digits.
fn is_bcp47(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let lang = parts.next().unwrap_or_default();
    (2..=3).contains(&lang.len())
        && lang.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Where the keys of a block are.
pub type KeySpans = BTreeMap<String, SourceSpan>;

/// Where things are, for the semantic diagnostics and for writing `hash:` lines in place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkSource {
    /// The header line.
    pub header: SourceSpan,
    /// The keys of `meta`.
    pub meta: KeySpans,
    /// The tracks.
    pub tracks: Vec<TrackSource>,
    /// The arrangements.
    pub arrangements: Vec<ArrangementSource>,
    /// The block `end` and its keys.
    pub end: Option<BlockSource>,
}

/// A block header and its keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BlockSource {
    /// The block word.
    pub header: SourceSpan,
    /// The keys.
    pub keys: KeySpans,
}

/// Where a track is.
pub type TrackSource = BlockSource;

/// Where an arrangement is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArrangementSource {
    /// The block word.
    pub header: SourceSpan,
    /// The keys.
    pub keys: KeySpans,
    /// The written sections.
    pub sections: Vec<SectionSource>,
    /// The form line (the header without one).
    pub form: SourceSpan,
    /// Each entry of the form.
    pub form_ids: Vec<SourceSpan>,
}

/// Where a section is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SectionSource {
    /// The word `section`.
    pub header: SourceSpan,
    /// Its attributes.
    pub attrs: KeySpans,
    /// Its bars that read.
    pub bars: Vec<BarSource>,
}

/// What reading gives: the work when no error was found, and where things are.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkReadResult {
    /// Present when no error was found.
    pub work: Option<WorkDoc>,
    /// Where things are.
    pub source: WorkSource,
}

/// The key lines of a block, in reading order.
#[derive(Debug, Clone, Default)]
struct KeyMap(Vec<KeyLine>);

impl KeyMap {
    fn get(&self, k: &str) -> Option<&KeyLine> {
        self.0.iter().find(|kv| kv.key == k)
    }
    fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    fn value(&self, k: &str) -> Option<&str> {
        self.get(k).map(|kv| kv.value.as_str())
    }
    fn remove(&mut self, k: &str) {
        self.0.retain(|kv| kv.key != k);
    }
    fn spans(&self) -> KeySpans {
        self.0
            .iter()
            .map(|kv| (kv.key.clone(), kv.key_span))
            .collect()
    }
}

struct RawTrack {
    id: String,
    header: SourceSpan,
    keys: KeyMap,
}

struct RawLyrics {
    id: String,
    name: Option<String>,
    header: SourceSpan,
    keys: KeyMap,
}

struct RawArrangement {
    id: String,
    name: Option<String>,
    header: SourceSpan,
    keys: KeyMap,
    sections: Vec<RawSection>,
    form: Option<Vec<FormEntry>>,
    form_span: Option<SourceSpan>,
    /// A misspelled `section` (reported) stands in it: its form is read on, no cascade.
    lost_section: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Block {
    Meta,
    Track,
    Lyrics,
    Arrangement,
    Section,
    Form,
    Signature,
    End,
    Extra,
}

/// Which key map a line of keys goes to; its keys written without a colon are not reported missing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Meta,
    Track(usize),
    Lyrics(usize),
    Arrangement(usize),
    Signature,
    End,
}

struct Issues<'a>(&'a mut Vec<SongIssue>);

impl Issues<'_> {
    fn at(
        &mut self,
        code: SongIssueCode,
        span: SourceSpan,
        args: SongIssueArgs,
        hint: Option<&str>,
    ) {
        self.0
            .push(issue_at(code, span, args, hint.map(String::from)));
    }
    fn key(&mut self, code: SongIssueCode, span: SourceSpan, key: &str) {
        self.at(code, span, SongIssueArgs::new().with("key", key), None);
    }
    fn plain(&mut self, code: SongIssueCode, span: SourceSpan) {
        self.at(code, span, SongIssueArgs::new(), None);
    }
}

/// `^([^ \t"]+)(?:[ \t]+"((?:[^"\\]|\\.)*)")?$` — an id and a quoted caption with its escapes
/// undone; `.` matches no line terminator, as in JavaScript.
fn id_and_name(rest: &str) -> Option<(&str, Option<String>)> {
    let id_end = rest.find([' ', '\t', '"']).unwrap_or(rest.len());
    if id_end == 0 {
        return None;
    }
    let id = &rest[..id_end];
    let after = &rest[id_end..];
    if after.is_empty() {
        return Some((id, None));
    }
    let quoted = after.trim_start_matches([' ', '\t']);
    if quoted.len() == after.len() {
        return None;
    }
    let body = quoted.strip_prefix('"')?;
    let mut name = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return chars.as_str().is_empty().then_some((id, Some(name))),
            '\\' => match chars.next() {
                Some(e) if !matches!(e, '\n' | '\r' | '\u{2028}' | '\u{2029}') => name.push(e),
                _ => return None,
            },
            c => name.push(c),
        }
    }
    None
}

#[derive(Default)]
struct Comments {
    map: CommentMap,
    pending: Vec<String>,
}

impl Comments {
    fn place(&mut self, anchor: &str, trailing: Option<&str>) {
        if self.pending.is_empty() && trailing.is_none() {
            return;
        }
        let mut before = self
            .map
            .get(anchor)
            .map(|c| c.before.clone())
            .unwrap_or_default();
        before.append(&mut self.pending);
        self.map.set(
            anchor,
            SongComments {
                before,
                trailing: trailing.map(String::from),
            },
        );
    }
}

/// Reads lines 2… of a `muss 1` text (`lines[0]` is the header, already checked).
#[allow(clippy::too_many_lines)]
pub fn read_muss(
    lines: &[String],
    issues: &mut Vec<SongIssue>,
    families: &[&dyn SongFamily],
) -> WorkReadResult {
    let mut io = Issues(issues);
    let first = lines.first().map_or("", String::as_str);
    let header = span_of(1, first, 0, first.len());

    let mut block: Option<Block> = None;
    let mut last_order: i32 = -1;
    let mut meta_span: Option<SourceSpan> = None;
    let mut meta = KeyMap::default();
    let mut tracks: Vec<RawTrack> = Vec::new();
    let mut arrangements: Vec<RawArrangement> = Vec::new();
    let mut signature: Option<(String, SourceSpan, KeyMap)> = None;
    let mut raw_lyrics: Vec<RawLyrics> = Vec::new();
    #[derive(PartialEq, Clone, Copy)]
    enum Last {
        Bar,
        Lyric,
        Other,
    }
    let mut last = Last::Other;
    let mut end_span: Option<SourceSpan> = None;
    let mut end_keys = KeyMap::default();
    let mut extra_blocks: Vec<SongExtraBlock> = Vec::new();
    // The block whose lines are read now: an index into `extra_blocks`, or a misspelled one's
    // lines (not kept).
    let mut extra_target: Option<usize> = None;
    let mut lost_lines: Vec<String> = Vec::new();
    let mut extra_spans: Vec<SourceSpan> = Vec::new();
    // Comments: a comment line belongs to the next element, a trailing one to its own line; both
    // by the element's address, so the printer puts them back.
    let mut comments = Comments::default();
    let mut block_at = String::new();
    let mut reported: Vec<&str> = Vec::new();
    // The keyword the current `extra` block misspells (reported), if it does.
    let mut misspelled: Option<&str> = None;
    // Keys written without their colon, by block: not reported missing too.
    let mut bad_keys: Vec<(Target, String)> = Vec::new();

    for (n, raw) in lines.iter().enumerate().skip(1) {
        let raw = raw.as_str();
        let b = raw.as_bytes();
        let line = n + 1;
        let indent = indent_of(raw);
        let end = end_of(raw);
        if indent >= end {
            continue;
        }
        if b[indent] == b'#' {
            comments.pending.push(raw[indent..end].into());
            continue;
        }
        // A word is followed by a blank or the end of the line; `track:` is a key, not a block.
        let word: Option<&str> = {
            let mut k = indent;
            if b[k].is_ascii_lowercase() {
                k += 1;
                while b
                    .get(k)
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
                {
                    k += 1;
                }
                (k == end || is_blank(b.get(k))).then(|| &raw[indent..k])
            } else {
                None
            }
        };
        let keyword = word.filter(|w| MUSS_KEYWORDS.contains(w));
        let arrangement = arrangements.len().checked_sub(1);

        // The header stands on line 1 only: another one is the next work of a bundle.
        if indent == 0 && word == Some("muss") && key_line(raw, line).is_none() {
            io.plain(SongIssueCode::MisplacedHeader, span_of(line, raw, 0, end));
            break;
        }
        // After `end`: its keys, then blank lines and comments only.
        if block == Some(Block::End) && (indent == 0 || key_line(raw, line).is_none()) {
            io.plain(
                SongIssueCode::ContentAfterEnd,
                span_of(line, raw, indent, end),
            );
            break;
        }

        if block == Some(Block::Extra) && keyword.is_none() && (indent > 0 || word.is_none()) {
            // A data line `>` is verbatim, trailing blanks too.
            let lines_now = match extra_target {
                Some(x) => &mut extra_blocks[x].lines,
                None => &mut lost_lines,
            };
            comments.place(&format!("{block_at}/{}", lines_now.len()), None);
            lines_now.push(if b[indent] == b'>' {
                raw[indent..].into()
            } else {
                raw[indent..end].into()
            });
            continue;
        }
        let kind = last;
        last = Last::Other;
        if b[indent] == b'|' {
            match arrangement {
                Some(ai)
                    if block == Some(Block::Section) && !arrangements[ai].sections.is_empty() =>
                {
                    let a = &mut arrangements[ai];
                    let si = a.sections.len() - 1;
                    let section = &mut a.sections[si];
                    section.bars.push(super::read_lines::RawBar {
                        line,
                        text: raw.into(),
                        lyrics: Vec::new(),
                    });
                    let bi = section.bars.len() - 1;
                    comments.place(
                        &format!("{block_at}/s{si}/b{bi}"),
                        trailing_comment(raw, indent, end, false),
                    );
                    last = Last::Bar;
                }
                _ => io.plain(
                    SongIssueCode::BarOutsideSection,
                    span_of(line, raw, indent, indent + 1),
                ),
            }
            continue;
        }
        if b[indent] == b'"' {
            let bar = arrangement.and_then(|ai| {
                let a = &mut arrangements[ai];
                let si = a.sections.len().checked_sub(1)?;
                let bi = a.sections[si].bars.len().checked_sub(1)?;
                Some((si, bi, &mut a.sections[si].bars[bi]))
            });
            match bar {
                Some((si, bi, bar)) if block == Some(Block::Section) && kind != Last::Other => {
                    bar.lyrics.push((line, raw.into()));
                    comments.place(&format!("{block_at}/s{si}/b{bi}/\""), None);
                    last = Last::Lyric;
                }
                _ => io.plain(
                    SongIssueCode::LyricOutsideBar,
                    span_of(line, raw, indent, indent + 1),
                ),
            }
            continue;
        }
        let target: Option<Target> = match block {
            Some(Block::Meta) => Some(Target::Meta),
            Some(Block::Track) => tracks.len().checked_sub(1).map(Target::Track),
            Some(Block::Lyrics) => raw_lyrics.len().checked_sub(1).map(Target::Lyrics),
            Some(Block::Arrangement) => arrangement.map(Target::Arrangement),
            Some(Block::Signature) => signature.as_ref().map(|_| Target::Signature),
            Some(Block::End) => Some(Target::End),
            _ => None,
        };
        // `tempo 100`, `  track guitar`: a key of the block without its colon (`track` is a keyword
        // too) — named, and not reported missing as well.
        if let (Some(t), Some(w)) = (target, word) {
            let known: bool = match block {
                Some(Block::Track) => {
                    ["family", "instrument", "voices"].contains(&w)
                        || tracks
                            .last()
                            .and_then(|t| t.keys.value("family"))
                            .and_then(|f| family_in(families, f))
                            .is_some_and(|f| f.track_keys().contains(&w))
                }
                Some(Block::Meta) => WORK_META_KEYS.contains(&w),
                Some(Block::Arrangement) => ARRANGEMENT_KEYS.contains(&w),
                Some(Block::Lyrics) => LYRICS_KEYS.contains(&w),
                Some(Block::End) => w == "hash",
                _ => false,
            };
            if indent > 0 && known {
                io.at(
                    SongIssueCode::BadKeyLine,
                    span_of(line, raw, indent, end),
                    SongIssueArgs::new().with("key", w),
                    Some(&format!("{w}: …")),
                );
                bad_keys.push((t, w.into()));
                continue;
            }
        }
        if keyword.is_none() {
            // Column 1 is the structure's: there a word and a blank head a block (`words :a`), a
            // key is `key:` — the colon right after it.
            let kv = if indent == 0 && word.is_some() {
                None
            } else {
                key_line(raw, line)
            };
            if let Some(kv) = kv {
                if matches!(block, Some(Block::Section | Block::Form)) {
                    io.key(SongIssueCode::MisplacedKey, kv.key_span, &kv.key);
                    continue;
                }
                if let Some(t) = target {
                    let map = match t {
                        Target::Meta => &mut meta,
                        Target::Track(i) => &mut tracks[i].keys,
                        Target::Lyrics(i) => &mut raw_lyrics[i].keys,
                        Target::Arrangement(i) => &mut arrangements[i].keys,
                        Target::Signature => match signature.as_mut() {
                            Some(s) => &mut s.2,
                            None => continue,
                        },
                        Target::End => &mut end_keys,
                    };
                    let (key, key_span, empty) = (kv.key.clone(), kv.key_span, kv.value.is_empty());
                    if map.has(&key) {
                        io.key(SongIssueCode::DuplicateKey, key_span, &key);
                    } else {
                        map.0.push(kv);
                    }
                    comments.place(&format!("{block_at}.{key}"), None);
                    if empty {
                        io.key(SongIssueCode::EmptyValue, key_span, &key);
                    }
                    continue;
                }
            }
        }
        if let Some(keyword) = keyword {
            let word_span = span_of(line, raw, indent, indent + keyword.len());
            let mut rest_at = indent + keyword.len();
            while is_blank(b.get(rest_at)) {
                rest_at += 1;
            }
            let rest = &raw[rest_at..rest_at.max(end)];
            let rest_span = if rest.is_empty() {
                word_span
            } else {
                span_of(line, raw, rest_at, end)
            };
            let block_args = || SongIssueArgs::new().with("block", keyword);
            if keyword == "section" || keyword == "form" {
                let refused = match (arrangement, block) {
                    (None, _) | (_, None) => true,
                    (_, Some(Block::Signature | Block::Track | Block::Lyrics)) => true,
                    // After a misspelled `section`/`form` the arrangement reads on; after any other
                    // block — `arangement` too — a section is out of place.
                    (_, Some(Block::Extra)) => {
                        misspelled != Some("section") && misspelled != Some("form")
                    }
                    _ => false,
                };
                let Some(ai) = arrangement.filter(|_| !refused) else {
                    io.at(SongIssueCode::BlockOrder, word_span, block_args(), None);
                    block = None;
                    continue;
                };
                if keyword == "section" {
                    if block == Some(Block::Form) {
                        io.at(SongIssueCode::BlockOrder, word_span, block_args(), None);
                    }
                    let trailing = trailing_comment(raw, rest_at, end, true);
                    let section = section_header(
                        raw,
                        line,
                        word_span,
                        rest_at,
                        cut(raw, end, trailing),
                        io.0,
                        RefStyle::Arrangement,
                    );
                    let a = &mut arrangements[ai];
                    a.sections.push(section);
                    comments.place(&format!("{block_at}/s{}", a.sections.len() - 1), trailing);
                    block = Some(Block::Section);
                } else {
                    let a = &mut arrangements[ai];
                    if a.form_span.is_some() {
                        io.at(
                            SongIssueCode::DuplicateBlock,
                            word_span,
                            SongIssueArgs::new().with("block", "form"),
                            None,
                        );
                    } else if a.sections.is_empty() && !a.lost_section {
                        // After a misspelled `section` (reported), the form is read on: no cascade.
                        io.at(
                            SongIssueCode::BlockOrder,
                            word_span,
                            SongIssueArgs::new().with("block", "form"),
                            None,
                        );
                    } else {
                        a.form_span = Some(word_span);
                        let mut form = Vec::new();
                        form_ids(raw, line, rest_at, end, word_span, &mut form, io.0);
                        a.form = Some(form);
                        comments.place(
                            &format!("{block_at}/form"),
                            trailing_comment(raw, rest_at, end, false),
                        );
                    }
                    block = Some(Block::Form);
                }
                continue;
            }
            let order = order_of(keyword);
            let once = match keyword {
                "meta" => meta_span,
                "signature" => signature.as_ref().map(|s| s.1),
                _ => None,
            };
            if once.is_some() {
                io.at(SongIssueCode::DuplicateBlock, word_span, block_args(), None);
            } else if order < last_order {
                io.at(SongIssueCode::BlockOrder, word_span, block_args(), None);
            }
            last_order = last_order.max(order);
            match keyword {
                "meta" => {
                    block = Some(Block::Meta);
                    block_at = "meta".into();
                    comments.place(&block_at, None);
                    meta_span.get_or_insert(word_span);
                    if !rest.is_empty() {
                        io.plain(SongIssueCode::UnexpectedText, rest_span);
                    }
                }
                "track" => {
                    block = Some(Block::Track);
                    if !is_slug(rest) {
                        io.plain(SongIssueCode::BadId, rest_span);
                    } else if tracks.iter().any(|t| t.id == rest) {
                        io.at(
                            SongIssueCode::DuplicateTrack,
                            rest_span,
                            SongIssueArgs::new().with("track", rest),
                            None,
                        );
                    } else if tracks.len() == WORK_LIMITS.tracks {
                        io.at(
                            SongIssueCode::TooManyTracks,
                            word_span,
                            SongIssueArgs::new().with("limit", WORK_LIMITS.tracks),
                            None,
                        );
                    }
                    tracks.push(RawTrack {
                        id: rest.into(),
                        header: word_span,
                        keys: KeyMap::default(),
                    });
                    block_at = format!("t{}", tracks.len() - 1);
                    comments.place(&block_at, None);
                }
                "arrangement" => {
                    block = Some(Block::Arrangement);
                    let head = id_and_name(rest);
                    let id = head.as_ref().map_or("", |h| h.0);
                    if head.is_none() || !is_slug(id) {
                        io.plain(SongIssueCode::BadId, rest_span);
                    } else if arrangements.iter().any(|a| a.id == id) {
                        io.at(
                            SongIssueCode::DuplicateArrangement,
                            rest_span,
                            SongIssueArgs::new().with("arrangement", id),
                            None,
                        );
                    } else if arrangements.len() == WORK_LIMITS.arrangements {
                        io.at(
                            SongIssueCode::TooManyArrangements,
                            word_span,
                            SongIssueArgs::new().with("limit", WORK_LIMITS.arrangements),
                            None,
                        );
                    }
                    let name = head.as_ref().and_then(|h| h.1.clone());
                    if name.as_deref() == Some("") {
                        io.at(
                            SongIssueCode::EmptyValue,
                            rest_span,
                            SongIssueArgs::new().with("key", "name"),
                            None,
                        );
                    }
                    arrangements.push(RawArrangement {
                        id: id.into(),
                        name: name.filter(|n| !n.is_empty()),
                        header: word_span,
                        keys: KeyMap::default(),
                        sections: Vec::new(),
                        form: None,
                        form_span: None,
                        lost_section: false,
                    });
                    block_at = format!("a{}", arrangements.len() - 1);
                    comments.place(&block_at, None);
                }
                "lyrics" => {
                    block = Some(Block::Lyrics);
                    let head = id_and_name(rest);
                    let id = head.as_ref().map_or("", |h| h.0);
                    // A layer id starts with a letter: `"2` is a stanza, `"ru.2` a layer and a stanza.
                    if head.is_none() || !is_slug(id) || !id.as_bytes()[0].is_ascii_lowercase() {
                        io.plain(SongIssueCode::BadId, rest_span);
                    } else if raw_lyrics.iter().any(|l| l.id == id) {
                        io.at(
                            SongIssueCode::DuplicateLyrics,
                            rest_span,
                            SongIssueArgs::new().with("lyrics", id),
                            None,
                        );
                    } else if raw_lyrics.len() == WORK_LIMITS.lyrics {
                        io.at(
                            SongIssueCode::TooManyLyrics,
                            word_span,
                            SongIssueArgs::new().with("limit", WORK_LIMITS.lyrics),
                            None,
                        );
                    }
                    let name = head.as_ref().and_then(|h| h.1.clone());
                    if name.as_deref() == Some("") {
                        io.at(
                            SongIssueCode::EmptyValue,
                            rest_span,
                            SongIssueArgs::new().with("key", "name"),
                            None,
                        );
                    }
                    raw_lyrics.push(RawLyrics {
                        id: id.into(),
                        name: name.filter(|n| !n.is_empty()),
                        header: word_span,
                        keys: KeyMap::default(),
                    });
                    block_at = format!("l{}", raw_lyrics.len() - 1);
                    comments.place(&block_at, None);
                }
                "end" => {
                    block = Some(Block::End);
                    block_at = "end".into();
                    comments.place(&block_at, None);
                    end_span = Some(word_span);
                    if !rest.is_empty() {
                        io.plain(SongIssueCode::UnexpectedText, rest_span);
                    }
                }
                _ => {
                    block = Some(Block::Signature);
                    block_at = "sig".into();
                    comments.place(&block_at, None);
                    signature = Some((rest.into(), word_span, KeyMap::default()));
                    if rest.is_empty() {
                        io.at(
                            SongIssueCode::EmptyValue,
                            word_span,
                            SongIssueArgs::new().with("key", "signature"),
                            None,
                        );
                    } else {
                        io.at(
                            SongIssueCode::UnsupportedSignature,
                            rest_span,
                            SongIssueArgs::new().with("alg", rest),
                            None,
                        );
                    }
                }
            }
            continue;
        }
        if let (Some(word), 0) = (word, indent) {
            let near = MUSS_KEYWORDS
                .iter()
                .copied()
                .find(|k| edit_distance(word, k) <= if k.len() > 5 { 2 } else { 1 });
            let word_span = span_of(line, raw, indent, indent + word.len());
            extra_target = None;
            lost_lines.clear();
            block = Some(Block::Extra);
            misspelled = near;
            if let Some(near) = near {
                io.at(
                    SongIssueCode::MisspelledBlock,
                    word_span,
                    SongIssueArgs::new(),
                    Some(near),
                );
                reported.push(near);
                if near == "section" {
                    if let Some(ai) = arrangement {
                        arrangements[ai].lost_section = true;
                    }
                }
                continue;
            }
            // The tail is closed: `[signature] [end]`.
            if last_order >= SIGNATURE_ORDER {
                io.at(
                    SongIssueCode::BlockOrder,
                    word_span,
                    SongIssueArgs::new().with("block", word),
                    None,
                );
            } else if !word.starts_with("x-") {
                // An `x-…` block is an extension: kept silently.
                io.at(
                    SongIssueCode::UnknownBlock,
                    word_span,
                    SongIssueArgs::new().with("block", word),
                    None,
                );
            }
            let mut head_at = indent + word.len();
            while is_blank(b.get(head_at)) {
                head_at += 1;
            }
            extra_blocks.push(SongExtraBlock {
                word: word.into(),
                head: raw[head_at..head_at.max(end)].into(),
                lines: Vec::new(),
            });
            extra_target = Some(extra_blocks.len() - 1);
            extra_spans.push(word_span);
            block_at = format!("x{}", extra_blocks.len() - 1);
            comments.place(&block_at, None);
            continue;
        }
        let hint = matches!(block, Some(Block::Meta | Block::Track | Block::Arrangement))
            .then_some("key: value");
        io.at(
            SongIssueCode::UnexpectedLine,
            span_of(line, raw, indent, end),
            SongIssueArgs::new(),
            hint,
        );
    }

    let has = |keys: &KeyMap, target: Target, k: &str| {
        keys.has(k) || bad_keys.iter().any(|(t, key)| *t == target && key == k)
    };

    for (b, span) in [
        ("meta", meta_span),
        ("track", tracks.first().map(|t| t.header)),
        ("arrangement", arrangements.first().map(|a| a.header)),
    ] {
        if span.is_none() && !reported.contains(&b) {
            io.at(
                SongIssueCode::MissingBlock,
                header,
                SongIssueArgs::new().with("block", b),
                None,
            );
        }
    }

    // ----- meta -----
    let meta_source = meta.spans();
    if let Some(meta_span) = meta_span {
        for k in MANDATORY_META {
            if !has(&meta, Target::Meta, k) && !reported.contains(&k) {
                io.key(SongIssueCode::MissingMeta, meta_span, k);
            }
        }
        if !has(&meta, Target::Meta, "composer") && !has(&meta, Target::Meta, "artist") {
            io.key(SongIssueCode::MissingMeta, meta_span, "composer");
        }
    }
    // The file hash moved to `end`.
    if let Some(meta_hash) = meta.get("hash") {
        io.at(
            SongIssueCode::MisplacedKey,
            meta_hash.key_span,
            SongIssueArgs::new().with("key", "hash"),
            Some("end"),
        );
        meta.remove("hash");
    }
    for kv in &end_keys.0 {
        if kv.key != "hash" {
            io.key(SongIssueCode::MisplacedKey, kv.key_span, &kv.key);
        }
    }
    // `title-<lang>`: the title in a language, any BCP 47 tag in lower case.
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    let title_keys: Vec<KeyLine> = meta
        .0
        .iter()
        .filter(|kv| kv.key.starts_with("title-"))
        .cloned()
        .collect();
    for kv in title_keys {
        let tag = &kv.key[6..];
        if is_bcp47(tag) {
            titles.insert(tag.into(), kv.value.clone());
        } else {
            io.at(
                SongIssueCode::BadLang,
                kv.key_span,
                SongIssueArgs::new(),
                Some("title-en"),
            );
        }
        meta.remove(&kv.key);
    }
    let meta_extra = extra_of(&meta, &WORK_META_KEYS, SongIssueCode::UnknownMeta, &mut io);
    let id = check(
        &meta,
        "id",
        |v| is_slug(v).then(|| v.to_string()),
        SongIssueCode::BadId,
        None,
        &mut io,
    );
    let tempo = check(
        &meta,
        "tempo",
        read_tempo,
        SongIssueCode::BadTempo,
        None,
        &mut io,
    );
    let meter = check(
        &meta,
        "meter",
        parse_meter,
        SongIssueCode::BadMeter,
        Some("4/4"),
        &mut io,
    );
    let key = check(
        &meta,
        "key",
        parse_key,
        SongIssueCode::BadKey,
        Some("A minor"),
        &mut io,
    );
    let origin = check(
        &meta,
        "origin",
        |v| parse_refs(v, RefStyle::Arrangement),
        SongIssueCode::BadOrigin,
        None,
        &mut io,
    );
    let level_scale = check(
        &meta,
        "level-scale",
        read_level,
        SongIssueCode::BadLevelScale,
        None,
        &mut io,
    );
    let requires = list_of(&meta, "requires", false);
    // No feature of `requires:` is implemented yet: each one stops reading.
    if let (Some(features), Some(kv)) = (&requires, meta.get("requires")) {
        for f in features {
            io.at(
                SongIssueCode::UnsupportedFeature,
                kv.value_span,
                SongIssueArgs::new().with("feature", f.as_str()),
                None,
            );
        }
    }
    closed(&meta, "source-kind", closed_list("source-kind"), &mut io);
    let source_hash = hash_of(&meta, "source-hash", &mut io);
    let file_hash = hash_of(&end_keys, "hash", &mut io);

    comments.place("eof", None);

    // ----- extension data -----
    for (k, x) in extra_blocks.iter().enumerate() {
        if !x.word.starts_with("x-") {
            continue;
        }
        let span = extra_spans[k];
        let data = extension_data(x);
        if let Some(hash) = data.keys.get("hash") {
            let good = hash.strip_prefix("sha256-").is_some_and(|h| {
                h.len() == 64
                    && h.bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            });
            if !good {
                io.at(
                    SongIssueCode::BadHash,
                    span,
                    SongIssueArgs::new(),
                    Some("sha256-…"),
                );
                continue;
            }
        }
        match extension_fault(&data) {
            Some(ExtensionFault::Encoding { value }) => io.at(
                SongIssueCode::BadListValue,
                span,
                SongIssueArgs::new()
                    .with("key", "encoding")
                    .with("value", value),
                Some("base64"),
            ),
            Some(ExtensionFault::Data) => io.at(
                SongIssueCode::BadExtensionData,
                span,
                SongIssueArgs::new().with("block", x.word.as_str()),
                None,
            ),
            Some(ExtensionFault::Hash { expected, actual }) => io.at(
                SongIssueCode::ExtensionHashMismatch,
                span,
                SongIssueArgs::new()
                    .with("block", x.word.as_str())
                    .with("expected", expected)
                    .with("actual", actual),
                None,
            ),
            None => {}
        }
    }

    // ----- tracks -----
    let mut track_sources: Vec<TrackSource> = Vec::new();
    let mut track_models: Vec<SongTrack> = Vec::new();
    let mut opaque_warned = false;
    for (ti, t) in tracks.iter().enumerate() {
        let target = Target::Track(ti);
        track_sources.push(BlockSource {
            header: t.header,
            keys: t.keys.spans(),
        });
        for k in ["family", "instrument"] {
            if !has(&t.keys, target, k) {
                io.key(SongIssueCode::MissingTrackKey, t.header, k);
            }
        }
        let family_line = t.keys.get("family");
        let family_name = family_line.map_or("", |kv| kv.value.as_str());
        let known = family_in(families, family_name);
        let meant = if known.is_some()
            || KNOWN_FAMILIES.contains(&family_name)
            || is_extension(family_name)
        {
            None
        } else {
            meant_family(family_name)
        };
        let legal = meant.is_none() && is_slug(family_name);
        if let Some(kv) = family_line.filter(|_| !family_name.is_empty()) {
            if !legal {
                io.at(
                    SongIssueCode::UnknownFamily,
                    kv.value_span,
                    SongIssueArgs::new().with("family", family_name),
                    meant,
                );
            } else if known.is_none() && !opaque_warned {
                opaque_warned = true;
                io.at(
                    SongIssueCode::OpaqueFamily,
                    kv.value_span,
                    SongIssueArgs::new().with("family", family_name),
                    None,
                );
            }
        }
        let voices_line = t.keys.get("voices").filter(|kv| !kv.value.is_empty());
        let mut voices: Vec<String> = voices_line.map_or_else(Vec::new, |kv| {
            split_blanks(&kv.value)
                .into_iter()
                .map(String::from)
                .collect()
        });
        if let Some(kv) = voices_line {
            let distinct = voices
                .iter()
                .enumerate()
                .all(|(i, v)| !voices[..i].contains(v));
            if voices.len() > 4 || !distinct || !voices.iter().all(|v| is_slug(v)) {
                io.plain(SongIssueCode::BadVoices, kv.value_span);
                voices = Vec::new(); // reported once: the bars are not held to a broken declaration
            } else if let Some(labels) = known.and_then(|f| f.voice_labels()) {
                if voices.iter().any(|v| !labels.contains(&v.as_str())) {
                    io.at(
                        SongIssueCode::BadVoices,
                        kv.value_span,
                        SongIssueArgs::new(),
                        Some(&labels.join(" ")),
                    );
                    voices = Vec::new();
                }
            }
        }
        for k in known.map_or(&[][..], |f| f.required_track_keys()) {
            if !has(&t.keys, target, k) {
                io.key(SongIssueCode::MissingTrackKey, t.header, k);
            }
        }
        let fretted = family_name == "fretted";
        let own_keys = known.map_or(&[][..], |f| f.track_keys());
        let mut extra = BTreeMap::new();
        for kv in &t.keys.0 {
            if ["family", "instrument", "voices"].contains(&kv.key.as_str())
                || own_keys.contains(&kv.key.as_str())
            {
                continue;
            }
            // An opaque family's keys are its own: kept without a warning.
            if known.is_some() && !is_extension(&kv.key) {
                io.key(SongIssueCode::UnknownTrackKey, kv.key_span, &kv.key);
            }
            extra.insert(kv.key.clone(), kv.value.clone());
        }
        let (mut tuning, mut capo, mut frets) = (Vec::new(), 0, 0);
        if fretted {
            // The model of a neck needs its strings, whatever module reads the atoms.
            if !has(&t.keys, target, "tuning") {
                io.key(SongIssueCode::MissingTrackKey, t.header, "tuning");
            }
            tuning = read_tuning(t.keys.get("tuning"), &mut io);
            capo = whole_key(&t.keys, "capo", 0, 24, SongIssueCode::BadCapo, 0, &mut io);
            frets = whole_key(
                &t.keys,
                "frets",
                1,
                36,
                SongIssueCode::BadFrets,
                24,
                &mut io,
            );
        }
        track_models.push(SongTrack {
            id: t.id.clone(),
            family: family_name.into(),
            voices,
            instrument: t.keys.value("instrument").unwrap_or_default().into(),
            tuning,
            capo,
            frets,
            extra,
        });
    }

    // ----- layers of words -----
    let mut layers: Vec<LyricsLayer> = Vec::new();
    for (li, l) in raw_lyrics.iter().enumerate() {
        for k in ["lang", "license", "source"] {
            if !has(&l.keys, Target::Lyrics(li), k) {
                io.key(SongIssueCode::MissingLyricsKey, l.header, k);
            }
        }
        let lang = check(
            &l.keys,
            "lang",
            |v| is_bcp47(v).then(|| v.to_string()),
            SongIssueCode::BadLang,
            Some("ru"),
            &mut io,
        );
        let of = l.keys.get("of");
        if let Some(of) = of.filter(|of| !of.value.is_empty()) {
            if !layers.iter().any(|x| x.id == of.value) {
                io.at(
                    SongIssueCode::BadLyricsOf,
                    of.value_span,
                    SongIssueArgs::new().with("of", of.value.as_str()),
                    None,
                );
            }
        }
        let status = check(
            &l.keys,
            "status",
            read_status,
            SongIssueCode::BadStatus,
            Some("draft"),
            &mut io,
        );
        let extra = extra_of(&l.keys, &LYRICS_KEYS, SongIssueCode::UnknownMeta, &mut io);
        layers.push(LyricsLayer {
            id: l.id.clone(),
            name: l.name.clone(),
            lang: lang.unwrap_or_default(),
            author: l.keys.value("author").map(String::from),
            of: of.map(|of| of.value.clone()),
            license: l.keys.value("license").unwrap_or_default().into(),
            source: l.keys.value("source").unwrap_or_default().into(),
            status,
            extra,
        });
    }
    let layer_ids: Vec<String> = layers.iter().map(|l| l.id.clone()).collect();

    // ----- arrangements -----
    let mut arrangement_sources: Vec<ArrangementSource> = Vec::new();
    let mut arrangement_models: Vec<Arrangement> = Vec::new();
    let mut meter_of: BTreeMap<String, Meter> = BTreeMap::new();
    for (index, a) in arrangements.iter().enumerate() {
        let target = Target::Arrangement(index);
        if !has(&a.keys, target, "track") {
            io.at(
                SongIssueCode::MissingArrangementKey,
                a.header,
                SongIssueArgs::new().with("key", "track"),
                None,
            );
        }
        if a.sections.is_empty() && !a.lost_section {
            io.at(
                SongIssueCode::MissingBlock,
                a.header,
                SongIssueArgs::new().with("block", "section"),
                None,
            );
        }
        let extra = extra_of(
            &a.keys,
            &ARRANGEMENT_KEYS,
            SongIssueCode::UnknownMeta,
            &mut io,
        );
        let track_id = a.keys.value("track").unwrap_or_default();
        let track_index = tracks.iter().position(|t| t.id == track_id);
        // No track at all is `missing-block` already.
        if !track_id.is_empty() && track_index.is_none() && !tracks.is_empty() {
            if let Some(kv) = a.keys.get("track") {
                io.at(
                    SongIssueCode::UnknownTrack,
                    kv.value_span,
                    SongIssueArgs::new().with("track", track_id),
                    None,
                );
            }
        }
        let track = track_index.and_then(|i| track_models.get(i));
        let notation = check(
            &a.keys,
            "notation",
            |v| match v {
                "notes" => Some(SongNotation::Notes),
                "chart" => Some(SongNotation::Chart),
                _ => None,
            },
            SongIssueCode::BadNotation,
            Some("chart"),
            &mut io,
        );
        if let (Some(SongNotation::Chart), Some(track), Some(kv)) =
            (notation, track, a.keys.get("notation"))
        {
            if NO_CHART.contains(&track.family.as_str()) {
                io.at(
                    SongIssueCode::UnsupportedNotation,
                    kv.value_span,
                    SongIssueArgs::new().with("family", track.family.as_str()),
                    None,
                );
            }
        }
        let level = check(
            &a.keys,
            "level",
            read_level,
            SongIssueCode::BadLevel,
            None,
            &mut io,
        );
        let follows = check(
            &a.keys,
            "follows",
            |v| is_slug(v).then(|| v.to_string()),
            SongIssueCode::BadId,
            None,
            &mut io,
        );
        let follows_line = a.keys.get("follows");
        if let (Some(f), Some(kv)) = (&follows, follows_line) {
            if !arrangements[..index].iter().any(|b| b.id == *f) {
                io.at(
                    SongIssueCode::BadFollows,
                    kv.value_span,
                    SongIssueArgs::new().with("follows", f.as_str()),
                    None,
                );
            }
        }
        if follows.is_some() {
            for k in ["tempo", "meter"] {
                if let Some(kv) = a.keys.get(k) {
                    io.key(SongIssueCode::MisplacedAttribute, kv.key_span, k);
                }
            }
            if let Some(form_span) = a.form_span {
                io.plain(SongIssueCode::FollowerForm, form_span);
            }
        }
        if follows.is_none()
            && a.form_span.is_none()
            && follows_line.is_none()
            && !a.sections.is_empty()
        {
            io.at(
                SongIssueCode::MissingForm,
                a.header,
                SongIssueArgs::new().with("arrangement", a.id.as_str()),
                None,
            );
        }
        let arr_key = check(
            &a.keys,
            "key",
            parse_key,
            SongIssueCode::BadKey,
            Some("A minor"),
            &mut io,
        );
        let arr_tempo = check(
            &a.keys,
            "tempo",
            read_tempo,
            SongIssueCode::BadTempo,
            None,
            &mut io,
        );
        let arr_meter = check(
            &a.keys,
            "meter",
            parse_meter,
            SongIssueCode::BadMeter,
            Some("4/4"),
            &mut io,
        );
        let status = check(
            &a.keys,
            "status",
            read_status,
            SongIssueCode::BadStatus,
            Some("draft"),
            &mut io,
        );
        let review = check(
            &a.keys,
            "review",
            |v| match v {
                "generated" => Some(SongReview::Generated),
                "reviewed" => Some(SongReview::Reviewed),
                "authored" => Some(SongReview::Authored),
                _ => None,
            },
            SongIssueCode::BadReview,
            Some("authored"),
            &mut io,
        );
        let from = check(
            &a.keys,
            "from",
            |v| is_slug(v).then(|| v.to_string()),
            SongIssueCode::BadId,
            None,
            &mut io,
        );
        let ops = closed(&a.keys, "ops", closed_list("ops"), &mut io);
        let computed = closed(&a.keys, "computed", closed_list("computed"), &mut io);
        let absent = closed(&a.keys, "absent", closed_list("absent"), &mut io);
        let hash = hash_of(&a.keys, "hash", &mut io);

        // The meter in effect at the start of every section: the leader's, along the chain.
        let leader_meter = follows.as_ref().and_then(|f| meter_of.get(f).copied());
        let start_meter = leader_meter.or(arr_meter).or(meter).unwrap_or(COMMON_TIME);
        meter_of.insert(a.id.clone(), start_meter);
        let opaque;
        let family: Option<&dyn SongFamily> = match track {
            Some(t) => match family_in(families, &t.family) {
                Some(f) => Some(f),
                None => {
                    opaque = OpaqueFamily::new(&t.family);
                    Some(&opaque)
                }
            },
            None => None,
        };
        let mut section_sources: Vec<SectionSource> = Vec::new();
        let mut sections: Vec<SongSection> = Vec::new();
        for s in &a.sections {
            if follows.is_some() {
                if s.name.is_some() {
                    io.key(SongIssueCode::MisplacedAttribute, s.header, "name");
                }
                if s.role.is_some() {
                    if let Some(span) = s.attrs.get("role") {
                        io.key(SongIssueCode::MisplacedAttribute, *span, "role");
                    }
                }
            }
            let mut in_effect = start_meter;
            let mut bars: Vec<SongBar> = Vec::new();
            let mut bar_sources: Vec<BarSource> = Vec::new();
            if let (Some(family), Some(track)) = (family, track) {
                for b in &s.bars {
                    let ctx = BarReadContext {
                        line: b.line,
                        meter: in_effect,
                        family,
                        track,
                        voices: (!track.voices.is_empty()).then_some(track.voices.as_slice()),
                    };
                    let Some(parsed) = parse_bar(&b.text, &ctx, io.0) else {
                        continue;
                    };
                    let mut bar = parsed.bar;
                    if let Some(lyrics) = read_lyrics(&b.lyrics, &layer_ids, io.0) {
                        bar.lyrics = lyrics;
                    }
                    if let Some(m) = bar.meter {
                        in_effect = m;
                    }
                    bars.push(bar);
                    bar_sources.push(parsed.source);
                }
            }
            if s.bars.is_empty() {
                io.at(
                    SongIssueCode::EmptySection,
                    s.header,
                    SongIssueArgs::new().with("section", s.id.as_str()),
                    None,
                );
            }
            section_sources.push(SectionSource {
                header: s.header,
                attrs: s.attrs.clone(),
                bars: bar_sources,
            });
            sections.push(SongSection {
                id: s.id.clone(),
                name: s.name.clone(),
                role: s.role.clone(),
                ring: s.ring,
                strum: s.strum.clone(),
                swing: s.swing,
                origin: s.origin.clone(),
                bars,
                extra: s.extra.clone(),
            });
        }
        arrangement_sources.push(ArrangementSource {
            header: a.header,
            keys: a.keys.spans(),
            sections: section_sources,
            form: a.form_span.unwrap_or(a.header),
            form_ids: a
                .form
                .as_ref()
                .map_or_else(Vec::new, |f| f.iter().map(|e| e.span).collect()),
        });
        arrangement_models.push(Arrangement {
            id: a.id.clone(),
            name: a.name.clone(),
            track: track_id.into(),
            notation: notation.unwrap_or(SongNotation::Notes),
            level,
            follows,
            key: arr_key,
            tempo: arr_tempo,
            meter: arr_meter,
            arranger: a
                .keys
                .value("arranger")
                .filter(|v| !v.is_empty())
                .map(String::from),
            status,
            review,
            from,
            ops,
            computed,
            absent,
            hash,
            extra,
            sections,
            form: a
                .form
                .as_ref()
                .map(|f| f.iter().map(|e| e.id.clone()).collect()),
        });
    }

    let source = WorkSource {
        header,
        meta: meta_source,
        tracks: track_sources,
        arrangements: arrangement_sources,
        end: end_span.map(|h| BlockSource {
            header: h,
            keys: end_keys.spans(),
        }),
    };
    if io.0.iter().any(|i| i.severity == SongSeverity::Error) {
        return WorkReadResult { work: None, source };
    }
    let (Some(id), Some(tempo), Some(meter)) = (id, tempo, meter) else {
        // Unreachable when no error was reported: a missing or bad mandatory key is an error.
        return WorkReadResult { work: None, source };
    };
    let value = |k: &str| meta.value(k).map(String::from);
    let meta_model = WorkMeta {
        title: value("title").unwrap_or_default(),
        titles,
        composer: value("composer"),
        artist: value("artist"),
        license: value("license").unwrap_or_default(),
        source: value("source").unwrap_or_default(),
        origin,
        level_scale,
        requires,
        source_kind: value("source-kind"),
        source_license: value("source-license"),
        source_hash,
        tool: value("tool"),
        extra: meta_extra,
    };
    let signature_model = signature.map(|(alg, _, keys)| WorkSignature {
        alg,
        keys: keys.0.into_iter().map(|kv| (kv.key, kv.value)).collect(),
    });
    let work = WorkDoc {
        format_version: 1,
        id,
        meta: meta_model,
        tempo,
        meter,
        key,
        tracks: track_models,
        arrangements: arrangement_models,
        extra_blocks,
        comments: comments.map,
        lyrics: layers,
        signature: signature_model,
        end: end_span.map(|_| WorkEnd { hash: file_hash }),
    };
    WorkReadResult {
        work: Some(work),
        source,
    }
}

fn read_tempo(v: &str) -> Option<u32> {
    in_range(parse_whole(v, 3), 20, 400)
}

fn read_level(v: &str) -> Option<u32> {
    in_range(parse_whole(v, 3), 1, 255)
}

fn read_status(v: &str) -> Option<SongStatus> {
    match v {
        "draft" => Some(SongStatus::Draft),
        "published" => Some(SongStatus::Published),
        _ => None,
    }
}

/// The value of `k` read by `read`; an issue `code` at the value when it does not read.
fn check<T>(
    keys: &KeyMap,
    k: &str,
    read: impl Fn(&str) -> Option<T>,
    code: SongIssueCode,
    hint: Option<&str>,
    io: &mut Issues<'_>,
) -> Option<T> {
    let kv = keys.get(k).filter(|kv| !kv.value.is_empty())?;
    let r = read(&kv.value);
    if r.is_none() {
        io.at(code, kv.value_span, SongIssueArgs::new(), hint);
    }
    r
}

/// The lyric lines of a bar, in canonical order; a line twice (layer and stanza) is reported.
fn read_lyrics(
    lines: &[(usize, String)],
    layers: &[String],
    issues: &mut Vec<SongIssue>,
) -> Option<Vec<LyricLine>> {
    if lines.is_empty() {
        return None;
    }
    let mut out: Vec<LyricLine> = Vec::new();
    for (line, text) in lines {
        let Some(read) = read_lyric_line(text, *line, layers, issues) else {
            continue;
        };
        if out
            .iter()
            .any(|x| x.layer == read.layer && x.stanza == read.stanza)
        {
            let at = indent_of(text);
            issues.push(issue_at(
                SongIssueCode::DuplicateLyricLine,
                span_of(*line, text, at, at + 1),
                SongIssueArgs::new(),
                None,
            ));
            continue;
        }
        out.push(read);
    }
    out.sort_by(|a, b| compare_lyric_lines(layers, a, b));
    Some(out)
}

/// Keys outside `known`: `x-…` are kept silently, others kept and warned.
fn extra_of(
    keys: &KeyMap,
    known: &[&str],
    code: SongIssueCode,
    io: &mut Issues<'_>,
) -> BTreeMap<String, String> {
    let mut extra = BTreeMap::new();
    for kv in &keys.0 {
        if known.contains(&kv.key.as_str()) {
            continue;
        }
        if !is_extension(&kv.key) {
            io.key(code, kv.key_span, &kv.key);
        }
        extra.insert(kv.key.clone(), kv.value.clone());
    }
    extra
}

/// The values of a list key: by blanks, or by commas with blanks around them; empty pieces dropped.
fn list_of(keys: &KeyMap, k: &str, commas: bool) -> Option<Vec<String>> {
    let v = keys.value(k).filter(|v| !v.is_empty())?;
    let pieces: Vec<&str> = if commas {
        v.split(',').map(|p| p.trim_matches([' ', '\t'])).collect()
    } else {
        split_blanks(v)
    };
    Some(
        pieces
            .into_iter()
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect(),
    )
}

/// A value (or a comma list) from a closed list or an `x-…` name.
fn closed(keys: &KeyMap, k: &str, list: &[&str], io: &mut Issues<'_>) -> Option<Vec<String>> {
    let values = list_of(keys, k, true)?;
    if let Some(kv) = keys.get(k) {
        for v in &values {
            if !list.contains(&v.as_str()) && !is_extension(v) {
                io.at(
                    SongIssueCode::BadListValue,
                    kv.value_span,
                    SongIssueArgs::new()
                        .with("key", k)
                        .with("value", v.as_str()),
                    None,
                );
            }
        }
    }
    Some(values)
}

/// `sha256-<64 hex>`; another algorithm is `unsupported-hash`.
fn hash_of(keys: &KeyMap, k: &str, io: &mut Issues<'_>) -> Option<String> {
    let kv = keys.get(k).filter(|kv| !kv.value.is_empty())?;
    let parsed = kv.value.split_once('-').filter(|(alg, digits)| {
        !alg.is_empty()
            && alg
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && !digits.is_empty()
            && digits
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    });
    let Some((alg, digits)) = parsed else {
        io.at(
            SongIssueCode::BadHash,
            kv.value_span,
            SongIssueArgs::new(),
            Some("sha256-…"),
        );
        return None;
    };
    if alg != "sha256" {
        io.at(
            SongIssueCode::UnsupportedHash,
            kv.value_span,
            SongIssueArgs::new().with("alg", alg),
            None,
        );
    } else if digits.len() != 64 {
        io.plain(SongIssueCode::BadHash, kv.value_span);
    }
    Some(kv.value.clone())
}

fn read_tuning(kv: Option<&KeyLine>, io: &mut Issues<'_>) -> Vec<Pitch> {
    let Some(kv) = kv.filter(|kv| !kv.value.is_empty()) else {
        return Vec::new();
    };
    let mut tuning: Vec<Pitch> = Vec::new();
    let mut bad = false;
    let b = kv.value.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if is_blank(b.get(k)) {
            k += 1;
            continue;
        }
        let s = k;
        while k < b.len() && !is_blank(b.get(k)) {
            k += 1;
        }
        let token = &kv.value[s..k];
        match parse_pitch(token) {
            Some(p) => tuning.push(p),
            None => {
                bad = true;
                let from = kv.value_at + s;
                io.at(
                    SongIssueCode::BadPitch,
                    span_of(kv.line, &kv.raw, from, from + token.len()),
                    SongIssueArgs::new(),
                    Some("E2"),
                );
            }
        }
    }
    let out_of_range = tuning.len() < 2 || tuning.len() > 12;
    if !bad && out_of_range {
        io.at(
            SongIssueCode::BadTuning,
            kv.value_span,
            SongIssueArgs::new().with("strings", tuning.len()),
            None,
        );
    }
    if bad || out_of_range {
        Vec::new()
    } else {
        tuning
    }
}

fn whole_key(
    keys: &KeyMap,
    k: &str,
    min: u32,
    max: u32,
    code: SongIssueCode,
    fallback: u32,
    io: &mut Issues<'_>,
) -> u32 {
    let Some(kv) = keys.get(k).filter(|kv| !kv.value.is_empty()) else {
        return fallback;
    };
    let v = in_range(parse_whole(&kv.value, 2), min, max);
    if v.is_none() {
        io.at(
            code,
            kv.value_span,
            SongIssueArgs::new().with("max", max),
            None,
        );
    }
    v.unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_captions() {
        assert_eq!(id_and_name("tab"), Some(("tab", None)));
        assert_eq!(
            id_and_name("tab \t\"Melody \\\"and\\\" bass\""),
            Some(("tab", Some(String::from("Melody \"and\" bass"))))
        );
        assert_eq!(id_and_name("tab \"\""), Some(("tab", Some(String::new()))));
        assert_eq!(id_and_name("tab\"x\""), None);
        assert_eq!(id_and_name("tab \"x\" y"), None);
        assert_eq!(id_and_name("tab \"x"), None);
        assert_eq!(id_and_name("tab \"a\\\u{2028}\""), None);
        assert_eq!(id_and_name("tab x"), None);
        assert_eq!(id_and_name(""), None);
    }

    #[test]
    fn language_tags() {
        for good in ["ru", "pt-br", "ru-Latn", "ru-fonipa", "sgn-x-1"] {
            assert!(is_bcp47(good), "{good}");
        }
        for bad in ["r", "russ", "ru-", "ru-abcdefghi", "1u", "ru--x"] {
            assert!(!is_bcp47(bad), "{bad}");
        }
    }
}
