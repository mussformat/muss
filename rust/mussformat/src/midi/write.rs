//! The canonical Standard MIDI File writer.

use alloc::vec::Vec;

use super::smf::{EventKind, Smf, Track, meta};

/// The largest variable-length quantity (4 bytes).
const VLQ_MAX: u64 = 0x0FFF_FFFF;

/// The bytes of `smf`: canonical, so one model gives one byte string.
///
/// An `MThd` chunk of 6 bytes (the format, the number of tracks, the division), then one `MTrk`
/// chunk per track: every event with its delta time in the shortest variable-length quantity and
/// its **full status byte** (no running status), meta events in their own type, then End of Track at
/// [`Track::end`]. A pitch bend is written LSB first, a key signature as two's complement.
///
/// For a valid model ([`Smf`]) `read_smf(&write_smf(x)) == Ok(x)`. For any model the bytes read
/// back (within the reader's limits): writing never fails and never writes what the reader
/// refuses.
///
/// - A value out of its range is masked to its bits: a channel to 4, a data byte to 7, a pitch bend
///   to 14, a division to 15 (0 is written 1).
/// - A value the reader refuses even within its bits is brought into range: a tempo to 1…0xFF_FFFF,
///   a key signature to −7…7, a format above 2 to 2, format 0 with other than one track to 1.
/// - A [`Text`](EventKind::Text) or [`Meta`](EventKind::Meta) event with a meta type the model
///   types (End of Track, tempo, time and key signature: [`meta::is_typed`] beyond text) is not
///   written: those have their own variants and End of Track is [`Track::end`].
/// - A delta time beyond 0x0FFF_FFFF ticks is cut to it, ticks that go back are written with delta
///   0, an `end` before the last event is that event's tick.
pub fn write_smf(smf: &Smf) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    let count = u16::try_from(smf.tracks.len()).unwrap_or(u16::MAX);
    let format = match smf.format.min(2) {
        0 if count != 1 => 1,
        f => f,
    };
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&(smf.division & 0x7FFF).max(1).to_be_bytes());
    for track in smf.tracks.iter().take(usize::from(count)) {
        let data = track_bytes(track);
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(&data);
    }
    out
}

fn vlq(out: &mut Vec<u8>, value: u64) {
    let v = value.min(VLQ_MAX);
    let mut started = false;
    for shift in [21u32, 14, 7] {
        let group = ((v >> shift) & 0x7F) as u8;
        if started || group != 0 {
            out.push(group | 0x80);
            started = true;
        }
    }
    out.push((v & 0x7F) as u8);
}

/// A length and the bytes; data beyond the largest length is cut.
fn sized(out: &mut Vec<u8>, data: &[u8]) {
    let len = data.len().min(VLQ_MAX as usize);
    vlq(out, len as u64);
    out.extend_from_slice(&data[..len]);
}

fn meta_bytes(out: &mut Vec<u8>, kind: u8, data: &[u8]) {
    out.push(0xFF);
    out.push(kind);
    sized(out, data);
}

fn channel(out: &mut Vec<u8>, status: u8, channel: u8, data: &[u8]) {
    out.push(status | (channel & 0x0F));
    out.extend(data.iter().map(|b| b & 0x7F));
}

fn track_bytes(track: &Track) -> Vec<u8> {
    let mut out = Vec::new();
    let mut last: u64 = 0;
    for e in &track.events {
        if let EventKind::Text { meta: kind, .. } | EventKind::Meta { meta: kind, .. } = e.kind {
            if meta::is_typed(kind) && !meta::is_text(kind) {
                continue;
            }
        }
        vlq(&mut out, e.tick.saturating_sub(last));
        last = last.max(e.tick);
        match &e.kind {
            EventKind::NoteOff {
                channel: c,
                key,
                velocity,
            } => channel(&mut out, 0x80, *c, &[*key, *velocity]),
            EventKind::NoteOn {
                channel: c,
                key,
                velocity,
            } => channel(&mut out, 0x90, *c, &[*key, *velocity]),
            EventKind::KeyPressure {
                channel: c,
                key,
                pressure,
            } => channel(&mut out, 0xA0, *c, &[*key, *pressure]),
            EventKind::ControlChange {
                channel: c,
                controller,
                value,
            } => channel(&mut out, 0xB0, *c, &[*controller, *value]),
            EventKind::ProgramChange {
                channel: c,
                program,
            } => channel(&mut out, 0xC0, *c, &[*program]),
            EventKind::ChannelPressure {
                channel: c,
                pressure,
            } => channel(&mut out, 0xD0, *c, &[*pressure]),
            EventKind::PitchBend { channel: c, value } => {
                let lsb = (value & 0x7F) as u8;
                let msb = ((value >> 7) & 0x7F) as u8;
                channel(&mut out, 0xE0, *c, &[lsb, msb]);
            }
            EventKind::Tempo { micros_per_quarter } => {
                let [_, a, b, c] = (*micros_per_quarter).clamp(1, 0xFF_FFFF).to_be_bytes();
                meta_bytes(&mut out, meta::TEMPO, &[a, b, c]);
            }
            EventKind::TimeSignature {
                numerator,
                denominator_power,
                clocks_per_click,
                thirty_seconds_per_quarter,
            } => meta_bytes(
                &mut out,
                meta::TIME_SIGNATURE,
                &[
                    *numerator,
                    *denominator_power,
                    *clocks_per_click,
                    *thirty_seconds_per_quarter,
                ],
            ),
            EventKind::KeySignature { sharps, minor } => meta_bytes(
                &mut out,
                meta::KEY_SIGNATURE,
                &[(*sharps).clamp(-7, 7).to_be_bytes()[0], u8::from(*minor)],
            ),
            EventKind::Text { meta: kind, text } => meta_bytes(&mut out, *kind, text),
            EventKind::Meta { meta: kind, data } => meta_bytes(&mut out, *kind, data),
            EventKind::SysEx { data } => {
                out.push(0xF0);
                sized(&mut out, data);
            }
            EventKind::Escape { data } => {
                out.push(0xF7);
                sized(&mut out, data);
            }
        }
    }
    vlq(&mut out, track.end.saturating_sub(last));
    meta_bytes(&mut out, meta::END_OF_TRACK, &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::super::read::read_smf;
    use super::super::smf::Event;
    use super::*;
    use alloc::vec;

    fn bytes_of(value: u64) -> Vec<u8> {
        let mut out = Vec::new();
        vlq(&mut out, value);
        out
    }

    #[test]
    fn variable_length_quantities() {
        assert_eq!(bytes_of(0), [0x00]);
        assert_eq!(bytes_of(0x7F), [0x7F]);
        assert_eq!(bytes_of(0x80), [0x81, 0x00]);
        assert_eq!(bytes_of(0x2000), [0xC0, 0x00]);
        assert_eq!(bytes_of(0x3FFF), [0xFF, 0x7F]);
        assert_eq!(bytes_of(0x4000), [0x81, 0x80, 0x00]);
        assert_eq!(bytes_of(0x0FFF_FFFF), [0xFF, 0xFF, 0xFF, 0x7F]);
        assert_eq!(bytes_of(u64::MAX), [0xFF, 0xFF, 0xFF, 0x7F]);
    }

    #[test]
    fn a_small_file_byte_for_byte() {
        let smf = Smf {
            format: 0,
            division: 96,
            tracks: vec![Track {
                events: vec![
                    Event {
                        tick: 0,
                        kind: EventKind::NoteOn {
                            channel: 1,
                            key: 60,
                            velocity: 80,
                        },
                    },
                    Event {
                        tick: 96,
                        kind: EventKind::NoteOff {
                            channel: 1,
                            key: 60,
                            velocity: 64,
                        },
                    },
                ],
                end: 192,
            }],
        };
        let bytes = write_smf(&smf);
        assert_eq!(
            bytes,
            [
                b'M', b'T', b'h', b'd', 0, 0, 0, 6, 0, 0, 0, 1, 0, 96, b'M', b'T', b'r', b'k', 0,
                0, 0, 12, 0, 0x91, 60, 80, 0x60, 0x81, 60, 64, 0x60, 0xFF, 0x2F, 0
            ]
        );
        assert_eq!(read_smf(&bytes), Ok(smf));
    }

    #[test]
    fn out_of_range_values_are_masked_and_order_is_forced() {
        let smf = Smf {
            format: 1,
            division: 480,
            tracks: vec![Track {
                events: vec![
                    Event {
                        tick: 10,
                        kind: EventKind::PitchBend {
                            channel: 17,
                            value: 0xFFFF,
                        },
                    },
                    Event {
                        tick: 5,
                        kind: EventKind::ControlChange {
                            channel: 0,
                            controller: 200,
                            value: 128,
                        },
                    },
                ],
                end: 0,
            }],
        };
        let back = read_smf(&write_smf(&smf)).unwrap();
        let t = &back.tracks[0];
        assert_eq!(
            t.events[0].kind,
            EventKind::PitchBend {
                channel: 1,
                value: 16383
            }
        );
        assert_eq!(t.events[1].tick, 10);
        assert_eq!(
            t.events[1].kind,
            EventKind::ControlChange {
                channel: 0,
                controller: 72,
                value: 0
            }
        );
        assert_eq!(t.end, 10);
    }

    #[test]
    fn what_the_reader_refuses_is_never_written() {
        let at = |kind| Event { tick: 0, kind };
        let smf = Smf {
            format: 0,
            division: 0x8000,
            tracks: vec![
                Track {
                    events: vec![
                        at(EventKind::Tempo {
                            micros_per_quarter: 0,
                        }),
                        at(EventKind::Tempo {
                            micros_per_quarter: u32::MAX,
                        }),
                        at(EventKind::KeySignature {
                            sharps: -9,
                            minor: false,
                        }),
                        at(EventKind::Text {
                            meta: meta::TEMPO,
                            text: vec![1],
                        }),
                        at(EventKind::Meta {
                            meta: meta::END_OF_TRACK,
                            data: vec![],
                        }),
                        at(EventKind::Meta {
                            meta: meta::TIME_SIGNATURE,
                            data: vec![1, 2],
                        }),
                        at(EventKind::Meta {
                            meta: meta::KEY_SIGNATURE,
                            data: vec![],
                        }),
                        at(EventKind::Meta {
                            meta: meta::LYRIC,
                            data: b"la".to_vec(),
                        }),
                    ],
                    end: 5,
                },
                Track::default(),
            ],
        };
        let back = read_smf(&write_smf(&smf)).unwrap();
        assert_eq!((back.format, back.division), (1, 1));
        assert_eq!(
            back.tracks[0].events,
            [
                at(EventKind::Tempo {
                    micros_per_quarter: 1
                }),
                at(EventKind::Tempo {
                    micros_per_quarter: 0xFF_FFFF
                }),
                at(EventKind::KeySignature {
                    sharps: -7,
                    minor: false
                }),
                at(EventKind::Text {
                    meta: meta::LYRIC,
                    text: b"la".to_vec()
                }),
            ]
        );
        assert_eq!(back.tracks[0].end, 5);
        let high = Smf {
            format: 7,
            division: 96,
            tracks: vec![],
        };
        assert_eq!(read_smf(&write_smf(&high)).unwrap().format, 2);
    }
}
