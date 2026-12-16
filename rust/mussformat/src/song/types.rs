//! The song model [`SongDoc`] — an arrangement of a `muss` work as one song — and the work model
//! [`WorkDoc`] of the file.
//!
//! **Plain data, closed under its operations**: a fragment of a song is a `SongDoc` too. The model
//! carries no derived state: everything a bar needs is either written on it or follows from its PLACE
//! in the document (the positional rule): every section starts from the song's `meter` and `tempo`
//! and its own `strum` and `swing`; a bar's `meter`, `tempo`, `strum`, `swing` hold from that bar to
//! the end of its section, in written order.
//!
//! **Invariants** (the parser guarantees them; code that builds a document keeps them): strings are
//! trimmed, non-empty, without control characters; ids are slugs; notes of a beat are in family order
//! and distinct; effects are in the canonical order; chord marks are sorted by `at`, distinct and
//! inside the bar; durations are from [`allowed_durations`](crate::allowed_durations); optional
//! flags are `false` when absent; empty lists and maps mean absent. [`check_song`](crate::check_song)
//! holds the musical rules.
//!
//! With the `serde` feature the model serializes in the shape of the reference's JSON: camelCase
//! names, absent fields left out.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fretted::stroke::Direction;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::pitch::Pitch;
use crate::time::meter::Meter;
use crate::time::ticks::Ticks;

#[cfg(feature = "serde")]
fn is_false(b: &bool) -> bool {
    !*b
}

/// The major version of `muss` this core reads and prints (`muss 1`).
pub const SONG_FORMAT: u32 = 1;

/// Unknown keys and attributes, kept and printed back sorted.
pub type Extra = BTreeMap<String, String>;

/// How an arrangement is written: notes of its family, or a chord chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SongNotation {
    /// `notes`: the atoms of the track's family.
    #[default]
    Notes,
    /// `chart`: chord marks and a strum.
    Chart,
}

impl SongNotation {
    /// The word: `notes` or `chart`.
    pub const fn as_str(self) -> &'static str {
        match self {
            SongNotation::Notes => "notes",
            SongNotation::Chart => "chart",
        }
    }
}

/// Whether a song is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SongStatus {
    /// `draft`: hidden from the index.
    Draft,
    /// `published`.
    Published,
}

impl SongStatus {
    /// The word: `draft` or `published`.
    pub const fn as_str(self) -> &'static str {
        match self {
            SongStatus::Draft => "draft",
            SongStatus::Published => "published",
        }
    }
}

/// Who made an arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SongReview {
    /// `generated`.
    Generated,
    /// `reviewed`.
    Reviewed,
    /// `authored`.
    Authored,
}

impl SongReview {
    /// The word.
    pub const fn as_str(self) -> &'static str {
        match self {
            SongReview::Generated => "generated",
            SongReview::Reviewed => "reviewed",
            SongReview::Authored => "authored",
        }
    }
}

/// A difficulty level, 1…255, on the scale of the file (default 1…5).
pub type SongLevel = u32;

/// A song revision: `meta.id`, the arrangement (absent in a song-style reference `SONG@REV`) and the
/// `rev`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SongRef {
    /// The work's id.
    pub song: String,
    /// The arrangement (`SONG~ARR@REV`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arrangement: Option<String>,
    /// Lower-case hex, 1–64 digits.
    pub rev: String,
}

/// Where a section of a fragment came from: `origin=SONG~ARR@REV:SECTION#OCC/BAR[*PASS][+TICK]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SectionOrigin {
    /// The work's id.
    pub song: String,
    /// The arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arrangement: Option<String>,
    /// The revision.
    pub rev: String,
    /// The section id.
    pub section: String,
    /// Its occurrence in the source's form, from 1.
    pub occurrence: u32,
    /// The written bar the piece starts at, from 0.
    pub bar: u32,
    /// 2…99; absent means the first pass.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pass: Option<u32>,
    /// Ticks into the bar, 1…; reserved.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tick: Option<u32>,
}

impl SectionOrigin {
    /// The song revision the section came from.
    pub fn song_ref(&self) -> SongRef {
        SongRef {
            song: self.song.clone(),
            arrangement: self.arrangement.clone(),
            rev: self.rev.clone(),
        }
    }
}

/// Descriptive metadata of a song.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SongMeta {
    /// The title.
    pub title: String,
    /// The title in other languages, by BCP 47 tag in lower case.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub titles: BTreeMap<String, String>,
    /// The composer.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub composer: Option<String>,
    /// The artist.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub artist: Option<String>,
    /// The caption of the arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub name: Option<String>,
    /// Who made the arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub review: Option<SongReview>,
    /// The arranger.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arranger: Option<String>,
    /// SPDX id or `public-domain`.
    pub license: String,
    /// Where the work comes from.
    pub source: String,
    /// Absent means published.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub status: Option<SongStatus>,
    /// The level of the arrangement.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub level: Option<SongLevel>,
    /// The scale `level` is written in; absent — 1…5.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub level_scale: Option<u32>,
    /// The works a fragment was cut from.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub origin: Option<Vec<SongRef>>,
    /// Unknown keys.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
}

/// An instrument.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongTrack {
    /// Slug.
    pub id: String,
    /// The instrument family: `fretted`, `keyboard`, a reserved one or `x-<vendor>-<name>`.
    pub family: String,
    /// Voice labels (`rh lh`); empty — voices are not labelled.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub voices: Vec<String>,
    /// An instrument id of the content registry (`guitar-6-std`).
    pub instrument: String,
    /// `fretted`: physical order, index 0 is the bass string; else empty.
    pub tuning: Vec<Pitch>,
    /// Frets of the notes are counted from the capo.
    pub capo: u32,
    /// Frets on the neck.
    pub frets: u32,
    /// Unknown track keys.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
}

/// A technique of a note of the `fretted` family.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "camelCase")
)]
pub enum TabEffect {
    /// `h`: hammer-on / pull-off.
    Legato,
    /// `sl`.
    Slide,
    /// `b N` / `br N`.
    Bend {
        /// Semitones, 0.5…4 in halves.
        semitones: f64,
        /// `br`: bend and release.
        #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
        release: bool,
    },
    /// `v`.
    Vibrato,
    /// `nh`: natural harmonic.
    Harmonic,
    /// `pm`.
    PalmMute,
    /// `lr`.
    LetRing,
    /// Anything else, kept as written: `key n…`.
    Unknown {
        /// The text.
        text: String,
    },
}

/// The canonical order of the modelled effects (by name); unknown ones follow, sorted by text.
pub const TAB_EFFECT_ORDER: [&str; 7] = [
    "legato", "slide", "bend", "vibrato", "harmonic", "palmMute", "letRing",
];

impl TabEffect {
    /// The kind, as the reference names it (`palmMute`, `unknown`).
    pub const fn kind(&self) -> &'static str {
        match self {
            TabEffect::Legato => "legato",
            TabEffect::Slide => "slide",
            TabEffect::Bend { .. } => "bend",
            TabEffect::Vibrato => "vibrato",
            TabEffect::Harmonic => "harmonic",
            TabEffect::PalmMute => "palmMute",
            TabEffect::LetRing => "letRing",
            TabEffect::Unknown { .. } => "unknown",
        }
    }
}

/// A note of the `fretted` family: a position.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TabNote {
    /// Physical index, 0 = bass. The text writes tab labels (1 = the highest string).
    pub string: u32,
    /// From the capo. A dead note keeps its fret.
    pub fret: u32,
    /// `t`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub tie: bool,
    /// `x`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub dead: bool,
    /// `g`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub ghost: bool,
    /// `acc`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub accent: bool,
    /// `vel N`, 1–127.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub velocity: Option<u32>,
    /// Techniques in canonical order.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<TabEffect>,
}

/// A note on keys (`keyboard`): the sounding pitch as written and its techniques.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KeyNote {
    /// The pitch, spelled.
    pub pitch: Pitch,
    /// `t`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub tie: bool,
    /// `f N`: 1 (thumb) … 5.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub finger: Option<u32>,
    /// `st`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub staccato: bool,
    /// `g`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub ghost: bool,
    /// `acc`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub accent: bool,
    /// `vel N`, 1–127.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub velocity: Option<u32>,
    /// Unknown techniques, as written.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<String>,
}

/// A note of an opaque family: the atom and its techniques, as written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OpaqueNote {
    /// The atom.
    pub atom: String,
    /// Its techniques.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<String>,
}

/// A note of any family: what a family module reads.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum WorkNote {
    /// `fretted`.
    Tab(TabNote),
    /// `keyboard`.
    Key(KeyNote),
    /// A family without a module.
    Opaque(OpaqueNote),
}

impl WorkNote {
    /// Whether the note is tied to the previous one (`t`).
    pub fn tie(&self) -> bool {
        match self {
            WorkNote::Tab(n) => n.tie,
            WorkNote::Key(n) => n.tie,
            WorkNote::Opaque(_) => false,
        }
    }
}

/// A beat.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongBeat {
    /// The duration.
    pub dur: Ticks,
    /// Empty — a rest. In the family's order.
    pub notes: Vec<WorkNote>,
    /// Strummed chord (`bd`/`bu`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub brush: Option<Direction>,
    /// Pick stroke (`sd`/`su`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pick: Option<Direction>,
    /// Techniques of a beat of a family other than `fretted`, as written (`roll`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub effects: Vec<String>,
}

impl SongBeat {
    /// A beat of `dur` with `notes` and no techniques.
    pub fn new(dur: Ticks, notes: Vec<WorkNote>) -> SongBeat {
        SongBeat {
            dur,
            notes,
            brush: None,
            pick: None,
            effects: Vec::new(),
        }
    }
}

/// A chord symbol over the bar; `None` is `N.C.`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChordMark {
    /// Offset from the bar start.
    pub at: Ticks,
    /// The chord; `None` — no chord.
    pub chord: Option<Chord>,
}

/// Dynamics of a bar, softest first; an unmarked section plays `mf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Dynamic {
    /// `pp`.
    Pp,
    /// `p`.
    P,
    /// `mp`.
    Mp,
    /// `mf`.
    Mf,
    /// `f`.
    F,
    /// `ff`.
    Ff,
    /// `fff`.
    Fff,
}

/// Every dynamic, softest first.
pub const DYNAMICS: [Dynamic; 7] = [
    Dynamic::Pp,
    Dynamic::P,
    Dynamic::Mp,
    Dynamic::Mf,
    Dynamic::F,
    Dynamic::Ff,
    Dynamic::Fff,
];

impl Dynamic {
    /// The word: `mf`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Dynamic::Pp => "pp",
            Dynamic::P => "p",
            Dynamic::Mp => "mp",
            Dynamic::Mf => "mf",
            Dynamic::F => "f",
            Dynamic::Ff => "ff",
            Dynamic::Fff => "fff",
        }
    }
}

/// A hairpin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Hairpin {
    /// `cresc`.
    Cresc,
    /// `dim`.
    Dim,
    /// `none`: ends a hairpin.
    None,
}

/// Every hairpin word.
pub const HAIRPINS: [Hairpin; 3] = [Hairpin::Cresc, Hairpin::Dim, Hairpin::None];

impl Hairpin {
    /// The word: `cresc`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Hairpin::Cresc => "cresc",
            Hairpin::Dim => "dim",
            Hairpin::None => "none",
        }
    }
}

/// A change of key on a bar: a key, or `none` (no key from here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyChange {
    /// A key from this bar.
    Key(Key),
    /// `none`.
    None,
}

#[cfg(feature = "serde")]
impl serde::Serialize for KeyChange {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            KeyChange::Key(k) => k.serialize(s),
            KeyChange::None => s.serialize_str("none"),
        }
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for KeyChange {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<KeyChange, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Either {
            Key(Key),
            Word(String),
        }
        match Either::deserialize(d)? {
            Either::Key(k) => Ok(KeyChange::Key(k)),
            Either::Word(w) if w == "none" => Ok(KeyChange::None),
            Either::Word(_) => Err(<D::Error as serde::de::Error>::custom(
                "expected a key or `none`",
            )),
        }
    }
}

/// A bar.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SongBar {
    /// `|:`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub repeat_start: bool,
    /// Total passes through the repeat, 2…16.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub repeat_end: Option<u32>,
    /// Volta: the passes this bar is played on (ascending); empty — none.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub ending: Vec<u32>,
    /// From this bar to the end of the section.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub meter: Option<Meter>,
    /// Quarter notes per minute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tempo: Option<u32>,
    /// `notation: chart` — the right hand.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub strum: Option<String>,
    /// Swing share of the pendulum pair, 0.5 … 0.75.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub swing: Option<f64>,
    /// A change of key.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub key: Option<KeyChange>,
    /// The dynamic from this bar.
    #[cfg_attr(
        feature = "serde",
        serde(default, rename = "dyn", skip_serializing_if = "Option::is_none")
    )]
    pub dynamic: Option<Dynamic>,
    /// A hairpin from this bar to the next `dyn` of the section.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hairpin: Option<Hairpin>,
    /// Chord marks, sorted by `at`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub chords: Vec<ChordMark>,
    /// Notes bars: one to four voices; chart bars: none.
    pub voices: Vec<Vec<SongBeat>>,
    /// The voice labels, one per voice, when the track declares `voices`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub labels: Vec<String>,
    /// Unknown bar attributes.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
    /// The words under the bar, in canonical order.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub lyrics: Vec<LyricLine>,
}

/// Roles of sections; an unknown role is kept, warned.
pub const SECTION_ROLES: [&str; 16] = [
    "intro",
    "verse",
    "pre-chorus",
    "chorus",
    "post-chorus",
    "bridge",
    "interlude",
    "instrumental",
    "solo",
    "riff",
    "theme",
    "variation",
    "break",
    "tag",
    "coda",
    "outro",
];

/// A section.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongSection {
    /// Stable slug.
    pub id: String,
    /// The name.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub name: Option<String>,
    /// The role.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub role: Option<String>,
    /// Let every note ring.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub ring: bool,
    /// The strum the section starts with.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub strum: Option<String>,
    /// The swing the section starts with.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub swing: Option<f64>,
    /// Where it came from.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub origin: Option<SectionOrigin>,
    /// The bars.
    pub bars: Vec<SongBar>,
    /// Unknown attributes (`""` — a bare flag).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
}

/// The comments of one element: the lines before it, and the one at the end of its line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongComments {
    /// Comment lines before the element, each from its `#`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub before: Vec<String>,
    /// A trailing comment, from its `#`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub trailing: Option<String>,
}

/// An unknown block, kept verbatim, printed in the head.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SongExtraBlock {
    /// The block word.
    pub word: String,
    /// The rest of the header line, trimmed (may be empty).
    pub head: String,
    /// Its lines from their first non-blank, trailing blanks trimmed — a data line `>` is kept whole.
    pub lines: Vec<String>,
}

/// One arrangement as a song.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct SongDoc {
    /// Always [`SONG_FORMAT`].
    pub format_version: u32,
    /// The work's id.
    pub id: String,
    /// The arrangement of the work this song is.
    pub arrangement: String,
    /// Notes or a chart.
    pub notation: SongNotation,
    /// Metadata.
    pub meta: SongMeta,
    /// Quarter notes per minute at the start of every section.
    pub tempo: u32,
    /// The meter every section starts with.
    pub meter: Meter,
    /// The key.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub key: Option<Key>,
    /// One track.
    pub track: SongTrack,
    /// The sections.
    pub sections: Vec<SongSection>,
    /// Play order by section id.
    pub form: Vec<String>,
    /// Unknown blocks of the work.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub extra_blocks: Vec<SongExtraBlock>,
    /// The layers of words of the work.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub lyrics: Vec<LyricsLayer>,
}

/// Limits on untrusted input of a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongLimits {
    /// Code points in one line.
    pub line_length: usize,
    /// Voices in a bar.
    pub voices: usize,
    /// `:|xN`.
    pub repeat_passes: u32,
    /// Entries of `form`.
    pub form_entries: usize,
    /// Bars after unrolling repeats and the form.
    pub played_bars: usize,
}

/// Limits on untrusted input: beyond them the text is refused, not played.
pub const SONG_LIMITS: SongLimits = SongLimits {
    line_length: 2000,
    voices: 4,
    repeat_passes: 16,
    form_entries: 256,
    played_bars: 4000,
};

/// The metadata of the work: the file's `meta` block.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct WorkMeta {
    /// The title.
    pub title: String,
    /// The title in other languages.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub titles: BTreeMap<String, String>,
    /// The composer.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub composer: Option<String>,
    /// The artist.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub artist: Option<String>,
    /// SPDX id or `public-domain`.
    pub license: String,
    /// Where the work comes from.
    pub source: String,
    /// The works a fragment was cut from.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub origin: Option<Vec<SongRef>>,
    /// The top of the level scale (1…255); absent — 1…5.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub level_scale: Option<u32>,
    /// Features that change the meaning.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub requires: Option<Vec<String>>,
    /// `source-kind`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub source_kind: Option<String>,
    /// `source-license`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub source_license: Option<String>,
    /// `source-hash`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub source_hash: Option<String>,
    /// The program that wrote the file.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tool: Option<String>,
    /// Unknown keys.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
}

/// A layer of words: its language and its own rights.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LyricsLayer {
    /// The id.
    pub id: String,
    /// The caption.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub name: Option<String>,
    /// BCP 47.
    pub lang: String,
    /// The author.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub author: Option<String>,
    /// The layer above that this one translates.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub of: Option<String>,
    /// The license of the words.
    pub license: String,
    /// The source of the words.
    pub source: String,
    /// The status.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub status: Option<SongStatus>,
    /// Unknown keys.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
}

/// A line `"` under a bar: its layer, the sounding of the bar (absent — every one), the tokens.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LyricLine {
    /// The layer id.
    pub layer: String,
    /// 1…99.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub stanza: Option<u32>,
    /// The tokens as written.
    pub tokens: Vec<String>,
}

/// The last block: the file is whole; its hash, when written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WorkEnd {
    /// `sha256-…` of the head and the arrangement hashes.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hash: Option<String>,
}

/// One arrangement: a complete writing of the work for one track.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Arrangement {
    /// The id.
    pub id: String,
    /// The caption.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub name: Option<String>,
    /// The id of its `track` block.
    pub track: String,
    /// Notes or a chart.
    pub notation: SongNotation,
    /// The level.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub level: Option<SongLevel>,
    /// The arrangement whose skeleton this one repeats.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub follows: Option<String>,
    /// The key.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub key: Option<Key>,
    /// The tempo (only without `follows`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tempo: Option<u32>,
    /// The meter (only without `follows`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub meter: Option<Meter>,
    /// The arranger.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub arranger: Option<String>,
    /// Absent — published.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub status: Option<SongStatus>,
    /// Who made it.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub review: Option<SongReview>,
    /// `from`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub from: Option<String>,
    /// `ops`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub ops: Option<Vec<String>>,
    /// `computed`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub computed: Option<Vec<String>>,
    /// `absent`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub absent: Option<Vec<String>>,
    /// `sha256-…` of the canonical print of this block without the line itself.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hash: Option<String>,
    /// Unknown keys.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extra: Extra,
    /// Of a follower: only the written sections.
    pub sections: Vec<SongSection>,
    /// Present iff there is no `follows`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub form: Option<Vec<String>>,
}

/// The reserved signature block: kept, not verified by `muss 1`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WorkSignature {
    /// The algorithm word.
    pub alg: String,
    /// Its keys.
    pub keys: BTreeMap<String, String>,
}

/// Comments by the address of the element they belong to, in reading order: `meta`, `meta.title`,
/// `t0`, `a0/s1/b3`, `eof`… Equal as maps: the order of the addresses does not count (as for the
/// reference's object).
#[derive(Debug, Clone, Default)]
pub struct CommentMap(pub Vec<(String, SongComments)>);

impl PartialEq for CommentMap {
    fn eq(&self, other: &CommentMap) -> bool {
        self.0.len() == other.0.len() && self.0.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

impl Eq for CommentMap {}

impl CommentMap {
    /// The comments of `at`.
    pub fn get(&self, at: &str) -> Option<&SongComments> {
        self.0.iter().find(|(k, _)| k == at).map(|(_, c)| c)
    }

    /// Sets the comments of `at`, keeping its place when it has some already.
    pub fn set(&mut self, at: &str, comments: SongComments) {
        match self.0.iter_mut().find(|(k, _)| k == at) {
            Some(slot) => slot.1 = comments,
            None => self.0.push((String::from(at), comments)),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for CommentMap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for CommentMap {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<CommentMap, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = CommentMap;
            fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str("a map of comments")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<CommentMap, A::Error> {
                let mut out = Vec::new();
                while let Some((k, v)) = access.next_entry::<String, SongComments>()? {
                    out.push((k, v));
                }
                Ok(CommentMap(out))
            }
        }
        d.deserialize_map(Visit)
    }
}

/// The file: `meta`, tracks, arrangements.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct WorkDoc {
    /// Always [`SONG_FORMAT`].
    pub format_version: u32,
    /// Slug.
    pub id: String,
    /// The metadata.
    pub meta: WorkMeta,
    /// The default tempo of the arrangements.
    pub tempo: u32,
    /// The default meter of the arrangements.
    pub meter: Meter,
    /// The default key.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub key: Option<Key>,
    /// The tracks.
    pub tracks: Vec<SongTrack>,
    /// In file order: the order of display.
    pub arrangements: Vec<Arrangement>,
    /// Unknown blocks.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub extra_blocks: Vec<SongExtraBlock>,
    /// Comments by the address of their element. Not music: hashes and `rev` ignore them.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "CommentMap::is_empty")
    )]
    pub comments: CommentMap,
    /// The layers of words.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub lyrics: Vec<LyricsLayer>,
    /// The reserved signature block.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub signature: Option<WorkSignature>,
    /// The block `end`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub end: Option<WorkEnd>,
}

/// Limits of a `muss` file beyond those of a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkLimits {
    /// UTF-8 bytes of the text.
    pub bytes: usize,
    /// Arrangements.
    pub arrangements: usize,
    /// Tracks.
    pub tracks: usize,
    /// Layers of words.
    pub lyrics: usize,
}

/// Limits of a `muss` file beyond those of a song.
pub const WORK_LIMITS: WorkLimits = WorkLimits {
    bytes: 512 * 1024,
    arrangements: 16,
    tracks: 8,
    lyrics: 8,
};
