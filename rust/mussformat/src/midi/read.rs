//! The Standard MIDI File reader.

use alloc::vec::Vec;

use super::smf::{Event, EventKind, MidiError, MidiErrorCode, Smf, Track, meta};

/// The bounds of what [`read_smf_with`] reads. Every allocation follows bytes actually read, never a
/// count or a length a header claims, so these bound the work and the memory of one read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SmfLimits {
    /// Bytes of the whole file.
    pub bytes: usize,
    /// Tracks (`MTrk` chunks).
    pub tracks: usize,
    /// Events of all tracks together.
    pub events: usize,
}

/// The limits of [`read_smf`]: 16 MiB, 1024 tracks, 4 194 304 events.
pub const SMF_LIMITS: SmfLimits = SmfLimits {
    bytes: 16 * 1024 * 1024,
    tracks: 1024,
    events: 4 * 1024 * 1024,
};

/// Reads a Standard MIDI File with [`SMF_LIMITS`].
///
/// What it takes:
///
/// - an `MThd` chunk first (at least 6 bytes; more are skipped), format 0 (one track), 1 or 2 — a
///   format 2 file is read as it is, its tracks being independent sequences — and a division in
///   ticks per quarter (1…32767; SMPTE division is `smpte-division`);
/// - exactly as many `MTrk` chunks as the header counts; chunks of other types are skipped wherever
///   they stand; fewer than 8 bytes after the last chunk (padding) are ignored;
/// - in a track: delta times as variable-length quantities of at most 4 bytes, running status (also
///   after a data byte; a meta or system exclusive event cancels it), the channel messages, system
///   exclusive (`F0`) and escape (`F7`) events as data, meta events. End of Track ends the track:
///   the bytes after it in the chunk are ignored; a track without one ends at its last event.
///
/// Errors are data: the first problem found, with its byte offset ([`MidiError`]). The reader never
/// panics.
pub fn read_smf(bytes: &[u8]) -> Result<Smf, MidiError> {
    read_smf_with(bytes, &SMF_LIMITS)
}

/// [`read_smf`] with other limits.
pub fn read_smf_with(bytes: &[u8], limits: &SmfLimits) -> Result<Smf, MidiError> {
    if bytes.len() > limits.bytes {
        return Err(err(MidiErrorCode::TooLarge, limits.bytes));
    }
    if !bytes.starts_with(b"MThd") {
        return Err(err(MidiErrorCode::NotSmf, 0));
    }
    let Some((_, header, mut at)) = chunk(bytes, 0)? else {
        return Err(err(MidiErrorCode::Truncated, 4));
    };
    if header.len() < 6 {
        return Err(err(MidiErrorCode::BadHeader, 4));
    }
    let format = u16::from_be_bytes([header[0], header[1]]);
    let count = usize::from(u16::from_be_bytes([header[2], header[3]]));
    let division = u16::from_be_bytes([header[4], header[5]]);
    if format > 2 {
        return Err(err(MidiErrorCode::BadFormat, 8));
    }
    if format == 0 && count != 1 {
        return Err(err(MidiErrorCode::TrackCount, 10));
    }
    if count > limits.tracks {
        return Err(err(MidiErrorCode::TooManyTracks, 10));
    }
    if division & 0x8000 != 0 {
        return Err(err(MidiErrorCode::SmpteDivision, 12));
    }
    if division == 0 {
        return Err(err(MidiErrorCode::BadDivision, 12));
    }
    let mut tracks: Vec<Track> = Vec::new();
    let mut events = 0usize;
    while bytes.len() - at >= 8 {
        let start = at;
        let Some((kind, data, next)) = chunk(bytes, at)? else {
            break;
        };
        at = next;
        if kind != *b"MTrk" {
            continue;
        }
        if tracks.len() == count {
            return Err(err(MidiErrorCode::TrackCount, start));
        }
        tracks.push(read_track(data, start + 8, &mut events, limits)?);
    }
    if tracks.len() != count {
        return Err(err(MidiErrorCode::TrackCount, bytes.len()));
    }
    Ok(Smf {
        format,
        division,
        tracks,
    })
}

fn err(code: MidiErrorCode, offset: usize) -> MidiError {
    MidiError { code, offset }
}

/// A chunk: its type, its data and the offset after it.
type Chunk<'a> = ([u8; 4], &'a [u8], usize);

/// The chunk at `at`; `None` with fewer than 8 bytes.
fn chunk(bytes: &[u8], at: usize) -> Result<Option<Chunk<'_>>, MidiError> {
    let Some(head) = bytes.get(at..at.saturating_add(8)) else {
        return Ok(None);
    };
    let kind = [head[0], head[1], head[2], head[3]];
    let len = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
    let start = at + 8;
    let end = usize::try_from(len)
        .ok()
        .and_then(|len| start.checked_add(len))
        .filter(|end| *end <= bytes.len())
        .ok_or(err(MidiErrorCode::Truncated, at + 4))?;
    Ok(Some((kind, &bytes[start..end], end)))
}

/// A cursor over the data of one track; offsets are reported from the start of the file.
struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
    base: usize,
}

impl Cursor<'_> {
    fn offset(&self) -> usize {
        self.base + self.at
    }

    fn byte(&mut self) -> Result<u8, MidiError> {
        let b = *self
            .data
            .get(self.at)
            .ok_or(err(MidiErrorCode::Truncated, self.offset()))?;
        self.at += 1;
        Ok(b)
    }

    fn data_byte(&mut self) -> Result<u8, MidiError> {
        let at = self.offset();
        let b = self.byte()?;
        if b >= 0x80 {
            return Err(err(MidiErrorCode::BadData, at));
        }
        Ok(b)
    }

    /// A variable-length quantity: at most 4 bytes, so at most 0x0FFF_FFFF.
    fn vlq(&mut self) -> Result<u32, MidiError> {
        let start = self.offset();
        let mut value: u32 = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            value = (value << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(err(MidiErrorCode::BadVlq, start))
    }

    /// `len` bytes, checked against what is left before slicing.
    fn take(&mut self, len: u32) -> Result<&[u8], MidiError> {
        let at = self.offset();
        let end = usize::try_from(len)
            .ok()
            .and_then(|len| self.at.checked_add(len))
            .filter(|end| *end <= self.data.len())
            .ok_or(err(MidiErrorCode::Truncated, at))?;
        let out = &self.data[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn done(&self) -> bool {
        self.at >= self.data.len()
    }
}

fn read_track(
    data: &[u8],
    base: usize,
    count: &mut usize,
    limits: &SmfLimits,
) -> Result<Track, MidiError> {
    let mut c = Cursor { data, at: 0, base };
    let mut events: Vec<Event> = Vec::new();
    let mut tick: u64 = 0;
    let mut running: Option<u8> = None;
    while !c.done() {
        tick += u64::from(c.vlq()?);
        let at = c.offset();
        let first = c.byte()?;
        let status = if first >= 0x80 {
            first
        } else {
            // Running status: `first` is the first data byte.
            c.at -= 1;
            running.ok_or(err(MidiErrorCode::NoRunningStatus, at))?
        };
        let kind = match status {
            0x80..=0xEF => {
                running = Some(status);
                channel_message(status, &mut c)?
            }
            0xF0 | 0xF7 => {
                running = None;
                let len = c.vlq()?;
                let data = c.take(len)?.to_vec();
                if status == 0xF0 {
                    EventKind::SysEx { data }
                } else {
                    EventKind::Escape { data }
                }
            }
            0xFF => {
                running = None;
                let kind = c.byte()?;
                let len_at = c.offset();
                let len = c.vlq()?;
                let data = c.take(len)?;
                if kind == meta::END_OF_TRACK {
                    if !data.is_empty() {
                        return Err(err(MidiErrorCode::BadMeta, len_at));
                    }
                    return Ok(Track { events, end: tick });
                }
                meta_event(kind, data).ok_or(err(MidiErrorCode::BadMeta, len_at))?
            }
            _ => return Err(err(MidiErrorCode::BadStatus, at)),
        };
        *count += 1;
        if *count > limits.events {
            return Err(err(MidiErrorCode::TooManyEvents, at));
        }
        events.push(Event { tick, kind });
    }
    Ok(Track { events, end: tick })
}

fn channel_message(status: u8, c: &mut Cursor<'_>) -> Result<EventKind, MidiError> {
    let channel = status & 0x0F;
    let a = c.data_byte()?;
    Ok(match status & 0xF0 {
        0x80 => EventKind::NoteOff {
            channel,
            key: a,
            velocity: c.data_byte()?,
        },
        0x90 => EventKind::NoteOn {
            channel,
            key: a,
            velocity: c.data_byte()?,
        },
        0xA0 => EventKind::KeyPressure {
            channel,
            key: a,
            pressure: c.data_byte()?,
        },
        0xB0 => EventKind::ControlChange {
            channel,
            controller: a,
            value: c.data_byte()?,
        },
        0xC0 => EventKind::ProgramChange {
            channel,
            program: a,
        },
        0xD0 => EventKind::ChannelPressure {
            channel,
            pressure: a,
        },
        _ => EventKind::PitchBend {
            channel,
            value: u16::from(a) | (u16::from(c.data_byte()?) << 7),
        },
    })
}

/// A meta event other than End of Track; `None` when a typed one is malformed.
fn meta_event(kind: u8, data: &[u8]) -> Option<EventKind> {
    Some(match kind {
        meta::TEMPO => match *data {
            [a, b, c] => {
                let micros_per_quarter = u32::from_be_bytes([0, a, b, c]);
                if micros_per_quarter == 0 {
                    return None;
                }
                EventKind::Tempo { micros_per_quarter }
            }
            _ => return None,
        },
        meta::TIME_SIGNATURE => match *data {
            [
                numerator,
                denominator_power,
                clocks_per_click,
                thirty_seconds_per_quarter,
            ] => EventKind::TimeSignature {
                numerator,
                denominator_power,
                clocks_per_click,
                thirty_seconds_per_quarter,
            },
            _ => return None,
        },
        meta::KEY_SIGNATURE => match *data {
            [sf, mi] => {
                let sharps = i8::from_be_bytes([sf]);
                if !(-7..=7).contains(&sharps) || mi > 1 {
                    return None;
                }
                EventKind::KeySignature {
                    sharps,
                    minor: mi == 1,
                }
            }
            _ => return None,
        },
        k if meta::is_text(k) => EventKind::Text {
            meta: k,
            text: data.to_vec(),
        },
        k => EventKind::Meta {
            meta: k,
            data: data.to_vec(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn file(format: u16, division: u16, tracks: &[&[u8]]) -> Vec<u8> {
        let mut out = b"MThd\0\0\0\x06".to_vec();
        out.extend_from_slice(&format.to_be_bytes());
        out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        out.extend_from_slice(&division.to_be_bytes());
        for t in tracks {
            out.extend_from_slice(b"MTrk");
            out.extend_from_slice(&(t.len() as u32).to_be_bytes());
            out.extend_from_slice(t);
        }
        out
    }

    fn code(bytes: &[u8]) -> (MidiErrorCode, usize) {
        let e = read_smf(bytes).unwrap_err();
        (e.code, e.offset)
    }

    #[test]
    fn running_status_and_velocity_zero() {
        let smf = read_smf(&file(
            0,
            96,
            &[&[
                0x00, 0x90, 60, 100, 0x60, 60, 0, 0x00, 64, 90, 0x83, 0x00, 0x80, 64, 0, 0x00,
                0xFF, 0x2F, 0x00,
            ]],
        ))
        .unwrap();
        let t = &smf.tracks[0];
        assert_eq!(t.events.len(), 4);
        assert_eq!(t.events[1].tick, 96);
        assert!(t.events[1].kind.is_note_off());
        assert!(t.events[2].kind.is_note_on());
        assert_eq!(t.events[3].tick, 96 + 384);
        assert_eq!(t.end, 480);
        assert_eq!(t.events[3].kind.channel(), Some(0));
    }

    #[test]
    fn every_channel_message() {
        let smf = read_smf(&file(
            1,
            480,
            &[&[
                0, 0xA3, 1, 2, 0, 0xB4, 7, 100, 0, 0xC5, 25, 0, 0xD6, 9, 0, 0xE7, 0x00, 0x40, 0,
                0xF0, 2, 0x7E, 0xF7, 0, 0xF7, 1, 0xF8, 0, 0xFF, 0x7F, 1, 9,
            ]],
        ))
        .unwrap();
        let kinds: Vec<EventKind> = smf.tracks[0]
            .events
            .iter()
            .map(|e| e.kind.clone())
            .collect();
        assert_eq!(
            kinds,
            vec![
                EventKind::KeyPressure {
                    channel: 3,
                    key: 1,
                    pressure: 2
                },
                EventKind::ControlChange {
                    channel: 4,
                    controller: 7,
                    value: 100
                },
                EventKind::ProgramChange {
                    channel: 5,
                    program: 25
                },
                EventKind::ChannelPressure {
                    channel: 6,
                    pressure: 9
                },
                EventKind::PitchBend {
                    channel: 7,
                    value: 8192
                },
                EventKind::SysEx {
                    data: vec![0x7E, 0xF7]
                },
                EventKind::Escape { data: vec![0xF8] },
                EventKind::Meta {
                    meta: 0x7F,
                    data: vec![9]
                },
            ]
        );
        assert_eq!(kinds[7].channel(), None);
        assert_eq!(smf.tracks[0].end, 0);
    }

    #[test]
    fn meta_events() {
        let smf = read_smf(&file(
            2,
            96,
            &[&[
                0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20, 0, 0xFF, 0x58, 4, 6, 3, 12, 8, 0, 0xFF, 0x59,
                2, 0xFE, 1, 0, 0xFF, 0x03, 2, b'H', b'i', 5, 0xFF, 0x2F, 0, 1, 2, 3,
            ]],
        ))
        .unwrap();
        let t = &smf.tracks[0];
        assert_eq!(
            t.events[0].kind,
            EventKind::Tempo {
                micros_per_quarter: 500_000
            }
        );
        assert_eq!(
            t.events[2].kind,
            EventKind::KeySignature {
                sharps: -2,
                minor: true
            }
        );
        assert_eq!(t.end, 5);
    }

    #[test]
    fn errors() {
        assert_eq!(code(b"RIFF"), (MidiErrorCode::NotSmf, 0));
        assert_eq!(
            code(b"MTrk\0\0\0\x06\0\0\0\x01\0\x60"),
            (MidiErrorCode::NotSmf, 0)
        );
        assert_eq!(
            code(b"MThd\0\0\0\x04\0\0\0\x01"),
            (MidiErrorCode::BadHeader, 4)
        );
        assert_eq!(code(b"MThd\0\0\0\x09\0\0"), (MidiErrorCode::Truncated, 4));
        assert_eq!(code(b"MThd\0\0"), (MidiErrorCode::Truncated, 4));
        assert_eq!(code(&file(3, 96, &[])), (MidiErrorCode::BadFormat, 8));
        assert_eq!(code(&file(0, 96, &[])), (MidiErrorCode::TrackCount, 10));
        assert_eq!(
            code(&file(1, 0x8000 | 25, &[])),
            (MidiErrorCode::SmpteDivision, 12)
        );
        assert_eq!(code(&file(1, 0, &[])), (MidiErrorCode::BadDivision, 12));
        let mut two = file(1, 96, &[&[0, 0xFF, 0x2F, 0]]);
        two[11] = 2;
        assert_eq!(code(&two), (MidiErrorCode::TrackCount, 26));
        let mut extra = file(1, 96, &[&[0, 0xFF, 0x2F, 0], &[]]);
        extra[11] = 1;
        assert_eq!(code(&extra), (MidiErrorCode::TrackCount, 26));
        assert_eq!(
            code(&file(1, 96, &[&[0, 0x40]])),
            (MidiErrorCode::NoRunningStatus, 23)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xF8]])),
            (MidiErrorCode::BadStatus, 23)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0x90, 0x80, 1]])),
            (MidiErrorCode::BadData, 24)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0x80, 0x80, 0x80, 0x80, 0]])),
            (MidiErrorCode::BadVlq, 22)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0x90, 60]])),
            (MidiErrorCode::Truncated, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 1, 5, 0]])),
            (MidiErrorCode::Truncated, 26)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x51, 2, 1, 2]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x51, 3, 0, 0, 0]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x58, 1, 1]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x59, 2, 8, 0]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x59, 2, 0, 2]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x59, 1, 0]])),
            (MidiErrorCode::BadMeta, 25)
        );
        assert_eq!(
            code(&file(1, 96, &[&[0, 0xFF, 0x2F, 1, 0]])),
            (MidiErrorCode::BadMeta, 25)
        );
        let big = file(1, 96, &[&[0, 0xC0, 1, 0, 0xC0, 2]]);
        let small = SmfLimits {
            bytes: 64,
            tracks: 1,
            events: 1,
        };
        assert_eq!(
            read_smf_with(&big, &small).unwrap_err().code,
            MidiErrorCode::TooManyEvents
        );
        assert_eq!(
            read_smf_with(&big, &SmfLimits { bytes: 8, ..small }).unwrap_err(),
            MidiError {
                code: MidiErrorCode::TooLarge,
                offset: 8
            }
        );
        assert_eq!(
            read_smf_with(&file(1, 96, &[&[], &[]]), &small)
                .unwrap_err()
                .code,
            MidiErrorCode::TooManyTracks
        );
    }

    #[test]
    fn unknown_chunks_and_padding_are_skipped() {
        let mut bytes = file(1, 96, &[]);
        bytes[11] = 1;
        bytes.extend_from_slice(b"XFIH\0\0\0\x02ab");
        bytes.extend_from_slice(b"MTrk\0\0\0\x04\0\xFF\x2F\0");
        bytes.extend_from_slice(&[0, 0, 0]);
        let smf = read_smf(&bytes).unwrap();
        assert_eq!(smf.tracks.len(), 1);
        let long_header = b"MThd\0\0\0\x08\0\x01\0\0\0\x60\xAA\xBB";
        assert_eq!(read_smf(long_header).unwrap().tracks.len(), 0);
    }
}
