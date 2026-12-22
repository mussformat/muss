//! A song played into a Standard MIDI File: the notes in ticks of the crate, the repeats unrolled
//! by the timeline. The mapping is the specification's, section "MIDI (outside the format)".

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use super::smf::{Event, EventKind, Smf, Track, meta};
use crate::fretted::stroke::{Direction, StringTarget, Stroke};
use crate::js;
use crate::music::music::Music;
use crate::music::perform::{MusicEvent, PerformError, PerformOptions, perform};
use crate::patterns::notation::VELOCITY;
use crate::song::families::fretted_music::{chart_music, tab_music};
use crate::song::families::fretted_pitch::pitch_of;
use crate::song::families::keyboard_music::keyboard_music;
use crate::song::timeline::{SongTimeline, TimelineError, played_bar_at, song_timeline};
use crate::song::types::{Dynamic, SongDoc, SongNotation, SongTrack, TabNote};
use crate::theory::chord::{Chord, chord_tones};
use crate::theory::key::{Key, Mode, key_signature};
use crate::theory::pitch::{chroma, midi};
use crate::time::meter::Meter;
use crate::time::ticks::{PPQ, Ticks};

/// How long a muted hit or a dead note sounds at most: a thirty-second note.
const SHORT: Ticks = PPQ / 8;

/// The release velocity of every note-off written.
const RELEASE: u8 = 64;

/// Options of [`song_to_smf`] and [`songs_to_smf`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MidiExportOptions {
    /// The channel of the (first) song, 0…15; default 0. Further songs of [`songs_to_smf`] take the
    /// next channels, skipping 9 (the General MIDI drums).
    pub channel: u8,
    /// The program of every song; `None` (default) — [`default_program`] of each song's track.
    pub program: Option<u8>,
}

/// The General MIDI program (from 0) of a track: `fretted` — 25 (steel-string guitar), 24 (nylon)
/// when the instrument id names `nylon` or `classical`, 33 (electric bass) when it names `bass`;
/// `keyboard` — 0 (acoustic grand piano); any other family — none (no notes are exported for it).
pub fn default_program(track: &SongTrack) -> Option<u8> {
    let names = |w: &str| track.instrument.contains(w);
    exported(track).map(|family| match family {
        Exported::Fretted if names("bass") => 33,
        Exported::Fretted if names("nylon") || names("classical") => 24,
        Exported::Fretted => 25,
        Exported::Keyboard => 0,
    })
}

/// The families whose notes are exported.
#[derive(Clone, Copy)]
enum Exported {
    Fretted,
    Keyboard,
}

/// The one place that knows them: [`exports_to_midi`] answers by it and the export plays by it.
fn exported(track: &SongTrack) -> Option<Exported> {
    match track.family.as_str() {
        "fretted" => Some(Exported::Fretted),
        "keyboard" => Some(Exported::Keyboard),
        _ => None,
    }
}

/// Whether the notes of a track are exported: false — [`song_to_smf`] gives the conductor and a note
/// track without notes (a family without a module, such as `percussion`).
pub fn exports_to_midi(track: &SongTrack) -> bool {
    exported(track).is_some()
}

/// Why a song does not export.
#[derive(Debug, Clone, PartialEq)]
pub enum MidiExportError {
    /// The song has no timeline: it does not pass [`check_song`](crate::check_song).
    Timeline(TimelineError),
    /// [`songs_to_smf`] was given no song.
    NoSong,
    /// More songs than channels: [`songs_to_smf`] gives each song a channel of its own, skipping 9
    /// unless it is the first; at most 15 songs (16 from channel 9).
    TooManySongs(usize),
    /// The notes in ticks did not perform (a tree the reader never makes).
    Perform(PerformError),
}

impl fmt::Display for MidiExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MidiExportError::Timeline(e) => write!(f, "no timeline: {e}"),
            MidiExportError::NoSong => f.write_str("no song to export"),
            MidiExportError::TooManySongs(n) => {
                write!(f, "{n} songs: more than the channels of a file")
            }
            MidiExportError::Perform(e) => write!(f, "the notes do not perform: {e}"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for MidiExportError {}

/// A song as a format 1 file of two tracks: the conductor and the notes ([`songs_to_smf`]).
pub fn song_to_smf(doc: &SongDoc, options: &MidiExportOptions) -> Result<Smf, MidiExportError> {
    songs_to_smf(&[doc], options)
}

/// Songs that sound together (arrangements with the same skeleton: a part each) as a format 1
/// file, division [`PPQ`] (960):
///
/// - track 0, the conductor, from the first song: its title (track name), a time signature
///   wherever the meter of the played bars changes, a key signature wherever the key changes, a
///   tempo wherever the tempo changes, a marker (the section's name, else its id) at every entry of
///   the form;
/// - one track per song, on its channel: the arrangement's name (else its id) as track name, a
///   program change, then the notes in play order (repeats and voltas unrolled), ties merged.
///
/// A program change only on a track that exports notes: a family without a module (drums, a flute)
/// gets neither. Every track ends with the longest song. Arrangements of different levels are alternatives, not
/// parts: export one with [`song_to_smf`].
pub fn songs_to_smf(
    songs: &[&SongDoc],
    options: &MidiExportOptions,
) -> Result<Smf, MidiExportError> {
    let first = *songs.first().ok_or(MidiExportError::NoSong)?;
    let timelines = songs
        .iter()
        .map(|d| song_timeline(d))
        .collect::<Result<Vec<SongTimeline>, TimelineError>>()
        .map_err(MidiExportError::Timeline)?;
    let end = timelines.iter().map(|t| tick(t.ticks)).max().unwrap_or(0);
    let mut tracks = vec![conductor(first, &timelines[0], end)];
    let mut channel = options.channel & 0x0F;
    let mut used: Vec<u8> = Vec::new();
    for (doc, t) in songs.iter().zip(&timelines) {
        if used.contains(&channel) {
            return Err(MidiExportError::TooManySongs(songs.len()));
        }
        used.push(channel);
        let program = options.program.or_else(|| default_program(&doc.track));
        tracks.push(part(doc, t, channel, program, end)?);
        channel = (channel + 1) % 16;
        if channel == 9 {
            channel = 10;
        }
    }
    Ok(Smf {
        format: 1,
        // PPQ is 960.
        division: PPQ as u16,
        tracks,
    })
}

fn tick(t: Ticks) -> u64 {
    u64::try_from(t).unwrap_or(0)
}

/// Events with a sort class: at one tick a lower class comes first; then the order of making.
struct Pending {
    tick: u64,
    class: u8,
    key: u8,
    kind: EventKind,
}

fn finish(mut pending: Vec<Pending>, end: u64) -> Track {
    pending.sort_by_key(|p| (p.tick, p.class, p.key));
    let last = pending.last().map_or(0, |p| p.tick);
    Track {
        events: pending
            .into_iter()
            .map(|p| Event {
                tick: p.tick,
                kind: p.kind,
            })
            .collect(),
        end: end.max(last),
    }
}

fn text(tick: u64, class: u8, kind: u8, s: &str) -> Pending {
    Pending {
        tick,
        class,
        key: 0,
        kind: EventKind::Text {
            meta: kind,
            text: s.as_bytes().to_vec(),
        },
    }
}

fn time_signature(m: Meter) -> EventKind {
    // A song's meter is 1…64 over 1, 2, 4, 8, 16 or 32.
    let den = m.den.max(1);
    EventKind::TimeSignature {
        numerator: u8::try_from(m.num).unwrap_or(u8::MAX),
        denominator_power: u8::try_from(den.trailing_zeros()).unwrap_or(0),
        clocks_per_click: u8::try_from((96 / den).max(1)).unwrap_or(24),
        thirty_seconds_per_quarter: 8,
    }
}

/// A key signature of −7…7 accidentals; `None` for a key beyond (`G# major`).
fn key_pair(k: Key) -> Option<(i8, bool)> {
    let sharps = i8::try_from(key_signature(k))
        .ok()
        .filter(|s| (-7..=7).contains(s))?;
    Some((sharps, k.mode == Mode::Minor))
}

fn tempo(bpm: f64) -> EventKind {
    // A song's tempo is a whole number of quarters a minute.
    let bpm = (bpm as u64).max(1);
    EventKind::Tempo {
        micros_per_quarter: u32::try_from(((60_000_000 + bpm / 2) / bpm).clamp(1, 0xFF_FFFF))
            .unwrap_or(0xFF_FFFF),
    }
}

fn conductor(doc: &SongDoc, t: &SongTimeline, end: u64) -> Track {
    let mut out = vec![text(0, 0, meta::TRACK_NAME, &doc.meta.title)];
    let mut meter: Option<Meter> = None;
    let mut key: Option<(i8, bool)> = None;
    for b in &t.bars {
        let at = tick(b.start);
        if meter != Some(b.meter) {
            meter = Some(b.meter);
            out.push(Pending {
                tick: at,
                class: 1,
                key: 0,
                kind: time_signature(b.meter),
            });
        }
        // `key: none` after a key is C major again; a key beyond 7 accidentals is not written.
        let want = match b.key {
            Some(k) => key_pair(k),
            None => key.map(|_| (0, false)),
        };
        if let Some(w) = want.filter(|w| key != Some(*w)) {
            key = Some(w);
            out.push(Pending {
                tick: at,
                class: 2,
                key: 0,
                kind: EventKind::KeySignature {
                    sharps: w.0,
                    minor: w.1,
                },
            });
        }
    }
    if t.bars.is_empty() {
        out.push(Pending {
            tick: 0,
            class: 1,
            key: 0,
            kind: time_signature(doc.meter),
        });
    }
    for p in &t.tempo {
        out.push(Pending {
            tick: tick(js::floor(p.tick.max(0) as f64) as Ticks),
            class: 3,
            key: 0,
            kind: tempo(p.bpm),
        });
    }
    for s in &t.sections {
        let name = doc
            .sections
            .get(s.section)
            .and_then(|x| x.name.as_deref())
            .unwrap_or(&s.section_id);
        out.push(text(tick(s.start), 4, meta::MARKER, name));
    }
    finish(out, end)
}

/// A note to write: `[start, end)` in performance ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sound {
    start: Ticks,
    end: Ticks,
    key: u8,
    velocity: u8,
}

fn part(
    doc: &SongDoc,
    t: &SongTimeline,
    channel: u8,
    program: Option<u8>,
    end: u64,
) -> Result<Track, MidiExportError> {
    let name = doc.meta.name.as_deref().unwrap_or(&doc.arrangement);
    let mut out = vec![text(0, 0, meta::TRACK_NAME, name)];
    let sounds = match (doc.notation, exported(&doc.track)) {
        (_, None) => None,
        (SongNotation::Notes, Some(Exported::Fretted)) => Some(tab_sounds(doc, t)?),
        (SongNotation::Notes, Some(Exported::Keyboard)) => Some(key_sounds(doc, t)?),
        (SongNotation::Chart, Some(_)) => Some(chart_sounds(doc, t)?),
    };
    if let Some(program) = program.filter(|_| sounds.is_some()) {
        out.push(Pending {
            tick: 0,
            class: 0,
            key: 0,
            kind: EventKind::ProgramChange {
                channel,
                program: program & 0x7F,
            },
        });
    }
    for s in separate(sounds.unwrap_or_default()) {
        out.push(Pending {
            tick: tick(s.end),
            class: 1,
            key: s.key,
            kind: EventKind::NoteOff {
                channel,
                key: s.key,
                velocity: RELEASE,
            },
        });
        out.push(Pending {
            tick: tick(s.start),
            class: 2,
            key: s.key,
            kind: EventKind::NoteOn {
                channel,
                key: s.key,
                velocity: s.velocity,
            },
        });
    }
    Ok(finish(out, end))
}

/// The events of a music tree, its errors as the export's.
fn play<T: Clone>(music: &Music<T>) -> Result<Vec<MusicEvent<T>>, MidiExportError> {
    perform(music, PerformOptions::default())
        .map(|p| p.events)
        .map_err(MidiExportError::Perform)
}

/// One key never sounds twice at once on a channel: an onset while the key sounds ends the earlier
/// note there (two onsets at one tick are one note, the louder); the later note lasts as long as
/// either. Empty notes are dropped.
fn separate(mut sounds: Vec<Sound>) -> Vec<Sound> {
    sounds.retain(|s| s.end > s.start);
    sounds.sort_by_key(|s| (s.key, s.start, s.end));
    let mut out: Vec<Sound> = Vec::with_capacity(sounds.len());
    for mut s in sounds {
        if let Some(prev) = out.last_mut().filter(|p| p.key == s.key && s.start < p.end) {
            if s.start == prev.start {
                prev.end = prev.end.max(s.end);
                prev.velocity = prev.velocity.max(s.velocity);
                continue;
            }
            s.end = s.end.max(prev.end);
            prev.end = s.start;
        }
        out.push(s);
    }
    out
}

/// The velocity of a dynamic: `pp` 33, `p` 49, `mp` 64, `mf` 80, `f` 96, `ff` 112, `fff` 127.
fn dynamic_velocity(d: Dynamic) -> u32 {
    match d {
        Dynamic::Pp => 33,
        Dynamic::P => 49,
        Dynamic::Mp => 64,
        Dynamic::Mf => 80,
        Dynamic::F => 96,
        Dynamic::Ff => 112,
        Dynamic::Fff => 127,
    }
}

/// The dynamic's velocity in the played bar sounding at `at`.
fn base_velocity(t: &SongTimeline, at: Ticks) -> u32 {
    t.bars
        .get(played_bar_at(t, at))
        .map_or(80, |b| dynamic_velocity(b.dynamic))
}

fn clamp_velocity(v: u32) -> u8 {
    // 1…127 fits a byte.
    v.clamp(1, 127) as u8
}

/// `vel N` wins; else the dynamic's velocity, × 9/16 for a ghost note, × 5/4 for an accent (the
/// ratios of the strum pattern's ghost and accented strokes to a plain one).
fn note_velocity(base: u32, vel: Option<u32>, accent: bool, ghost: bool) -> u8 {
    if let Some(v) = vel {
        return clamp_velocity(v);
    }
    let mut v = base;
    if ghost {
        v = (v * 9 + 8) / 16;
    }
    if accent {
        v = (v * 5 + 2) / 4;
    }
    clamp_velocity(v)
}

/// A MIDI key of a sounding pitch, rounded to the nearest semitone (a quarter-tone bend up).
fn key_of(pitch: f64) -> Option<u8> {
    let k = js::floor(pitch + 0.5);
    (0.0..=127.0).contains(&k).then_some(k as u8)
}

/// A tied note continues the note of its slot whose WRITTEN end is its onset; the note then sounds
/// to the written end of the chain, shortened as its last note is (a chain is one note: a staccato
/// or dead last note shortens the last part only).
fn tie(
    last: &mut BTreeMap<(usize, i64), (usize, Ticks)>,
    sounds: &mut [Sound],
    slot: (usize, i64),
    key: u8,
    at: Ticks,
    written: Ticks,
    sounding: Ticks,
) -> bool {
    let Some((i, end)) = last.get_mut(&slot) else {
        return false;
    };
    match sounds.get_mut(*i) {
        Some(s) if s.key == key && *end == at => {
            s.end = at + sounding;
            *end = at + written;
            true
        }
        _ => false,
    }
}

/// A note of the slot: written end kept for the ties.
fn attack(
    last: &mut BTreeMap<(usize, i64), (usize, Ticks)>,
    sounds: &mut Vec<Sound>,
    slot: (usize, i64),
    sound: Sound,
    written: Ticks,
) {
    last.insert(slot, (sounds.len(), sound.start + written));
    sounds.push(sound);
}

fn tab_sounds(doc: &SongDoc, t: &SongTimeline) -> Result<Vec<Sound>, MidiExportError> {
    let mut sounds: Vec<Sound> = Vec::new();
    let mut last = BTreeMap::new();
    for e in play(&tab_music(doc, t))? {
        let n = &e.value;
        let position = TabNote {
            string: n.string,
            fret: n.fret,
            effects: n.effects.clone(),
            ..TabNote::default()
        };
        let Some(key) = pitch_of(&position, &doc.track).and_then(key_of) else {
            continue;
        };
        let slot = (n.voice, i64::from(n.string));
        let dur = if n.dead { e.dur.min(SHORT) } else { e.dur };
        if n.tie && tie(&mut last, &mut sounds, slot, key, e.tick, e.dur, dur) {
            continue;
        }
        let sound = Sound {
            start: e.tick,
            end: e.tick + dur,
            key,
            velocity: note_velocity(base_velocity(t, e.tick), n.velocity, n.accent, n.ghost),
        };
        attack(&mut last, &mut sounds, slot, sound, e.dur);
    }
    Ok(sounds)
}

fn key_sounds(doc: &SongDoc, t: &SongTimeline) -> Result<Vec<Sound>, MidiExportError> {
    let mut sounds: Vec<Sound> = Vec::new();
    let mut last = BTreeMap::new();
    for e in play(&keyboard_music(doc, t))? {
        let n = &e.value;
        let Some(key) = u8::try_from(n.midi).ok().filter(|k| *k <= 127) else {
            continue;
        };
        let slot = (n.voice, i64::from(key));
        let dur = if n.note.staccato {
            (e.dur / 2).max(1)
        } else {
            e.dur
        };
        if n.note.tie && tie(&mut last, &mut sounds, slot, key, e.tick, e.dur, dur) {
            continue;
        }
        let sound = Sound {
            start: e.tick,
            end: e.tick + dur,
            key,
            velocity: note_velocity(
                base_velocity(t, e.tick),
                n.note.velocity,
                n.note.accent,
                n.note.ghost,
            ),
        };
        attack(&mut last, &mut sounds, slot, sound, e.dur);
    }
    Ok(sounds)
}

/// The keys of a chord, low to high: on a `fretted` track the strings (bass first), each at its
/// lowest fret 0…4 above the capo that sounds a chord tone, starting from the lowest string that can
/// sound the bass (the slash bass, else the root); strings below it and strings with no tone in
/// reach are silent. On a `keyboard` track the bass in octave 3 and every chord tone once in octave
/// 4. N.C. and a chord without notes are silent.
fn voicing(chord: Option<&Chord>, track: &SongTrack) -> Vec<u8> {
    let Some(chord) = chord else {
        return Vec::new();
    };
    let Ok(tones) = chord_tones(chord) else {
        return Vec::new();
    };
    let bass = i64::from(chroma(chord.bass.unwrap_or(chord.root)));
    let mut classes: Vec<i64> = tones.iter().map(|pc| i64::from(chroma(*pc))).collect();
    if !classes.contains(&bass) {
        classes.push(bass);
    }
    let keys: Vec<i64> = if track.family == "fretted" {
        let capo = i64::from(track.capo);
        let opens: Vec<i64> = track.tuning.iter().map(|p| midi(*p) + capo).collect();
        let reach = |open: i64, ok: &dyn Fn(i64) -> bool| {
            (0..=4).map(|f| open + f).find(|k| ok(k.rem_euclid(12)))
        };
        let is_bass = |c: i64| c == bass;
        let is_tone = |c: i64| classes.contains(&c);
        let from = opens.iter().position(|o| reach(*o, &is_bass).is_some());
        let mut keys = Vec::new();
        let rest = match from {
            Some(s) => {
                keys.extend(reach(opens[s], &is_bass));
                s + 1
            }
            None => 0,
        };
        keys.extend(opens.iter().skip(rest).filter_map(|o| reach(*o, &is_tone)));
        keys
    } else {
        let mut upper: Vec<i64> = classes.iter().map(|c| 60 + c).collect();
        upper.sort_unstable();
        upper.dedup();
        let mut keys = vec![48 + bass];
        keys.extend(upper);
        keys
    };
    keys.into_iter()
        .filter_map(|k| u8::try_from(k).ok().filter(|k| *k <= 127))
        .collect()
}

/// The strings a stroke hits, as indices into the voicing (low to high): a down strum all of them
/// or the `n` thinnest, an up strum the `n` thinnest (4 unless written).
fn strum_strings(count: usize, dir: Direction, strings: Option<u8>) -> core::ops::Range<usize> {
    let k = match (dir, strings) {
        (_, Some(n)) => usize::from(n),
        (Direction::Down, None) => count,
        (Direction::Up, None) => 4,
    };
    count - k.min(count)..count
}

/// The string a pick hits: the bass the lowest, the alternate bass the next one up, a treble rank
/// from the top.
fn pick_string(count: usize, target: StringTarget) -> Option<usize> {
    match target {
        StringTarget::Bass => (count > 0).then_some(0),
        StringTarget::AltBass => (count > 0).then_some(1.min(count - 1)),
        StringTarget::Treble { rank } => count.checked_sub(usize::from(rank.max(1))),
    }
}

/// A chart: the strum pattern of each played bar strikes the voicing of the chord in effect.
/// A struck string rings until it is struck again, a muted hit or a damp stops every string, the
/// chord changes or the form entry ends. A muted hit sounds a thirty-second at most.
fn chart_sounds(doc: &SongDoc, t: &SongTimeline) -> Result<Vec<Sound>, MidiExportError> {
    let music = chart_music(doc, t);
    let chords = play(&music.chords)?;
    let strokes = play(&music.strokes)?;
    let entry_end = |at: Ticks| {
        t.sections
            .iter()
            .find(|s| s.start <= at && at < s.end)
            .map_or(t.ticks, |s| s.end)
    };
    let mut sounds: Vec<Sound> = Vec::new();
    // (string, sound) of the strings that ring.
    let mut ringing: Vec<(usize, usize)> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut c = chords.iter().peekable();
    // A new voicing stops every string: the left hand left the old shape.
    let mut change = |ringing: &mut Vec<(usize, usize)>,
                      sounds: &mut Vec<Sound>,
                      current: &mut Vec<u8>,
                      upto: Option<Ticks>| {
        while let Some(ch) = c.next_if(|ch| upto.is_none_or(|t| ch.tick <= t)) {
            let v = voicing(ch.value.chord.as_ref(), &doc.track);
            if v != *current {
                stop(ringing, sounds, ch.tick, |_| true);
                *current = v;
            }
        }
    };
    for e in &strokes {
        change(&mut ringing, &mut sounds, &mut current, Some(e.tick));
        let base = f64::from(base_velocity(t, e.tick));
        let loud = |v: f64| clamp_velocity(js::floor(base * v / VELOCITY.strum + 0.5) as u32);
        let n = current.len();
        let mut hit = Hit {
            keys: &current,
            sounds: &mut sounds,
            ringing: &mut ringing,
            start: e.tick,
        };
        match e.value {
            Stroke::Strum {
                dir,
                velocity,
                strings,
            } => {
                let strings = strum_strings(n, dir, strings);
                let (lo, hi) = (strings.start, strings.end);
                stop(hit.ringing, hit.sounds, e.tick, |k| k >= lo && k < hi);
                hit.strike(strings, entry_end(e.tick), loud(velocity), true);
            }
            Stroke::Mute {
                dir,
                velocity,
                strings,
            } => {
                stop(hit.ringing, hit.sounds, e.tick, |_| true);
                let end = e.tick + e.dur.min(SHORT);
                hit.strike(strum_strings(n, dir, strings), end, loud(velocity), false);
            }
            Stroke::Damp => stop(hit.ringing, hit.sounds, e.tick, |_| true),
            Stroke::Pluck { target, velocity } => {
                if let Some(k) = pick_string(n, target) {
                    stop(hit.ringing, hit.sounds, e.tick, |s| s == k);
                    hit.strike(k..k + 1, entry_end(e.tick), loud(velocity), true);
                }
            }
            Stroke::Miss { .. } => {}
        }
    }
    change(&mut ringing, &mut sounds, &mut current, None);
    Ok(sounds)
}

/// Ends the ringing strings `which` takes at `at`.
fn stop(
    ringing: &mut Vec<(usize, usize)>,
    sounds: &mut [Sound],
    at: Ticks,
    which: impl Fn(usize) -> bool,
) {
    ringing.retain(|(string, i)| {
        if !which(*string) {
            return true;
        }
        if let Some(s) = sounds.get_mut(*i) {
            s.end = s.end.min(at);
        }
        false
    });
}

/// One stroke striking strings of the voicing `keys`.
struct Hit<'a> {
    keys: &'a [u8],
    sounds: &'a mut Vec<Sound>,
    ringing: &'a mut Vec<(usize, usize)>,
    start: Ticks,
}

impl Hit<'_> {
    fn strike(&mut self, strings: core::ops::Range<usize>, end: Ticks, velocity: u8, rings: bool) {
        for k in strings {
            let Some(&key) = self.keys.get(k) else {
                continue;
            };
            if rings {
                self.ringing.push((k, self.sounds.len()));
            }
            self.sounds.push(Sound {
                start: self.start,
                end,
                key,
                velocity,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::values::parse_pitch;
    use crate::theory::chord_types::ChordTypeId;
    use crate::theory::pitch::{Alter, PitchClass, Step};
    use alloc::string::String;

    fn guitar() -> SongTrack {
        SongTrack {
            family: String::from("fretted"),
            instrument: String::from("guitar-6-std"),
            tuning: ["E2", "A2", "D3", "G3", "B3", "E4"]
                .iter()
                .map(|p| parse_pitch(p).unwrap())
                .collect(),
            ..SongTrack::default()
        }
    }

    fn chord(step: Step, alter: Alter, kind: ChordTypeId) -> Chord {
        Chord::new(PitchClass::new(step, alter), kind)
    }

    #[test]
    fn open_chords() {
        let g = guitar();
        let shape = |c: Chord| voicing(Some(&c), &g);
        assert_eq!(
            shape(chord(Step::C, Alter::Natural, ChordTypeId::Maj)),
            [48, 52, 55, 60, 64]
        );
        assert_eq!(
            shape(chord(Step::G, Alter::Natural, ChordTypeId::Maj)),
            [43, 47, 50, 55, 59, 67]
        );
        assert_eq!(
            shape(chord(Step::D, Alter::Natural, ChordTypeId::Maj)),
            [50, 57, 62, 66]
        );
        assert_eq!(
            shape(chord(Step::E, Alter::Natural, ChordTypeId::Maj)),
            [40, 47, 52, 56, 59, 64]
        );
        assert_eq!(
            shape(chord(Step::A, Alter::Natural, ChordTypeId::Min)),
            [45, 52, 57, 60, 64]
        );
        let mut slash = chord(Step::C, Alter::Natural, ChordTypeId::Maj);
        slash.bass = Some(PitchClass::new(Step::G, Alter::Natural));
        assert_eq!(shape(slash)[0], 43);
        assert!(voicing(None, &g).is_empty());
        let piano = SongTrack {
            family: String::from("keyboard"),
            ..SongTrack::default()
        };
        assert_eq!(
            voicing(
                Some(&chord(Step::A, Alter::Natural, ChordTypeId::Min)),
                &piano
            ),
            [57, 60, 64, 69]
        );
        // A tuning no string of which reaches the bass: every string that sounds a tone.
        let odd = SongTrack {
            tuning: vec![parse_pitch("C4").unwrap()],
            ..guitar()
        };
        assert_eq!(
            voicing(
                Some(&chord(Step::A, Alter::Natural, ChordTypeId::Min)),
                &odd
            ),
            [60]
        );
    }

    #[test]
    fn programs_velocities_and_keys() {
        let mut t = guitar();
        assert_eq!(default_program(&t), Some(25));
        assert!(exports_to_midi(&t));
        t.instrument = String::from("guitar-nylon");
        assert_eq!(default_program(&t), Some(24));
        t.instrument = String::from("bass-4");
        assert_eq!(default_program(&t), Some(33));
        t.family = String::from("keyboard");
        assert_eq!(default_program(&t), Some(0));
        t.family = String::from("percussion");
        assert_eq!(default_program(&t), None);
        assert!(!exports_to_midi(&t));
        assert_eq!(note_velocity(80, None, false, false), 80);
        assert_eq!(note_velocity(80, None, true, false), 100);
        assert_eq!(note_velocity(80, None, false, true), 45);
        assert_eq!(note_velocity(127, None, true, false), 127);
        assert_eq!(note_velocity(80, Some(0), true, false), 1);
        assert_eq!(note_velocity(80, Some(300), false, false), 127);
        assert_eq!(key_of(60.5), Some(61));
        assert_eq!(key_of(-1.0), None);
        assert_eq!(key_of(128.0), None);
        assert_eq!(
            key_pair(Key {
                tonic: PitchClass::new(Step::G, Alter::Sharp),
                mode: Mode::Major
            }),
            None
        );
        assert_eq!(strum_strings(6, Direction::Up, None), 2..6);
        assert_eq!(strum_strings(3, Direction::Up, None), 0..3);
        assert_eq!(strum_strings(6, Direction::Down, Some(4)), 2..6);
        assert_eq!(pick_string(0, StringTarget::Bass), None);
        assert_eq!(pick_string(1, StringTarget::AltBass), Some(0));
        assert_eq!(pick_string(6, StringTarget::Treble { rank: 1 }), Some(5));
        assert_eq!(pick_string(2, StringTarget::Treble { rank: 3 }), None);
        assert_eq!(
            tempo(0.0),
            EventKind::Tempo {
                micros_per_quarter: 0xFF_FFFF
            }
        );
        assert_eq!(
            tempo(120.0),
            EventKind::Tempo {
                micros_per_quarter: 500_000
            }
        );
    }

    #[test]
    fn overlapping_notes_of_one_key_are_separated() {
        let s = |start, end, velocity| Sound {
            start,
            end,
            key: 60,
            velocity,
        };
        assert_eq!(
            separate(vec![
                s(0, 100, 50),
                s(0, 50, 90),
                s(50, 80, 70),
                s(200, 200, 1)
            ]),
            [s(0, 50, 90), s(50, 100, 70)]
        );
    }

    #[test]
    fn no_song() {
        assert_eq!(
            songs_to_smf(&[], &MidiExportOptions::default()),
            Err(MidiExportError::NoSong)
        );
        assert_eq!(
            alloc::format!("{}", MidiExportError::NoSong),
            "no song to export"
        );
        assert_eq!(
            alloc::format!("{}", MidiExportError::TooManySongs(17)),
            "17 songs: more than the channels of a file"
        );
    }

    #[test]
    fn a_tree_that_does_not_perform_is_an_error() {
        let iv = crate::theory::interval::interval("2M").unwrap();
        let music = crate::music::music::transpose(iv, Music::Note { dur: 1, value: 0u8 });
        let e = play(&music).unwrap_err();
        assert_eq!(e, MidiExportError::Perform(PerformError::MissingTransposer));
        assert_eq!(
            alloc::format!("{e}"),
            "the notes do not perform: the music has a transpose node: pass `transpose` to perform"
        );
    }
}
