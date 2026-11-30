//! Chord degree names: an optional accidental and a number, measured from the
//! root of the chord as in chord symbols: `"1"`, `"b3"`, `"3"`, `"4"`, `"b5"`,
//! `"5"`, `"#5"`, `"6"`, `"bb7"`, `"b7"`, `"7"`, `"b9"`, `"9"`, `"#9"`, `"11"`,
//! `"#11"`, `"b13"`, `"13"`.
//!
//! The 2nd, 4th and 6th and the 9th, 11th and 13th are different degrees: a
//! chord tone is named after its interval in the chord type, so the 6 of `C6`
//! is `"6"` and the 13 of `C13` is `"13"`.

use crate::pitch::Direction;
use crate::pitch_interval::interval;

// The extensions keep their number. Every other interval is reduced to the
// first octave (the 10th of the quartal chord is its "b3").
fn degree_number(num: i32) -> i32 {
    if matches!(num, 9 | 11 | 13) {
        num
    } else {
        (num - 1) % 7 + 1
    }
}

/// The degree name of an interval of a chord type (`"7m"` is `"b7"`), or `""`
/// for an invalid or descending interval.
pub(crate) fn interval_to_degree(ivl: &str) -> String {
    let Some(i) = interval(ivl) else {
        return String::new();
    };
    if i.dir == Direction::Down {
        return String::new();
    }
    let acc = if i.alt < 0 { "b" } else { "#" }.repeat(i.alt.unsigned_abs() as usize);
    format!("{acc}{}", degree_number(i.num))
}

// The alteration and number of a degree name: only flats or only sharps,
// then a number that doesn't start with 0
fn parse_degree(degree: &str) -> Option<(i32, i32)> {
    let digits = degree.trim_start_matches(['b', '#']);
    let acc = &degree[..degree.len() - digits.len()];
    let flats = acc.chars().all(|c| c == 'b');
    let sharps = acc.chars().all(|c| c == '#');
    if !(flats || sharps)
        || digits.is_empty()
        || digits.starts_with('0')
        || !digits.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let num = digits.parse::<i32>().ok()?;
    let alt = if flats {
        -(acc.len() as i32)
    } else {
        acc.len() as i32
    };
    Some((alt, num))
}

/// The interval of a degree name (`"b7"` is `"7m"`), or `""` if it isn't one.
pub(crate) fn degree_to_interval(degree: &str) -> String {
    let Some((alt, num)) = parse_degree(degree) else {
        return String::new();
    };
    let perfectable = matches!((num - 1) % 7 + 1, 1 | 4 | 5);
    let n = alt.unsigned_abs() as usize;
    let quality = match (perfectable, alt) {
        (_, a) if a > 0 => "A".repeat(n),
        (true, 0) => "P".to_string(),
        (true, _) => "d".repeat(n),
        (false, 0) => "M".to_string(),
        (false, -1) => "m".to_string(),
        (false, _) => "d".repeat(n - 1),
    };
    format!("{num}{quality}")
}

/// The number of a degree name, without its accidentals.
pub(crate) fn degree_num(degree: &str) -> Option<i32> {
    parse_degree(degree).map(|(_, num)| num)
}

// The most probable degree of a note that isn't a chord tone, by its distance
// in semitones from the root. Some depend on the chord (see below).
const PROBABLE: [&str; 12] = [
    "1", "b9", "9", "b3", "3", "11", "#11", "5", "b13", "13", "b7", "7",
];

/// The most probable degree of a note that isn't a chord tone. A minor third
/// is `"#9"` over a major third, a fourth is `"4"` in a chord without third and
/// a major sixth is `"6"` in a chord without seventh.
pub(crate) fn probable_degree(semitones: i32, degrees: &[String]) -> String {
    let has = |num: i32| degrees.iter().any(|d| degree_num(d) == Some(num));
    let s = semitones.rem_euclid(12);
    let degree = if s == 3 && degrees.iter().any(|d| d == "3") {
        "#9"
    } else if s == 5 && !has(3) {
        "4"
    } else if s == 9 && !has(7) {
        "6"
    } else {
        PROBABLE[s as usize]
    };
    degree.to_string()
}

/// Sort the degrees of a chord by how much they define it:
///
/// 1. the third, or for chords without third the 4th, 2nd or 11th that
///    replaces it
/// 2. the seventh, or the 6th for chords without seventh
/// 3. the fifth, if it's altered
/// 4. the extension that names the chord (the highest one), then the altered
///    extensions
/// 5. the root
/// 6. the other extensions, implied by the one that names the chord
/// 7. the fifth, if it's natural
pub(crate) fn sort_by_importance(degrees: &[String]) -> Vec<String> {
    let find = |nums: &[i32]| -> Option<&String> {
        nums.iter()
            .find_map(|&num| degrees.iter().find(|d| degree_num(d) == Some(num)))
    };
    let third = find(&[3, 4, 2, 11]);
    let fifth = find(&[5]);
    let seventh = find(&[7, 6]);
    let root = find(&[1]);
    let is = |d: &String, part: Option<&String>| part == Some(d);
    let extensions: Vec<&String> = degrees
        .iter()
        .filter(|d| !is(d, third) && !is(d, fifth) && !is(d, seventh) && !is(d, root))
        .collect();
    let num = |d: &String| degree_num(d).unwrap_or(0);
    let named = extensions
        .iter()
        .fold(None, |top: Option<&String>, d| match top {
            Some(t) if num(d) <= num(t) => top,
            _ => Some(d),
        });
    let is_altered = |d: &String| d.starts_with(['b', '#']);
    let others = || extensions.iter().copied().filter(|d| Some(*d) != named);
    let natural_fifth = fifth.filter(|f| *f == "5");
    let altered_fifth = fifth.filter(|f| *f != "5");

    [third, seventh, altered_fifth, named]
        .into_iter()
        .flatten()
        .chain(others().filter(|d| is_altered(d)))
        .chain(root)
        .chain(others().filter(|d| !is_altered(d)))
        .chain(natural_fifth)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn test_interval_to_degree() {
        let degrees: Vec<String> = [
            "1P", "3m", "5d", "7d", "9m", "10m", "11A", "13M", "8P", "4A",
        ]
        .iter()
        .map(|i| interval_to_degree(i))
        .collect();
        assert_eq!(degrees, w("1 b3 b5 bb7 b9 b3 #11 13 1 #4"));
        assert_eq!(interval_to_degree("-3M"), "");
        assert_eq!(interval_to_degree("x"), "");
    }

    #[test]
    fn test_degree_to_interval() {
        let ivls: Vec<String> = w("1 b3 3 #4 b5 5 #5 bb7 b7 7 b9 #9 11 #11 b13 13 8")
            .iter()
            .map(|d| degree_to_interval(d))
            .collect();
        assert_eq!(
            ivls,
            w("1P 3m 3M 4A 5d 5P 5A 7d 7m 7M 9m 9A 11P 11A 13m 13M 8P")
        );
        for invalid in ["", "x", "0", "b#3", "3b", "03"] {
            assert_eq!(degree_to_interval(invalid), "", "{invalid}");
        }
        assert_eq!(degree_num("#11"), Some(11));
        assert_eq!(degree_num("x"), None);
    }

    #[test]
    fn test_probable_degree() {
        assert_eq!(probable_degree(3, &w("1 3 5")), "#9");
        assert_eq!(probable_degree(3, &w("1 b3 5")), "b3");
        assert_eq!(probable_degree(5, &w("1 4 5")), "4");
        assert_eq!(probable_degree(5, &w("1 3 5")), "11");
        assert_eq!(probable_degree(9, &w("1 3 5")), "6");
        assert_eq!(probable_degree(9, &w("1 3 5 b7")), "13");
        assert_eq!(probable_degree(-1, &w("1 3 5")), "7");
    }

    #[test]
    fn test_sort_by_importance() {
        assert_eq!(sort_by_importance(&w("1 3 5 b7 9 13")), w("3 b7 13 1 9 5"));
        assert_eq!(sort_by_importance(&w("1 b3 b5 b7")), w("b3 b7 b5 1"));
        assert_eq!(sort_by_importance(&[]), Vec::<String>::new());
    }
}
