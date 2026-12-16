//! The `fretted` family's sounding pitch — in its sound module, not in its reader: the page draws
//! without it.

use crate::song::types::{SongTrack, TabEffect, TabNote};
use crate::theory::pitch::midi;

/// Semitones above the open string a natural harmonic sounds at, by fret.
fn harmonic(fret: u32) -> Option<i64> {
    Some(match fret {
        3 => 31,
        4 => 28,
        5 => 24,
        7 => 19,
        9 => 28,
        12 => 12,
        16 => 28,
        19 => 19,
        24 => 24,
        _ => return None,
    })
}

/// The sounding pitch (MIDI, fractional with a quarter-tone bend) of a position: the open string
/// with the capo, plus the fret — or the harmonic's interval (`nh`), or the fret plus a bend's
/// target (`b`, `br`: the target is held). `None` when the string is not on the track.
pub fn pitch_of(n: &TabNote, track: &SongTrack) -> Option<f64> {
    let open = midi(*track.tuning.get(usize::try_from(n.string).ok()?)?);
    let bend = n.effects.iter().find_map(|f| match f {
        TabEffect::Bend { semitones, .. } => Some(*semitones),
        _ => None,
    });
    let nh = n.effects.iter().any(|f| matches!(f, TabEffect::Harmonic));
    let above = match nh.then(|| harmonic(n.fret)).flatten() {
        Some(h) => h as f64,
        None => f64::from(n.fret) + bend.unwrap_or(0.0),
    };
    Some((open + i64::from(track.capo)) as f64 + above)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::values::parse_pitch;
    use alloc::vec;

    #[test]
    fn positions_sound() {
        let track = SongTrack {
            tuning: vec![parse_pitch("E2").unwrap(), parse_pitch("A2").unwrap()],
            capo: 2,
            ..SongTrack::default()
        };
        let mut n = TabNote {
            string: 1,
            fret: 12,
            ..TabNote::default()
        };
        assert_eq!(pitch_of(&n, &track), Some(45.0 + 2.0 + 12.0));
        n.effects = vec![TabEffect::Harmonic];
        n.fret = 7;
        assert_eq!(pitch_of(&n, &track), Some(45.0 + 2.0 + 19.0));
        n.effects = vec![TabEffect::Bend {
            semitones: 1.5,
            release: false,
        }];
        assert_eq!(pitch_of(&n, &track), Some(45.0 + 2.0 + 8.5));
        n.string = 5;
        assert_eq!(pitch_of(&n, &track), None);
    }
}
