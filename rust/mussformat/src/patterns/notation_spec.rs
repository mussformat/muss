//! The strum pattern tests of the reference (`notation.spec.ts`): syntax, grid, pendulum, strokes as
//! `Music`, errors and the canonical print.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use proptest::prelude::*;

use super::notation::{
    BarGrid, Pattern, PatternError, PatternErrorCode, parse_pattern, print_pattern,
};
use crate::fretted::stroke::{Direction, StringTarget, Stroke};
use crate::music::music::{Music, duration};
use crate::music::perform::{PerformOptions, perform};
use crate::time::meter::{COMMON_TIME, Meter};
use crate::time::ticks::{EIGHTH, QUARTER, SIXTEENTH, Ticks, WHOLE};

use Direction::{Down, Up};

fn parsed_in(text: &str, meter: Meter) -> Pattern {
    match parse_pattern(text, meter) {
        Ok(p) => p,
        Err(e) => panic!("{text}: {} @{}", e.code, e.offset),
    }
}

fn parsed(text: &str) -> Pattern {
    parsed_in(text, COMMON_TIME)
}

fn events(music: &Music<Stroke>) -> Vec<(Ticks, Stroke)> {
    perform(music, PerformOptions::default())
        .unwrap()
        .events
        .into_iter()
        .map(|e| (e.tick, e.value))
        .collect()
}

fn strokes(text: &str) -> Vec<(Ticks, Stroke)> {
    events(&parsed(text).music)
}

fn strum(dir: Direction, velocity: f64) -> Stroke {
    Stroke::Strum {
        dir,
        velocity,
        strings: None,
    }
}

fn velocity(stroke: &Stroke) -> Option<f64> {
    match *stroke {
        Stroke::Strum { velocity, .. }
        | Stroke::Mute { velocity, .. }
        | Stroke::Pluck { velocity, .. } => Some(velocity),
        _ => None,
    }
}

#[test]
fn one_accented_whole_bar_downstroke() {
    assert_eq!(strokes(">D"), vec![(0, strum(Down, 1.0))]);
}

#[test]
fn an_accented_downstroke_then_three() {
    assert_eq!(
        strokes(">DDDD"),
        vec![
            (0, strum(Down, 1.0)),
            (QUARTER, strum(Down, 0.8)),
            (2 * QUARTER, strum(Down, 0.8)),
            (3 * QUARTER, strum(Down, 0.8)),
        ]
    );
}

#[test]
fn downstrokes_with_misses_on_the_way_up() {
    let s = strokes(">D-D-D-D-");
    let strums: Vec<Ticks> = s
        .iter()
        .filter(|(_, v)| matches!(v, Stroke::Strum { .. }))
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(strums, [0, 2 * EIGHTH, 4 * EIGHTH, 6 * EIGHTH]);
    let misses: Vec<(Ticks, Stroke)> = s
        .into_iter()
        .filter(|(_, v)| matches!(v, Stroke::Miss { .. }))
        .collect();
    let want: Vec<(Ticks, Stroke)> = [1, 3, 5, 7]
        .iter()
        .map(|k| (k * EIGHTH, Stroke::Miss { dir: Up }))
        .collect();
    assert_eq!(misses, want);
}

fn target(stroke: &Stroke) -> StringTarget {
    match stroke {
        Stroke::Pluck { target, .. } => *target,
        other => panic!("not a pluck: {other:?}"),
    }
}

#[test]
fn eight_picks_bass_first() {
    let roles: Vec<(Ticks, StringTarget)> = strokes("pimamima")
        .iter()
        .map(|(t, s)| (*t, target(s)))
        .collect();
    let t = |rank| StringTarget::Treble { rank };
    let want: Vec<(Ticks, StringTarget)> =
        [StringTarget::Bass, t(3), t(2), t(1), t(2), t(3), t(2), t(1)]
            .into_iter()
            .enumerate()
            .map(|(k, r)| (k as Ticks * EIGHTH, r))
            .collect();
    assert_eq!(roles, want);
}

#[test]
fn steps_divide_the_bar_equally() {
    assert_eq!(
        parsed("D-DU-UDU").bars,
        vec![BarGrid {
            start: 0,
            steps: 8,
            cell: EIGHTH,
            pendulum: Some(EIGHTH),
        }]
    );
    assert_eq!(parsed(">DDDD").bars[0].cell, QUARTER);
    assert_eq!(parsed("DUDUDUDUDUDUDUDU").bars[0].cell, SIXTEENTH);
}

#[test]
fn a_group_divides_its_step() {
    let ticks: Vec<Ticks> = strokes("p[im]am").iter().map(|(t, _)| *t).collect();
    assert_eq!(
        ticks,
        [0, QUARTER, QUARTER + EIGHTH, 2 * QUARTER, 3 * QUARTER]
    );
    let chord: Vec<Ticks> = strokes("[p,a]mim")
        .iter()
        .take(2)
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(chord, [0, 0]);
}

#[test]
fn bars_follow_each_other() {
    let two = parsed("D-DU-UDU|>DDDD");
    let starts: Vec<Ticks> = two.bars.iter().map(|b| b.start).collect();
    assert_eq!(starts, [0, WHOLE]);
    assert_eq!(two.ticks, 2 * WHOLE);
    assert_eq!(duration(&two.music), 2 * WHOLE);
}

#[test]
fn other_meters() {
    let six = parsed_in("D-DUDU", Meter::new(6, 8));
    assert_eq!(
        (six.bars[0].cell, six.bars[0].pendulum),
        (EIGHTH, Some(EIGHTH))
    );
    assert_eq!(parsed_in(">DDD", Meter::new(3, 4)).ticks, 3 * QUARTER);
}

#[test]
fn velocities() {
    let v = |text: &str| -> Vec<Option<f64>> {
        strokes(text).iter().map(|(_, s)| velocity(s)).collect()
    };
    assert_eq!(v("DU>Dd"), [Some(0.8), Some(0.8), Some(1.0), Some(0.45)]);
    assert_eq!(
        v("x>xp>pa>a"),
        [
            Some(0.7),
            Some(0.9),
            Some(0.9),
            Some(1.0),
            Some(0.7),
            Some(0.9)
        ]
    );
    // An accented ghost: Math.round((0.45 + 0.2) * 100) / 100.
    assert_eq!(v(">d"), [Some(0.65)]);
}

#[test]
fn a_count_strums_the_thinnest_strings() {
    assert_eq!(
        strokes("D:4U:3"),
        vec![
            (
                0,
                Stroke::Strum {
                    dir: Down,
                    velocity: 0.8,
                    strings: Some(4)
                }
            ),
            (
                2 * QUARTER,
                Stroke::Strum {
                    dir: Up,
                    velocity: 0.8,
                    strings: Some(3)
                }
            ),
        ]
    );
}

#[test]
fn picks_by_rank_from_the_top() {
    let targets: Vec<StringTarget> = strokes("pp'ami4").iter().map(|(_, s)| target(s)).collect();
    let t = |rank| StringTarget::Treble { rank };
    assert_eq!(
        targets,
        [
            StringTarget::Bass,
            StringTarget::AltBass,
            t(1),
            t(2),
            t(3),
            t(4)
        ]
    );
}

#[test]
fn a_gap_is_a_miss_or_a_rest() {
    let misses: Vec<(Ticks, Stroke)> = strokes("D-DU-UDU")
        .into_iter()
        .filter(|(_, s)| matches!(s, Stroke::Miss { .. }))
        .collect();
    assert_eq!(
        misses,
        vec![
            (EIGHTH, Stroke::Miss { dir: Up }),
            (4 * EIGHTH, Stroke::Miss { dir: Down }),
        ]
    );
    assert_eq!(strokes("p-a-").len(), 2);
}

#[test]
fn a_mute_follows_the_pendulum_and_a_dot_damps() {
    let muted: Vec<(Ticks, Direction)> = strokes("D-xUDUxU")
        .into_iter()
        .filter_map(|(t, s)| match s {
            Stroke::Mute { dir, .. } => Some((t, dir)),
            _ => None,
        })
        .collect();
    assert_eq!(muted, [(2 * EIGHTH, Down), (6 * EIGHTH, Down)]);
    let damps = strokes("--D.--D.")
        .into_iter()
        .filter(|(_, s)| matches!(s, Stroke::Damp))
        .count();
    assert_eq!(damps, 2);
}

#[test]
fn whitespace_is_insignificant() {
    assert_eq!(print_pattern(&parsed(" D - D U  - U D U ")), "D-DU-UDU");
}

#[test]
fn the_pendulum() {
    for (text, unit) in [
        ("D-DU-UDU", EIGHTH),
        (">DDDD", EIGHTH),
        (">D-D-D-D-", EIGHTH),
        ("DDDDDDDD", SIXTEENTH),
        ("DUDU", QUARTER),
    ] {
        assert_eq!(parsed(text).bars[0].pendulum, Some(unit), "{text}");
        assert!(parsed(text).issues.is_empty(), "{text}");
    }
    assert_eq!(parsed("pimamima").bars[0].pendulum, None);
}

#[test]
fn against_the_pendulum_warns_at_each_wrong_stroke() {
    let p = parsed("DDUUDDUU");
    assert_eq!(p.bars[0].pendulum, None);
    let issues: Vec<(usize, Direction)> = p.issues.iter().map(|i| (i.offset, i.expected)).collect();
    assert_eq!(issues, [(1, Up), (2, Down), (5, Up), (6, Down)]);
}

#[test]
fn errors_a_code_a_place_a_hint() {
    use PatternErrorCode::*;
    let cases: &[(&str, PatternErrorCode, usize, Option<char>)] = &[
        ("", Empty, 0, None),
        (" \t", Empty, 0, None),
        ("D-DV-UDU", UnknownSymbol, 3, Some('D')),
        ("x↑", UnknownSymbol, 1, Some('U')),
        ("D-[DU", UnclosedGroup, 2, None),
        ("D-DU]", StrayClose, 4, None),
        ("D||U", EmptyBar, 2, None),
        ("D-DU-UDU|", EmptyBar, 9, None),
        ("D>", DanglingAccent, 1, None),
        ("D:0", BadCount, 1, None),
        ("D:12U", BadCount, 1, None),
        ("DUDUDUD", UnevenBar, 0, None),
        ("[D,]U", EmptyGroup, 0, None),
        ("D[DU|U]", BarInGroup, 4, None),
        ("D[DUDUDUD]DD", UnevenGroup, 1, None),
        ("D,U", UnknownSymbol, 1, None),
        (">>D", DanglingAccent, 0, None),
        ("[D>]", DanglingAccent, 2, None),
        ("D:", BadCount, 1, None),
        ("x:a", BadCount, 1, None),
        ("D[DU", UnclosedGroup, 1, None),
        ("Q", UnknownSymbol, 0, None),
        // Code points: a symbol outside the Basic Multilingual Plane is one position.
        ("D\u{1D11E}", UnknownSymbol, 1, None),
    ];
    for (text, code, offset, hint) in cases {
        let e = parse_pattern(text, COMMON_TIME).expect_err(text);
        assert_eq!(
            (e.code, e.offset, e.hint),
            (*code, *offset, *hint),
            "{text:?}"
        );
    }
    assert_eq!(
        parse_pattern("D:12U", COMMON_TIME),
        Err(PatternError {
            code: BadCount,
            offset: 1,
            length: 3,
            hint: None
        })
    );
    assert_eq!(
        parse_pattern("DUDUDUD", COMMON_TIME)
            .map(|_| ())
            .unwrap_err()
            .length,
        7
    );
}

#[test]
fn triplets_divide_evenly() {
    assert_eq!(parsed("D[DUD]DD").bars[0].steps, 4);
}

#[test]
fn a_meter_that_does_not_divide_into_ticks() {
    for m in [Meter::new(4, 0), Meter::new(1, 7), Meter::new(0, 4)] {
        assert_eq!(
            parse_pattern("D", m).map(|_| ()).unwrap_err().code,
            PatternErrorCode::BadMeter
        );
    }
    // Not a meter a song may carry, but its bars are whole ticks: the notation reads it.
    assert_eq!(parsed_in("DD", Meter::new(4, 3)).ticks, 5120);
}

#[test]
fn the_canonical_text() {
    assert_eq!(
        print_pattern(&parsed("p 1 2 3 [ p , a ] > x : 4")),
        "pami[p,a]>x:4"
    );
    assert_eq!(
        print_pattern(&parsed("d : 2 u >[ D U ] p' 9 | . - x U:5")),
        "d:2u>[DU]p'9|.-xU:5"
    );
}

#[test]
fn a_muted_hit_without_strums_keeps_a_grid() {
    assert_eq!(
        strokes("x"),
        vec![(
            0,
            Stroke::Mute {
                dir: Down,
                velocity: 0.7,
                strings: None
            }
        )]
    );
}

#[test]
fn an_accent_on_a_group_accents_every_stroke() {
    let p = parse_pattern(">[DU] D U D", COMMON_TIME).unwrap();
    let v: Vec<Option<f64>> = events(&p.music).iter().map(|(_, s)| velocity(s)).collect();
    assert_eq!(v, [Some(1.0), Some(1.0), Some(0.8), Some(0.8), Some(0.8)]);
}

#[test]
fn blanks_are_a_space_or_a_tab() {
    assert!(parse_pattern("D U", COMMON_TIME).is_ok());
    assert!(parse_pattern("D\u{00A0}U", COMMON_TIME).is_err());
}

fn symbol_arb() -> impl Strategy<Value = &'static str> {
    let mut symbols: Vec<&'static str> = vec![
        "D", "U", "d", "u", "x", "-", ".", "p", "i", "m", "a", "1", "2", "3", ">", "[", "]", ",",
        "|", ":", " ",
    ];
    symbols.extend(["p'", ":4", "[p,a]", "[DU]"]);
    proptest::sample::select(symbols)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn print_of_parse_is_a_fixed_point(parts in proptest::collection::vec(symbol_arb(), 0..=16)) {
        let text: String = parts.concat();
        if let Ok(first) = parse_pattern(&text, COMMON_TIME) {
            let printed = print_pattern(&first);
            let again = parse_pattern(&printed, COMMON_TIME);
            prop_assert!(again.is_ok(), "{}", printed);
            let again = again.unwrap();
            prop_assert_eq!(print_pattern(&again), printed.clone());
            prop_assert_eq!(&again.music, &first.music);
            prop_assert_eq!(duration(&again.music), again.ticks);
        }
    }
}

/// A `strum=` value lives on one line of at most 2000 code points, so groups nest at most 999 deep:
/// that still reads, prints and performs on a test thread's stack, in debug builds too.
#[test]
fn deep_nesting_within_a_line() {
    let depth = 999;
    let text: String = "[".repeat(depth) + "D" + &"]".repeat(depth);
    let p = parsed(&text);
    assert_eq!(print_pattern(&p), text);
    assert_eq!(events(&p.music), vec![(0, strum(Down, 0.8))]);
}
