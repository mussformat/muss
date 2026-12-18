//! The model as JSON, without serde: what the corpus stores and `muss smf --json` prints. The same
//! document as the model's serde form (feature `serde`).

use alloc::string::String;
use core::fmt::Write;

use super::smf::{Event, EventKind, Smf};

/// `smf` as JSON: `{ "format", "division", "tracks": [{ "events": [...], "end" }] }`, one event a
/// line, an event `{ "tick", "type", ...fields }` with the type in kebab case (`note-on`) and the
/// fields in camel case (`microsPerQuarter`). Text is a string when it is UTF-8, else an array of
/// bytes; other data is an array of bytes. Ends with a line feed.
pub fn smf_json(smf: &Smf) -> String {
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = write!(
        out,
        "{{\n  \"format\": {},\n  \"division\": {},\n  \"tracks\": [",
        smf.format, smf.division
    );
    for (i, t) in smf.tracks.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str("    {\n      \"events\": [");
        for (k, e) in t.events.iter().enumerate() {
            out.push_str(if k == 0 { "\n        " } else { ",\n        " });
            event(&mut out, e);
        }
        out.push_str(if t.events.is_empty() {
            "]"
        } else {
            "\n      ]"
        });
        let _ = write!(out, ",\n      \"end\": {}\n    }}", t.end);
    }
    out.push_str(if smf.tracks.is_empty() { "]" } else { "\n  ]" });
    out.push_str("\n}\n");
    out
}

fn event(out: &mut String, e: &Event) {
    let _ = write!(out, "{{\"tick\": {}, ", e.tick);
    let _ = match &e.kind {
        EventKind::NoteOff {
            channel,
            key,
            velocity,
        } => write!(
            out,
            "\"type\": \"note-off\", \"channel\": {channel}, \"key\": {key}, \"velocity\": {velocity}"
        ),
        EventKind::NoteOn {
            channel,
            key,
            velocity,
        } => write!(
            out,
            "\"type\": \"note-on\", \"channel\": {channel}, \"key\": {key}, \"velocity\": {velocity}"
        ),
        EventKind::KeyPressure {
            channel,
            key,
            pressure,
        } => write!(
            out,
            "\"type\": \"key-pressure\", \"channel\": {channel}, \"key\": {key}, \"pressure\": {pressure}"
        ),
        EventKind::ControlChange {
            channel,
            controller,
            value,
        } => write!(
            out,
            "\"type\": \"control-change\", \"channel\": {channel}, \"controller\": {controller}, \"value\": {value}"
        ),
        EventKind::ProgramChange { channel, program } => write!(
            out,
            "\"type\": \"program-change\", \"channel\": {channel}, \"program\": {program}"
        ),
        EventKind::ChannelPressure { channel, pressure } => write!(
            out,
            "\"type\": \"channel-pressure\", \"channel\": {channel}, \"pressure\": {pressure}"
        ),
        EventKind::PitchBend { channel, value } => write!(
            out,
            "\"type\": \"pitch-bend\", \"channel\": {channel}, \"value\": {value}"
        ),
        EventKind::Tempo { micros_per_quarter } => write!(
            out,
            "\"type\": \"tempo\", \"microsPerQuarter\": {micros_per_quarter}"
        ),
        EventKind::TimeSignature {
            numerator,
            denominator_power,
            clocks_per_click,
            thirty_seconds_per_quarter,
        } => write!(
            out,
            "\"type\": \"time-signature\", \"numerator\": {numerator}, \"denominatorPower\": {denominator_power}, \"clocksPerClick\": {clocks_per_click}, \"thirtySecondsPerQuarter\": {thirty_seconds_per_quarter}"
        ),
        EventKind::KeySignature { sharps, minor } => write!(
            out,
            "\"type\": \"key-signature\", \"sharps\": {sharps}, \"minor\": {minor}"
        ),
        EventKind::Text { meta, text } => {
            let _ = write!(out, "\"type\": \"text\", \"meta\": {meta}, \"text\": ");
            match core::str::from_utf8(text) {
                Ok(s) => string(out, s),
                Err(_) => bytes(out, text),
            }
            Ok(())
        }
        EventKind::Meta { meta, data } => {
            let _ = write!(out, "\"type\": \"meta\", \"meta\": {meta}, \"data\": ");
            bytes(out, data);
            Ok(())
        }
        EventKind::SysEx { data } => {
            out.push_str("\"type\": \"sys-ex\", \"data\": ");
            bytes(out, data);
            Ok(())
        }
        EventKind::Escape { data } => {
            out.push_str("\"type\": \"escape\", \"data\": ");
            bytes(out, data);
            Ok(())
        }
    };
    out.push('}');
}

fn bytes(out: &mut String, data: &[u8]) {
    out.push('[');
    for (i, b) in data.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{b}");
    }
    out.push(']');
}

/// A JSON string literal.
fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::smf::Track;
    use alloc::vec;

    #[test]
    fn empty_and_escaped() {
        let empty = Smf {
            format: 1,
            division: 960,
            tracks: vec![],
        };
        assert_eq!(
            smf_json(&empty),
            "{\n  \"format\": 1,\n  \"division\": 960,\n  \"tracks\": []\n}\n"
        );
        let one = Smf {
            format: 0,
            division: 96,
            tracks: vec![Track {
                events: vec![
                    Event {
                        tick: 0,
                        kind: EventKind::Text {
                            meta: 1,
                            text: b"a\"\\\n\r\t\x01".to_vec(),
                        },
                    },
                    Event {
                        tick: 0,
                        kind: EventKind::Text {
                            meta: 5,
                            text: vec![0xFF, 1],
                        },
                    },
                ],
                end: 0,
            }],
        };
        assert_eq!(
            smf_json(&one),
            "{\n  \"format\": 0,\n  \"division\": 96,\n  \"tracks\": [\n    {\n      \"events\": [\n        {\"tick\": 0, \"type\": \"text\", \"meta\": 1, \"text\": \"a\\\"\\\\\\n\\r\\t\\u0001\"},\n        {\"tick\": 0, \"type\": \"text\", \"meta\": 5, \"text\": [255, 1]}\n      ],\n      \"end\": 0\n    }\n  ]\n}\n"
        );
    }
}
