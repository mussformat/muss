//! The General MIDI percussion map (non-normative; `spec/gm-drums.json`): every key 35…81 of
//! channel 10 with a short kebab-case name, for tools that read or write drums. The atoms of the
//! reserved family `percussion` are not defined by version 1 of the format.

/// A key of the General MIDI percussion map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct GmDrum {
    /// The key (note number), 35…81.
    pub key: u8,
    /// A short kebab-case name: `kick`, `snare`, `hi-hat-closed`.
    pub atom: &'static str,
    /// The name General MIDI gives it: `Bass Drum 1`.
    pub name: &'static str,
}

include!("gm_drums_table.rs");

/// The short name of General MIDI percussion key `key`: `gm_drum(36)` is `kick`, `gm_drum(42)`
/// `hi-hat-closed`; `None` outside 35…81.
pub fn gm_drum(key: u8) -> Option<&'static str> {
    GM_DRUMS.iter().find(|d| d.key == key).map(|d| d.atom)
}

/// The key of a short name of the map: `gm_drum_key("snare")` is 38.
pub fn gm_drum_key(atom: &str) -> Option<u8> {
    GM_DRUMS.iter().find(|d| d.atom == atom).map(|d| d.key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_key_35_to_81_both_ways() {
        assert_eq!(GM_DRUMS.len(), 47);
        for key in 0..=127u8 {
            match gm_drum(key) {
                Some(atom) => {
                    assert!((35..=81).contains(&key));
                    assert_eq!(gm_drum_key(atom), Some(key));
                }
                None => assert!(!(35..=81).contains(&key)),
            }
        }
        assert_eq!(gm_drum(36), Some("kick"));
        assert_eq!(gm_drum(38), Some("snare"));
        assert_eq!(gm_drum(42), Some("hi-hat-closed"));
        assert_eq!(gm_drum_key("nope"), None);
    }
}
