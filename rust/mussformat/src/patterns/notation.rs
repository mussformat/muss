//! The right-hand micro-notation: a bar is divided EQUALLY between its steps, as in the Tidal
//! mini-notation, so durations are never written — `D-DU-UDU` is eight eighths in 4/4, `>DDDD` four
//! quarters.
//!
//! ```text
//! pattern = bar { "|" bar }
//! bar     = step { step }
//! step    = [ ">" ] ( atom | group )            ">" — accent
//! group   = "[" layer { "," layer } "]"         "," — layers sound together; a layer divides the step
//! layer   = step { step }
//! atom    = strum [ ":" n ] | "x" [ ":" n ] | pick | "-" | "."
//! strum   = "D" | "U" | "d" | "u"               lower case — ghost strokes
//! pick    = "p" [ "'" ] | "i" | "m" | "a" | n   p' — alternate bass; a = 1 (highest), m = 2, i = 3
//! n       = "1" … "9"                           blanks (SPACE, TAB) are insignificant
//! ```
//!
//! `x` is a muted hit, its direction from the pendulum; `-` is a miss (the hand passes the strings)
//! in a bar with strums, a rest in a picking bar; `.` damps the strings. Errors are data: a code, the
//! offset and length in the input (in code points), a hint — words are the app's job.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use super::pendulum::{HandStroke, aligned_unit, hand_direction, pendulum_unit};
use crate::fretted::stroke::{Direction, StringTarget, Stroke};
use crate::js;
use crate::music::music::Music;
use crate::time::meter::Meter;
use crate::time::ticks::{Ticks, WHOLE};

/// One symbol of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "lowercase")
)]
pub enum Atom {
    /// `D U d u`, maybe with `:n`.
    Strum {
        /// The direction.
        dir: Direction,
        /// Lower case: a ghost stroke.
        ghost: bool,
        /// `:n`, if written.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        strings: Option<u8>,
    },
    /// `x`, maybe with `:n`.
    Mute {
        /// `:n`, if written.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        strings: Option<u8>,
    },
    /// `p p' a m i 1…9`.
    Pick {
        /// Which string.
        target: StringTarget,
    },
    /// `-`.
    Gap,
    /// `.`.
    Damp,
}

/// What a step holds: an atom or a group of layers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum StepBody {
    /// One symbol.
    Atom(Atom),
    /// `[…,…]`: layers that sound together, each dividing the step.
    Group {
        /// The layers.
        layers: Vec<Vec<Step>>,
    },
}

/// A step of the syntax tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    /// `>` before it.
    pub accent: bool,
    /// The atom or group.
    pub body: StepBody,
    /// Where the step starts in the input, in code points.
    pub offset: usize,
    /// Its length in the input, in code points.
    pub length: usize,
}

/// The grid of one bar: where it starts, its steps, and the pendulum unit (none — a picking bar or
/// against it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BarGrid {
    /// The tick the bar starts at.
    pub start: Ticks,
    /// Its top-level steps.
    pub steps: usize,
    /// The ticks of a top-level step.
    pub cell: Ticks,
    /// The pendulum unit, if the hand swings regularly.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pendulum: Option<Ticks>,
}

/// A warning, not an error: the pattern reads, but the hand would have to break its swing
/// (`against-pendulum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PatternIssue {
    /// Where the stroke is, in code points.
    pub offset: usize,
    /// Its length.
    pub length: usize,
    /// Where the hand goes there.
    pub expected: Direction,
}

/// A parsed pattern.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pattern {
    /// The bars as written.
    pub syntax: Vec<Vec<Step>>,
    /// The strokes as music.
    pub music: Music<Stroke>,
    /// The meter of every bar.
    pub meter: Meter,
    /// The grid of each bar.
    pub bars: Vec<BarGrid>,
    /// Strokes against the pendulum.
    pub issues: Vec<PatternIssue>,
    /// The length of all the bars.
    pub ticks: Ticks,
}

/// Why a pattern does not read: the `reason` of `bad-strum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum PatternErrorCode {
    /// `empty`.
    Empty,
    /// `unknown-symbol`.
    UnknownSymbol,
    /// `unclosed-group`.
    UnclosedGroup,
    /// `stray-close`.
    StrayClose,
    /// `empty-group`.
    EmptyGroup,
    /// `empty-bar`.
    EmptyBar,
    /// `dangling-accent`.
    DanglingAccent,
    /// `bad-count`: `:n` must be one digit 1–9.
    BadCount,
    /// `uneven-bar`: the bar's ticks do not divide by its steps.
    UnevenBar,
    /// `uneven-group`: a step's ticks do not divide by a layer's steps.
    UnevenGroup,
    /// `bar-in-group`.
    BarInGroup,
    /// `bad-meter`.
    BadMeter,
}

impl PatternErrorCode {
    /// The code as the format writes it: `uneven-bar`.
    pub const fn as_str(self) -> &'static str {
        match self {
            PatternErrorCode::Empty => "empty",
            PatternErrorCode::UnknownSymbol => "unknown-symbol",
            PatternErrorCode::UnclosedGroup => "unclosed-group",
            PatternErrorCode::StrayClose => "stray-close",
            PatternErrorCode::EmptyGroup => "empty-group",
            PatternErrorCode::EmptyBar => "empty-bar",
            PatternErrorCode::DanglingAccent => "dangling-accent",
            PatternErrorCode::BadCount => "bad-count",
            PatternErrorCode::UnevenBar => "uneven-bar",
            PatternErrorCode::UnevenGroup => "uneven-group",
            PatternErrorCode::BarInGroup => "bar-in-group",
            PatternErrorCode::BadMeter => "bad-meter",
        }
    }
}

impl fmt::Display for PatternErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A pattern failure as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PatternError {
    /// What went wrong.
    pub code: PatternErrorCode,
    /// Where, in code points (0-based).
    pub offset: usize,
    /// How long, in code points.
    pub length: usize,
    /// A symbol that would have read (`V` → `D`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub hint: Option<char>,
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}", self.code, self.offset)
    }
}

/// The result of [`parse_pattern`].
pub type PatternResult = Result<Pattern, PatternError>;

/// Loudness by symbol; an accent adds `accent` up to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Velocities {
    /// `D U`.
    pub strum: f64,
    /// `d u`.
    pub ghost: f64,
    /// `x`.
    pub mute: f64,
    /// `p p'`.
    pub bass: f64,
    /// `a m i 1…9`.
    pub treble: f64,
    /// Added by `>`.
    pub accent: f64,
}

/// The numbers of the strum patterns.
pub const VELOCITY: Velocities = Velocities {
    strum: 0.8,
    ghost: 0.45,
    mute: 0.7,
    bass: 0.9,
    treble: 0.7,
    accent: 0.2,
};

/// Frequent slips and what was probably meant.
fn hint(c: char) -> Option<char> {
    Some(match c {
        'V' | 'v' | '↓' => 'D',
        '↑' | '^' => 'U',
        'X' => 'x',
        'P' | 'T' => 'p',
        'I' => 'i',
        'M' => 'm',
        'A' => 'a',
        '~' | '_' | '0' => '-',
        _ => return None,
    })
}

fn fail(code: PatternErrorCode, offset: usize, length: usize) -> PatternError {
    PatternError {
        code,
        offset,
        length,
        hint: None,
    }
}

/// Reads a pattern in a meter (the reference defaults to 4/4: pass [`COMMON_TIME`](crate::time::meter::COMMON_TIME)).
pub fn parse_pattern(text: &str, meter: Meter) -> PatternResult {
    if meter.num < 1 || meter.den < 1 {
        return Err(fail(PatternErrorCode::BadMeter, 0, 0));
    }
    let whole = u64::from(meter.num) * WHOLE as u64;
    if whole % u64::from(meter.den) != 0 {
        return Err(fail(PatternErrorCode::BadMeter, 0, 0));
    }
    // At most 2^32 · 3840: fits.
    let bar_ticks = (whole / u64::from(meter.den)) as Ticks;
    if text.chars().all(|c| c == ' ' || c == '\t') {
        return Err(fail(PatternErrorCode::Empty, 0, 0));
    }
    let chars: Vec<char> = text.chars().collect();
    let syntax = Parser {
        text: &chars,
        at: 0,
    }
    .pattern()?;
    build(syntax, meter, bar_ticks)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Bar,
    Group,
}

struct Parser<'t> {
    text: &'t [char],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn pattern(&mut self) -> Result<Vec<Vec<Step>>, PatternError> {
        let mut bars = Vec::new();
        loop {
            self.skip();
            let start = self.at;
            let bar = self.steps(Context::Bar)?;
            if bar.is_empty() {
                return Err(fail(PatternErrorCode::EmptyBar, start, 1));
            }
            bars.push(bar);
            self.skip();
            if self.at >= self.text.len() {
                return Ok(bars);
            }
            // `steps` stops at a bar line only here.
            self.at += 1;
        }
    }

    fn skip(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.at += 1;
        }
    }

    fn steps(&mut self, context: Context) -> Result<Vec<Step>, PatternError> {
        let mut steps = Vec::new();
        loop {
            self.skip();
            match self.peek() {
                None | Some('|') => return Ok(steps),
                Some(c @ (']' | ',')) => {
                    if context == Context::Group {
                        return Ok(steps);
                    }
                    let code = if c == ']' {
                        PatternErrorCode::StrayClose
                    } else {
                        PatternErrorCode::UnknownSymbol
                    };
                    return Err(fail(code, self.at, 1));
                }
                Some(_) => steps.push(self.step()?),
            }
        }
    }

    fn step(&mut self) -> Result<Step, PatternError> {
        let offset = self.at;
        let mut accent = false;
        if self.peek() == Some('>') {
            accent = true;
            self.at += 1;
            self.skip();
            if matches!(self.peek(), None | Some('|' | ']' | ',' | '>')) {
                return Err(fail(PatternErrorCode::DanglingAccent, offset, 1));
            }
        }
        let body = if self.peek() == Some('[') {
            self.group()?
        } else {
            StepBody::Atom(self.atom()?)
        };
        Ok(Step {
            accent,
            body,
            offset,
            length: self.at - offset,
        })
    }

    fn group(&mut self) -> Result<StepBody, PatternError> {
        let open = self.at;
        self.at += 1;
        let mut layers = Vec::new();
        loop {
            let layer = self.steps(Context::Group)?;
            let Some(c) = self.peek() else {
                return Err(fail(PatternErrorCode::UnclosedGroup, open, 1));
            };
            if c == '|' {
                return Err(fail(PatternErrorCode::BarInGroup, self.at, 1));
            }
            if layer.is_empty() {
                return Err(fail(PatternErrorCode::EmptyGroup, open, self.at - open + 1));
            }
            layers.push(layer);
            self.at += 1;
            if c == ']' {
                return Ok(StepBody::Group { layers });
            }
        }
    }

    fn atom(&mut self) -> Result<Atom, PatternError> {
        let at = self.at;
        // `step` is only called on a symbol.
        let c = self.peek().unwrap_or(' ');
        self.at += 1;
        Ok(match c {
            'D' | 'U' | 'd' | 'u' => Atom::Strum {
                dir: if c == 'D' || c == 'd' {
                    Direction::Down
                } else {
                    Direction::Up
                },
                ghost: c == 'd' || c == 'u',
                strings: self.count()?,
            },
            'x' => Atom::Mute {
                strings: self.count()?,
            },
            'p' => {
                if self.peek() == Some('\'') {
                    self.at += 1;
                    Atom::Pick {
                        target: StringTarget::AltBass,
                    }
                } else {
                    Atom::Pick {
                        target: StringTarget::Bass,
                    }
                }
            }
            'a' | 'm' | 'i' => Atom::Pick {
                target: StringTarget::Treble {
                    rank: match c {
                        'a' => 1,
                        'm' => 2,
                        _ => 3,
                    },
                },
            },
            '-' => Atom::Gap,
            '.' => Atom::Damp,
            '1'..='9' => Atom::Pick {
                target: StringTarget::Treble {
                    rank: c as u8 - b'0',
                },
            },
            _ => {
                return Err(PatternError {
                    code: PatternErrorCode::UnknownSymbol,
                    offset: at,
                    length: 1,
                    hint: hint(c),
                });
            }
        })
    }

    /// `:n` after a strum or `x`: how many of the thinnest strings, 1–9.
    fn count(&mut self) -> Result<Option<u8>, PatternError> {
        let back = self.at;
        self.skip();
        if self.peek() != Some(':') {
            self.at = back;
            return Ok(None);
        }
        let colon = self.at;
        self.at += 1;
        self.skip();
        let digit = match self.peek() {
            Some(d @ '1'..='9') => d,
            _ => {
                return Err(fail(PatternErrorCode::BadCount, colon, self.at - colon + 1));
            }
        };
        // One digit: `D:12` is not a strum on 1 string and a pick on rank 2.
        if matches!(self.text.get(self.at + 1), Some('0'..='9')) {
            return Err(fail(PatternErrorCode::BadCount, colon, self.at - colon + 2));
        }
        self.at += 1;
        Ok(Some(digit as u8 - b'0'))
    }
}

/// One placed atom: its tick in the bar, its length and where it came from.
struct Placed {
    atom: Atom,
    tick: Ticks,
    offset: usize,
    length: usize,
}

/// Lays the steps over `span` from `from`; `group` is the step being divided (none — the bar).
fn place(
    steps: &[Step],
    from: Ticks,
    span: Ticks,
    out: &mut Vec<Placed>,
    group: Option<&Step>,
) -> Result<(), PatternError> {
    let count = steps.len() as Ticks;
    if count == 0 || span % count != 0 {
        return Err(match group {
            Some(step) => fail(PatternErrorCode::UnevenGroup, step.offset, step.length),
            None => {
                let (first, last) = (steps.first(), steps.last());
                let offset = first.map_or(0, |s| s.offset);
                let end = last.map_or(0, |s| s.offset + s.length);
                fail(PatternErrorCode::UnevenBar, offset, end - offset)
            }
        });
    }
    let cell = span / count;
    for (k, step) in steps.iter().enumerate() {
        let tick = from + k as Ticks * cell;
        match &step.body {
            StepBody::Group { layers } => {
                for layer in layers {
                    place(layer, tick, cell, out, Some(step))?;
                }
            }
            StepBody::Atom(atom) => out.push(Placed {
                atom: *atom,
                tick,
                offset: step.offset,
                length: step.length,
            }),
        }
    }
    Ok(())
}

fn build(syntax: Vec<Vec<Step>>, meter: Meter, bar_ticks: Ticks) -> PatternResult {
    let mut bars = Vec::new();
    let mut issues = Vec::new();
    let mut music = Vec::new();
    for (b, steps) in syntax.iter().enumerate() {
        let start = b as Ticks * bar_ticks;
        let mut placed = Vec::new();
        place(steps, 0, bar_ticks, &mut placed, None)?;
        let hand: Vec<&Placed> = placed
            .iter()
            .filter(|p| matches!(p.atom, Atom::Strum { .. } | Atom::Mute { .. }))
            .collect();
        let strokes: Vec<HandStroke> = hand
            .iter()
            .map(|p| HandStroke {
                tick: p.tick,
                dir: match p.atom {
                    Atom::Strum { dir, .. } => Some(dir),
                    _ => None,
                },
            })
            .collect();
        let pendulum = if hand.is_empty() {
            None
        } else {
            pendulum_unit(&strokes)
        };
        let cell = bar_ticks / steps.len() as Ticks;
        // Without a pendulum the hand still has a grid: muted hits and misses follow it.
        let unit = pendulum
            .or_else(|| aligned_unit(&strokes.iter().map(|s| s.tick).collect::<Vec<_>>()))
            .unwrap_or(cell);
        if !hand.is_empty() && pendulum.is_none() {
            for p in &hand {
                let Atom::Strum { dir, .. } = p.atom else {
                    continue;
                };
                if p.tick % unit != 0 {
                    continue;
                }
                let expected = hand_direction(p.tick, unit);
                if expected != dir {
                    issues.push(PatternIssue {
                        offset: p.offset,
                        length: p.length,
                        expected,
                    });
                }
            }
        }
        bars.push(BarGrid {
            start,
            steps: steps.len(),
            cell,
            pendulum,
        });
        let swings = !hand.is_empty();
        music.push(bar_music(
            steps,
            bar_ticks,
            0,
            &|tick| swings.then(|| hand_direction(tick, unit)),
            false,
        ));
    }
    let ticks = syntax.len() as Ticks * bar_ticks;
    let music = if music.len() == 1 {
        music.pop().unwrap_or(Music::Seq { parts: Vec::new() })
    } else {
        Music::Seq { parts: music }
    };
    Ok(Pattern {
        syntax,
        music,
        meter,
        bars,
        issues,
        ticks,
    })
}

/// The steps of a span as `Music`: `seq` of steps, a group is `par` of its layers. Plain loops keep
/// the frames small: nesting is bounded only by the length of a line.
fn bar_music(
    steps: &[Step],
    span: Ticks,
    from: Ticks,
    hand: &dyn Fn(Ticks) -> Option<Direction>,
    accented: bool,
) -> Music<Stroke> {
    let cell = span / steps.len() as Ticks;
    let mut parts: Vec<Music<Stroke>> = Vec::with_capacity(steps.len());
    let mut tick = from;
    for step in steps {
        let accent = accented || step.accent;
        parts.push(match &step.body {
            StepBody::Group { layers } => {
                let mut voices: Vec<Music<Stroke>> = Vec::with_capacity(layers.len());
                for layer in layers {
                    voices.push(bar_music(layer, cell, tick, hand, accent));
                }
                single_or(voices, |parts| Music::Par { parts })
            }
            StepBody::Atom(atom) => match stroke_of(atom, accent, hand(tick)) {
                Some(value) => Music::Note { dur: cell, value },
                None => Music::Rest { dur: cell },
            },
        });
        tick += cell;
    }
    single_or(parts, |parts| Music::Seq { parts })
}

/// The only part, or the parts combined.
fn single_or(
    mut parts: Vec<Music<Stroke>>,
    combine: fn(Vec<Music<Stroke>>) -> Music<Stroke>,
) -> Music<Stroke> {
    if parts.len() == 1 {
        parts.swap_remove(0)
    } else {
        combine(parts)
    }
}

/// `Math.min(1, Math.round((velocity + accent) * 100) / 100)` for an accented stroke.
fn loud(velocity: f64, accent: bool) -> f64 {
    if accent {
        let rounded = js::round((velocity + VELOCITY.accent) * 100.0) / 100.0;
        if rounded < 1.0 { rounded } else { 1.0 }
    } else {
        velocity
    }
}

fn stroke_of(atom: &Atom, accent: bool, hand: Option<Direction>) -> Option<Stroke> {
    Some(match *atom {
        Atom::Strum {
            dir,
            ghost,
            strings,
        } => Stroke::Strum {
            dir,
            velocity: loud(
                if ghost {
                    VELOCITY.ghost
                } else {
                    VELOCITY.strum
                },
                accent,
            ),
            strings,
        },
        Atom::Mute { strings } => Stroke::Mute {
            dir: hand.unwrap_or(Direction::Down),
            velocity: loud(VELOCITY.mute, accent),
            strings,
        },
        Atom::Pick { target } => Stroke::Pluck {
            target,
            velocity: loud(
                if matches!(target, StringTarget::Treble { .. }) {
                    VELOCITY.treble
                } else {
                    VELOCITY.bass
                },
                accent,
            ),
        },
        Atom::Damp => Stroke::Damp,
        // A miss where the hand swings; a rest in a picking bar.
        Atom::Gap => Stroke::Miss { dir: hand? },
    })
}

/// The canonical text: no whitespace, `a m i` for ranks 1–3, `:n` only where written.
pub fn print_pattern(pattern: &Pattern) -> String {
    let mut out = String::new();
    for (b, bar) in pattern.syntax.iter().enumerate() {
        if b > 0 {
            out.push('|');
        }
        for step in bar {
            print_step(step, &mut out);
        }
    }
    out
}

fn print_step(step: &Step, out: &mut String) {
    if step.accent {
        out.push('>');
    }
    match &step.body {
        StepBody::Group { layers } => {
            out.push('[');
            for (k, layer) in layers.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                for inner in layer {
                    print_step(inner, out);
                }
            }
            out.push(']');
        }
        StepBody::Atom(atom) => print_atom(atom, out),
    }
}

fn print_atom(atom: &Atom, out: &mut String) {
    let count = |out: &mut String, strings: Option<u8>| {
        if let Some(n) = strings {
            out.push(':');
            push_number(out, n);
        }
    };
    match *atom {
        Atom::Strum {
            dir,
            ghost,
            strings,
        } => {
            out.push(match (dir, ghost) {
                (Direction::Down, false) => 'D',
                (Direction::Down, true) => 'd',
                (Direction::Up, false) => 'U',
                (Direction::Up, true) => 'u',
            });
            count(out, strings);
        }
        Atom::Mute { strings } => {
            out.push('x');
            count(out, strings);
        }
        Atom::Gap => out.push('-'),
        Atom::Damp => out.push('.'),
        Atom::Pick { target } => match target {
            StringTarget::Bass => out.push('p'),
            StringTarget::AltBass => out.push_str("p'"),
            StringTarget::Treble { rank: 1 } => out.push('a'),
            StringTarget::Treble { rank: 2 } => out.push('m'),
            StringTarget::Treble { rank: 3 } => out.push('i'),
            StringTarget::Treble { rank } => push_number(out, rank),
        },
    }
}

fn push_number(out: &mut String, n: u8) {
    use core::fmt::Write;
    // Writing to a String cannot fail.
    let _ = write!(out, "{n}");
}
