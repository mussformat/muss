//! Small textual forms of the format: read strictly, print canonically.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::types::{SectionOrigin, SongRef};
use crate::js;
use crate::theory::key::{Key, Mode};
use crate::theory::pitch::{Alter, Pitch, PitchClass, Step};
use crate::time::meter::{Meter, is_meter};

/// Ids of songs, tracks, sections: lower-case letters and digits, single hyphens inside
/// (`^[a-z0-9]+(?:-[a-z0-9]+)*$`).
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--")
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Keys of `meta`, `track` and attributes; block words (`^[a-z][a-z0-9-]*$`).
pub fn is_name(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// An extension name: `x-` and a slug.
pub fn is_extension(text: &str) -> bool {
    text.strip_prefix("x-").is_some_and(is_slug)
}

/// Whether every byte is an ASCII digit and there are 1…`max` of them.
pub(crate) fn digits(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// `#`, `##`, `b`, `bb` or nothing.
pub fn print_alter(a: Alter) -> String {
    let v = a.value();
    if v > 0 {
        "#".repeat(v as usize)
    } else {
        "b".repeat(v.unsigned_abs() as usize)
    }
}

fn alter_of(text: &str) -> Option<Alter> {
    match text {
        "" => Some(Alter::Natural),
        "#" => Some(Alter::Sharp),
        "##" => Some(Alter::DoubleSharp),
        "b" => Some(Alter::Flat),
        "bb" => Some(Alter::DoubleFlat),
        _ => None,
    }
}

/// `E2`, `F#3`, `Bb-1`: step, up to two accidentals, octave −9…9.
pub fn parse_pitch(text: &str) -> Option<Pitch> {
    let b = text.as_bytes();
    let step = Step::from_letter(char::from(*b.first()?)).filter(|_| b[0].is_ascii_uppercase())?;
    let rest = &text[1..];
    let (alter_text, octave_text) = if let Some(o) = rest.strip_prefix("##") {
        ("##", o)
    } else if let Some(o) = rest.strip_prefix("bb") {
        ("bb", o)
    } else if let Some(o) = rest.strip_prefix('#') {
        ("#", o)
    } else if let Some(o) = rest.strip_prefix('b') {
        ("b", o)
    } else {
        ("", rest)
    };
    let (negative, digit) = match octave_text.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, octave_text),
    };
    if !digits(digit, 1) {
        return None;
    }
    let n = i32::from(digit.as_bytes()[0] - b'0');
    Some(Pitch::new(
        step,
        alter_of(alter_text)?,
        if negative { -n } else { n },
    ))
}

/// `F#3`.
pub fn print_pitch(p: Pitch) -> String {
    format!("{}{}{}", p.step.as_str(), print_alter(p.alter), p.octave)
}

/// `3/4`: a meter [`is_meter`] allows.
pub fn parse_meter(text: &str) -> Option<Meter> {
    let (num, den) = text.split_once('/')?;
    if !digits(num, 2) || !digits(den, 2) {
        return None;
    }
    let meter = Meter::new(num.parse().ok()?, den.parse().ok()?);
    is_meter(meter).then_some(meter)
}

/// `3/4`.
pub fn print_meter(m: Meter) -> String {
    format!("{}/{}", m.num, m.den)
}

/// `A minor`, `F# major`, `Bb major`.
pub fn parse_key(text: &str) -> Option<Key> {
    let b = text.as_bytes();
    let step = Step::from_letter(char::from(*b.first()?)).filter(|_| b[0].is_ascii_uppercase())?;
    let mut i = 1;
    let alter = match b.get(1) {
        Some(b'#') => {
            i = 2;
            Alter::Sharp
        }
        Some(b'b') => {
            i = 2;
            Alter::Flat
        }
        _ => Alter::Natural,
    };
    let blanks = b[i..]
        .iter()
        .take_while(|&&c| c == b' ' || c == b'\t')
        .count();
    if blanks == 0 {
        return None;
    }
    let mode = match &text[i + blanks..] {
        "major" => Mode::Major,
        "minor" => Mode::Minor,
        _ => return None,
    };
    Some(Key {
        tonic: PitchClass::new(step, alter),
        mode,
    })
}

/// `F# major`.
pub fn print_key(k: Key) -> String {
    format!(
        "{}{} {}",
        k.tonic.step.as_str(),
        print_alter(k.tonic.alter),
        k.mode.as_str()
    )
}

/// A whole number written without sign, at most `digits` (≤ 9) digits.
pub fn parse_whole(text: &str, max_digits: usize) -> Option<u32> {
    if !digits(text, max_digits.min(9)) {
        return None;
    }
    text.parse().ok()
}

/// `0.67`: 1–3 digits, an optional fraction of 1–6 digits. Printed back in shortest form
/// (`0.670` → `0.67`).
pub fn parse_decimal(text: &str) -> Option<f64> {
    let (whole, fraction) = match text.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (text, None),
    };
    if !digits(whole, 3) || fraction.is_some_and(|f| !digits(f, 6)) {
        return None;
    }
    text.parse().ok()
}

/// A number in shortest decimal form, as the reference prints it (`0.6`, `2`).
pub fn print_number(x: f64) -> String {
    js::number(x)
}

/// How a reference names its song: `SONG~ARR@REV` in `muss` (the arrangement is part of the
/// address), `SONG@REV` in the song style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefStyle {
    /// `SONG~ARR@REV`.
    Arrangement,
    /// `SONG@REV`.
    Song,
}

fn is_rev(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `SONG[~ARR]@REV` without its context: the parts, when each has its shape.
fn ref_parts(text: &str) -> Option<(&str, Option<&str>, &str)> {
    // The slug and rev alphabets have neither `@` nor `~`: the first `@` ends the address.
    let (address, rev) = text.split_once('@')?;
    if !is_rev(rev) {
        return None;
    }
    let (song, arrangement) = match address.split_once('~') {
        Some((s, a)) => (s, Some(a)),
        None => (address, None),
    };
    if !is_slug(song) || arrangement.is_some_and(|a| !is_slug(a)) {
        return None;
    }
    Some((song, arrangement, rev))
}

fn ref_of(parts: (&str, Option<&str>, &str), style: RefStyle) -> Option<SongRef> {
    let (song, arrangement, rev) = parts;
    if arrangement.is_some() != (style == RefStyle::Arrangement) {
        return None;
    }
    Some(SongRef {
        song: song.into(),
        arrangement: arrangement.map(String::from),
        rev: rev.into(),
    })
}

/// `SONG~ARR@REV` or, in the song style, `SONG@REV`.
pub fn parse_song_ref(text: &str, style: RefStyle) -> Option<SongRef> {
    ref_of(ref_parts(text)?, style)
}

/// `SONG~ARR@REV`.
pub fn print_song_ref(r: &SongRef) -> String {
    match &r.arrangement {
        Some(a) => format!("{}~{}@{}", r.song, a, r.rev),
        None => format!("{}@{}", r.song, r.rev),
    }
}

/// `REF:SECTION#OCC/BAR`, `…/BAR*PASS`, `…+TICK`: occurrence from 1, bar from 0, a pass from 2, an
/// offset into the bar in ticks from 1.
pub fn parse_origin(text: &str, style: RefStyle) -> Option<SectionOrigin> {
    // The address has no `:`, the section no `#`.
    let (address, place) = text.split_once(':')?;
    let r = ref_of(ref_parts(address)?, style)?;
    let (section, numbers) = place.split_once('#')?;
    if !is_slug(section) {
        return None;
    }
    let (occurrence, rest) = numbers.split_once('/')?;
    let (rest, tick) = match rest.split_once('+') {
        Some((r, t)) => (r, Some(t)),
        None => (rest, None),
    };
    let (bar, pass) = match rest.split_once('*') {
        Some((b, p)) => (b, Some(p)),
        None => (rest, None),
    };
    if !digits(occurrence, 4)
        || !digits(bar, 4)
        || pass.is_some_and(|p| !digits(p, 2))
        || tick.is_some_and(|t| !digits(t, 6))
    {
        return None;
    }
    let occurrence: u32 = occurrence.parse().ok()?;
    let pass: Option<u32> = match pass {
        Some(p) => Some(p.parse().ok()?),
        None => None,
    };
    let tick: Option<u32> = match tick {
        Some(t) => Some(t.parse().ok()?),
        None => None,
    };
    if occurrence < 1 || pass.is_some_and(|p| p < 2) || tick == Some(0) {
        return None;
    }
    Some(SectionOrigin {
        song: r.song,
        arrangement: r.arrangement,
        rev: r.rev,
        section: section.into(),
        occurrence,
        bar: bar.parse().ok()?,
        pass,
        tick,
    })
}

/// `SONG~ARR@REV:SECTION#OCC/BAR[*PASS][+TICK]`.
pub fn print_origin(o: &SectionOrigin) -> String {
    let mut out = format!(
        "{}:{}#{}/{}",
        print_song_ref(&o.song_ref()),
        o.section,
        o.occurrence,
        o.bar
    );
    if let Some(p) = o.pass {
        out.push_str(&format!("*{p}"));
    }
    if let Some(t) = o.tick {
        out.push_str(&format!("+{t}"));
    }
    out
}

/// Optimal string alignment distance (a swap of neighbours is one edit), over UTF-16 code units as
/// the reference counts.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let mut d = alloc::vec![alloc::vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

/// Code points in `text` (a TAB is one, an emoji is one).
pub fn code_points(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitches() {
        let p = parse_pitch("F#3").unwrap();
        assert_eq!(print_pitch(p), "F#3");
        assert_eq!(print_pitch(parse_pitch("Bb-1").unwrap()), "Bb-1");
        assert_eq!(print_pitch(parse_pitch("C-0").unwrap()), "C0");
        for bad in [
            "H4", "c4", "C", "C10", "C#b4", "Cx4", "C###4", "C+4", "", "E2 ",
        ] {
            assert_eq!(parse_pitch(bad), None, "{bad}");
        }
    }

    #[test]
    fn meters_and_keys() {
        assert_eq!(parse_meter("6/8"), Some(Meter::new(6, 8)));
        for bad in ["6/7", "0/4", "65/4", "100/4", "4/4/4", "4", "/4", "4/"] {
            assert_eq!(parse_meter(bad), None, "{bad}");
        }
        let k = parse_key("F#\tminor").unwrap();
        assert_eq!(print_key(k), "F# minor");
        for bad in ["A", "Aminor", "A## minor", "a minor", "A minor ", "A Minor"] {
            assert_eq!(parse_key(bad), None, "{bad}");
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(parse_whole("007", 3), Some(7));
        assert_eq!(parse_whole("0007", 3), None);
        assert_eq!(parse_whole("-1", 3), None);
        assert_eq!(parse_whole("", 3), None);
        assert_eq!(
            parse_decimal("0.670").map(print_number).as_deref(),
            Some("0.67")
        );
        assert_eq!(parse_decimal("2.0").map(print_number).as_deref(), Some("2"));
        assert_eq!(parse_decimal("1."), None);
        assert_eq!(parse_decimal(".5"), None);
        assert_eq!(parse_decimal("1234"), None);
        assert_eq!(parse_decimal("1.1234567"), None);
    }

    #[test]
    fn slugs_and_names() {
        for good in ["a", "verse-2", "a-b-c", "0"] {
            assert!(is_slug(good), "{good}");
        }
        for bad in ["", "-a", "a-", "a--b", "A", "a_b", "é"] {
            assert!(!is_slug(bad), "{bad}");
        }
        assert!(is_name("x-acme"));
        assert!(is_name("a--"));
        assert!(!is_name("1a"));
        assert!(is_extension("x-acme-glide"));
        assert!(!is_extension("x-"));
    }

    #[test]
    fn references_and_origins() {
        let r = parse_song_ref("song~tab@abc123", RefStyle::Arrangement).unwrap();
        assert_eq!(print_song_ref(&r), "song~tab@abc123");
        assert_eq!(parse_song_ref("song@abc", RefStyle::Arrangement), None);
        assert_eq!(parse_song_ref("song~tab@abc", RefStyle::Song), None);
        assert!(parse_song_ref("song@abc", RefStyle::Song).is_some());
        assert_eq!(parse_song_ref("song@ABC", RefStyle::Song), None);
        let o = parse_origin("s~a@ff:verse#2/3*2+10", RefStyle::Arrangement).unwrap();
        assert_eq!(print_origin(&o), "s~a@ff:verse#2/3*2+10");
        for bad in [
            "s~a@ff:verse#0/3",
            "s~a@ff:verse#1/3*1",
            "s~a@ff:verse#1/3+0",
            "s~a@ff:verse#1/3*100",
            "s~a@ff:verse#12345/3",
            "s~a@ff:verse#1/3+1234567",
            "s~a@ff:verse#1",
            "s~a@ff:Verse#1/0",
            "s~a@ff:verse#1/0+1*2",
        ] {
            assert_eq!(parse_origin(bad, RefStyle::Arrangement), None, "{bad}");
        }
    }

    #[test]
    fn edit_distances() {
        assert_eq!(edit_distance("sectoin", "section"), 1);
        assert_eq!(edit_distance("arangement", "arrangement"), 1);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("ca", "abc"), 3);
    }
}
