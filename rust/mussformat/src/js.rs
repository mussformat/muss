//! Small helpers that reproduce the observable behaviour of the JavaScript operations the reference
//! reader relies on (string trimming, `Math.min`/`Math.max` on NaN, floor division).

/// Whether `c` is whitespace to `String.prototype.trim`: the ECMAScript `WhiteSpace` and
/// `LineTerminator` sets. Unlike `char::is_whitespace` it includes U+FEFF and excludes U+0085.
pub(crate) fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{2000}'..='\u{200A}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// `String.prototype.trim`.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// The length of `text` in UTF-16 code units (`String.prototype.length`).
pub(crate) fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The length of `text` in code points.
pub(crate) fn chars_len(text: &str) -> usize {
    text.chars().count()
}

/// The byte index of the first `units` UTF-16 code units of `text` (`text.slice(0, units)`), or
/// `None` when that would split a surrogate pair or run past the end.
pub(crate) fn utf16_prefix(text: &str, units: usize) -> Option<usize> {
    let mut seen = 0;
    for (index, c) in text.char_indices() {
        if seen == units {
            return Some(index);
        }
        seen += c.len_utf16();
        if seen > units {
            return None;
        }
    }
    (seen == units).then_some(text.len())
}

/// `Math.min(a, b)`: NaN wins.
pub(crate) fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// 2^52: from here on every finite `f64` is an integer.
const INTEGRAL: f64 = 4_503_599_627_370_496.0;

/// `Math.floor`, without the standard library (`core` has no float rounding).
pub(crate) fn floor(x: f64) -> f64 {
    // NaN, infinities, ±0 and values that are already integers stay as they are.
    if x.is_nan() || x == 0.0 || x.abs() >= INTEGRAL {
        return x;
    }
    // Exact: |x| < 2^52 fits an i64, and the conversion truncates toward zero.
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

/// `Math.round`: the nearest integer, ties toward +∞ (`Math.round(-2.5)` is −2).
pub(crate) fn round(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 || x.abs() >= INTEGRAL {
        return x;
    }
    let f = floor(x);
    // Exact: the fractional part of a double below 2^52 is representable.
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.floor(a / b)` on integers, for any sign of `b`; `None` when `b` is 0.
pub(crate) fn floor_div(a: i64, b: i64) -> Option<i128> {
    if b == 0 {
        return None;
    }
    let (a, b) = (i128::from(a), i128::from(b));
    let q = a / b;
    Some(if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_like_javascript() {
        assert_eq!(trim("\u{FEFF} Em\u{3000}"), "Em");
        assert_eq!(trim("\u{0085}Em"), "\u{0085}Em");
    }

    #[test]
    fn utf16_lengths_and_prefixes() {
        assert_eq!(utf16_len("a\u{1D12A}"), 3);
        assert_eq!(chars_len("a\u{1D12A}"), 2);
        assert_eq!(utf16_prefix("a\u{1D12A}", 1), Some(1));
        assert_eq!(utf16_prefix("a\u{1D12A}", 2), None);
        assert_eq!(utf16_prefix("a\u{1D12A}", 3), Some(5));
        assert_eq!(utf16_prefix("a", 2), None);
    }

    #[test]
    fn floor_division() {
        assert_eq!(floor_div(-1, 2), Some(-1));
        assert_eq!(floor_div(1, -2), Some(-1));
        assert_eq!(floor_div(4, 2), Some(2));
        assert_eq!(floor_div(1, 0), None);
        assert_eq!(floor_div(i64::MIN, -1), Some(-i128::from(i64::MIN)));
    }

    #[test]
    fn floor_and_round_like_javascript() {
        for (x, f, r) in [
            (0.3, 0.0, 0.0),
            (-0.5, -1.0, 0.0),
            (-2.5, -3.0, -2.0),
            (2.5, 2.0, 3.0),
            (0.49999999999999994, 0.0, 0.0),
            (65.00000000000001, 65.0, 65.0),
            (89.99999999999999, 89.0, 90.0),
            (1e300, 1e300, 1e300),
            (-7.0, -7.0, -7.0),
        ] {
            assert_eq!(floor(x), f, "floor {x}");
            assert_eq!(round(x), r, "round {x}");
        }
        assert!(floor(-0.0).is_sign_negative());
        assert!(floor(f64::NAN).is_nan());
        assert_eq!(floor(f64::NEG_INFINITY), f64::NEG_INFINITY);
    }

    #[test]
    fn min_propagates_nan() {
        assert!(min(f64::NAN, 1.0).is_nan());
        assert_eq!(min(f64::INFINITY, 1.0), 1.0);
    }
}
