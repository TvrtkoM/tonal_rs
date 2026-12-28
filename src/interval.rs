//! Create and manipulate music intervals.
//!
//! An interval is written as a number plus a quality, e.g. `"5P"` (perfect
//! fifth) or `"3M"` (major third). Use [`get`] for all properties, the
//! shorthand accessors for individual ones, and [`add`]/[`subtract`] for
//! interval arithmetic.

use crate::{
    pitch::{NoteCoordinates, Pitch, PitchCoordinates},
    pitch_interval::{IntervalType, IntoInterval, Quality, coord_to_interval},
};

const INTERVALS: [&str; 7] = ["1P", "2M", "3M", "4P", "5P", "6m", "7m"];

/// The names of the intervals within a major scale
/// (`["1P", "2M", "3M", "4P", "5P", "6m", "7m"]`).
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::names(), ["1P", "2M", "3M", "4P", "5P", "6m", "7m"]);
/// ```
pub fn names() -> [&'static str; 7] {
    INTERVALS
}

/// Get an [`Interval`](crate::pitch_interval::Interval) with all of its
/// properties from a name.
///
/// Returns `None` for an invalid interval.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::get("5P").unwrap().parts().semitones, 7);
/// assert!(interval::get("nope").is_none());
/// ```
pub use crate::pitch_interval::interval as get;

/// Get the canonical interval name.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::name("d5").as_deref(), Some("5d"));
/// assert_eq!(interval::name("nope"), None);
/// ```
pub fn name(name: &str) -> Option<String> {
    name.into_interval().map(|i| i.name)
}

/// Get the number of semitones an interval spans.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::semitones("5P"), Some(7));
/// assert_eq!(interval::semitones("nope"), None);
/// ```
pub fn semitones(name: &str) -> Option<i32> {
    name.into_interval().map(|i| i.semitones)
}

/// Get the interval quality (`"P"`, `"m"`, `"M"`, `"d"`, `"A"`, …).
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::quality("d5").as_deref(), Some("d"));
/// assert_eq!(interval::quality("5P").as_deref(), Some("P"));
/// ```
pub fn quality(name: &str) -> Option<String> {
    name.into_interval().map(|i| i.q.to_string())
}

/// Get the interval number.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::num("d5"), Some(5));
/// assert_eq!(interval::num("nope"), None);
/// ```
pub fn num(name: &str) -> Option<i32> {
    name.into_interval().map(|i| i.num)
}

/// Simplify an interval, reducing it below an octave.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::simplify("9M").as_deref(), Some("2M"));
/// assert_eq!(interval::simplify("2M").as_deref(), Some("2M"));
/// ```
pub fn simplify(name: &str) -> Option<String> {
    name.into_interval().map(|i| format!("{}{}", i.simple, i.q))
}

/// Get the inversion of an interval.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::invert("3M").as_deref(), Some("6m"));
/// assert_eq!(interval::invert("2m").as_deref(), Some("7M"));
/// ```
pub fn invert(name: &str) -> Option<String> {
    let i = name.into_interval()?;

    let step = (7 - i.step).rem_euclid(7);
    let alt = if i.kind == IntervalType::Perfectable {
        -i.alt
    } else {
        -(i.alt + 1)
    };

    let res = Pitch {
        step,
        alt,
        oct: Some(i.oct),
        dir: Some(i.dir),
    }
    .into_interval()?;

    Some(res.name)
}

/// How consonant an interval is, by its textbook category.
///
/// Returned by [`consonance`]. Its `Display` prints tonal's string
/// (`"perfect"`, `"imperfect"` or `"dissonant"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Consonance {
    /// A perfect unison, fifth or octave (and the fourth with
    /// [`ConsonanceOptions::consonant_fourth`]), in any octave.
    Perfect,
    /// A major or minor third or sixth, in any octave.
    Imperfect,
    /// Every other interval.
    Dissonant,
}

impl std::fmt::Display for Consonance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Consonance::Perfect => "perfect",
            Consonance::Imperfect => "imperfect",
            Consonance::Dissonant => "dissonant",
        })
    }
}

/// Options for [`consonance`] and [`is_consonant`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ConsonanceOptions {
    /// Count the perfect fourth as a perfect consonance, as in harmony
    /// between upper voices. Default `false`: a dissonance, as in
    /// counterpoint.
    pub consonant_fourth: bool,
}

/// Get the consonance of an interval, or `None` for an invalid interval.
///
/// The spelling decides, not the sound: `4d` sounds like a major third but is
/// dissonant. The direction and the octaves don't matter.
///
/// ```rust
/// use tonal_rs::interval::{self, Consonance, ConsonanceOptions};
/// let default = ConsonanceOptions::default();
/// assert_eq!(interval::consonance("5P", default), Some(Consonance::Perfect));
/// assert_eq!(interval::consonance("-10m", default), Some(Consonance::Imperfect));
/// assert_eq!(interval::consonance("4P", default), Some(Consonance::Dissonant));
/// let fourth = ConsonanceOptions { consonant_fourth: true };
/// assert_eq!(interval::consonance("4P", fourth), Some(Consonance::Perfect));
/// assert_eq!(interval::consonance("x", default), None);
/// ```
pub fn consonance(name: &str, options: ConsonanceOptions) -> Option<Consonance> {
    let i = name.into_interval()?;
    let simple = (i.num.abs() - 1) % 7 + 1;
    Some(match i.q {
        Quality::Perfect if simple == 1 || simple == 5 => Consonance::Perfect,
        Quality::Perfect if simple == 4 && options.consonant_fourth => Consonance::Perfect,
        Quality::Major | Quality::Minor if simple == 3 || simple == 6 => Consonance::Imperfect,
        _ => Consonance::Dissonant,
    })
}

/// Whether an interval is a perfect or imperfect consonance (see
/// [`consonance`]). Invalid intervals are not consonant.
///
/// ```rust
/// use tonal_rs::interval::{self, ConsonanceOptions};
/// assert!(interval::is_consonant("6m", ConsonanceOptions::default()));
/// assert!(!interval::is_consonant("7M", ConsonanceOptions::default()));
/// assert!(!interval::is_consonant("x", ConsonanceOptions::default()));
/// ```
pub fn is_consonant(name: &str, options: ConsonanceOptions) -> bool {
    matches!(
        consonance(name, options),
        Some(Consonance::Perfect | Consonance::Imperfect)
    )
}

const IN: [i32; 12] = [1, 2, 2, 3, 3, 4, 5, 5, 6, 6, 7, 7];
const IQ: [char; 12] = ['P', 'm', 'M', 'm', 'M', 'P', 'd', 'P', 'm', 'M', 'm', 'M'];

/// Get an interval name from a number of semitones.
///
/// Negative values give descending intervals.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::from_semitones(7), "5P");
/// assert_eq!(interval::from_semitones(-7), "-5P");
/// ```
pub fn from_semitones(semitones: i32) -> String {
    let d = if semitones < 0 { -1 } else { 1 };
    let n = semitones.abs();
    let c = n.rem_euclid(12) as usize;
    let o = n.div_euclid(12);

    format!("{}{}", d * (IN[c] + 7 * o), IQ[c])
}

/// Get the interval distance between two notes.
///
/// Returns an empty string if either note is invalid.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::dist("C4", "G4"), "5P");
/// assert_eq!(interval::dist("one", "two"), "");
/// ```
pub use crate::pitch_distance::distance as dist;

/// Add two intervals.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::add("3m", "5P").as_deref(), Some("7m"));
/// assert_eq!(interval::add("nope", "5P"), None);
/// ```
pub fn add(a: &str, b: &str) -> Option<String> {
    combinator(a, b, |a, b| NoteCoordinates(a.0 + b.0, a.1 + b.1))
}

/// Subtract the second interval from the first.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::subtract("5P", "3M").as_deref(), Some("3m"));
/// assert_eq!(interval::subtract("3M", "5P").as_deref(), Some("-3m"));
/// ```
pub fn subtract(a: &str, b: &str) -> Option<String> {
    combinator(a, b, |a, b| NoteCoordinates(a.0 - b.0, a.1 - b.1))
}

/// Partially apply [`add`], returning a function that adds `interval` to any
/// other interval.
///
/// ```rust
/// use tonal_rs::interval;
/// let add_fifth = interval::add_to("5P");
/// assert_eq!(add_fifth("3M").as_deref(), Some("7M"));
/// assert_eq!(add_fifth("1P").as_deref(), Some("5P"));
/// ```
pub fn add_to(interval: &str) -> impl Fn(&str) -> Option<String> {
    move |other| add(interval, other)
}

/// Transpose an interval by a number of perfect fifths.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::transpose_fifths("4P", 1).as_deref(), Some("8P"));
/// assert_eq!(interval::transpose_fifths("1P", 1).as_deref(), Some("5P"));
/// ```
pub fn transpose_fifths(interval: &str, fifths: i32) -> Option<String> {
    let ivl = interval.into_interval()?;

    let (n_fifths, n_octs) = ivl.coord.into();

    let new_coord = NoteCoordinates(n_fifths.checked_add(fifths)?, n_octs);
    let pitch_coord = PitchCoordinates::Note(new_coord);

    Some(coord_to_interval(&pitch_coord, false)?.name)
}

fn combinator(
    a: &str,
    b: &str,
    f: impl Fn(NoteCoordinates, NoteCoordinates) -> NoteCoordinates,
) -> Option<String> {
    let coord_a = a.into_interval()?.coord;
    let coord_b = b.into_interval()?.coord;
    let coord = f(coord_a, coord_b);

    let pitch_coord = PitchCoordinates::Note(coord);

    Some(coord_to_interval(&pitch_coord, false)?.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::{Direction, NoteCoordinates};
    use crate::pitch_interval::Quality;

    fn map_str(input: &str, f: impl Fn(&str) -> Option<String>) -> Vec<String> {
        input.split(' ').map(|n| f(n).unwrap()).collect()
    }

    #[test]
    fn test_properties() {
        let p = get("P4").unwrap();
        let parts = p.parts();
        assert_eq!(parts.step, 3);
        assert_eq!(parts.alt, 0);
        assert_eq!(parts.oct, 0);
        assert_eq!(parts.dir, Direction::Up);
        assert_eq!(parts.name, "4P");
        assert_eq!(parts.num, 4);
        assert_eq!(parts.q, Quality::Perfect);
        assert_eq!(parts.kind, IntervalType::Perfectable);
        assert_eq!(parts.simple, 4);
        assert_eq!(parts.semitones, 5);
        assert_eq!(parts.chroma, 5);
        assert_eq!(parts.coord, NoteCoordinates(-1, 1));
    }

    #[test]
    fn test_shorthand_properties() {
        assert_eq!(name("d5"), Some("5d".to_string()));
        assert_eq!(num("d5"), Some(5));
        assert_eq!(quality("d5"), Some("d".to_string()));
        assert_eq!(semitones("d5"), Some(6));
    }

    #[test]
    fn test_distance() {
        assert_eq!(dist("C4", "G4"), "5P");
    }

    #[test]
    fn test_names() {
        assert_eq!(names(), ["1P", "2M", "3M", "4P", "5P", "6m", "7m"]);
    }

    #[test]
    fn test_simplify_intervals() {
        assert_eq!(
            map_str("1P 2M 3M 4P 5P 6M 7M", simplify),
            ["1P", "2M", "3M", "4P", "5P", "6M", "7M"]
        );
        assert_eq!(
            map_str("8P 9M 10M 11P 12P 13M 14M", simplify),
            ["8P", "2M", "3M", "4P", "5P", "6M", "7M"]
        );
        assert_eq!(
            map_str("1d 1P 1A 8d 8P 8A 15d 15P 15A", simplify),
            ["1d", "1P", "1A", "8d", "8P", "8A", "1d", "1P", "1A"]
        );
        assert_eq!(
            map_str("-1P -2M -3M -4P -5P -6M -7M", simplify),
            ["-1P", "-2M", "-3M", "-4P", "-5P", "-6M", "-7M"]
        );
        assert_eq!(
            map_str("-8P -9M -10M -11P -12P -13M -14M", simplify),
            ["-8P", "-2M", "-3M", "-4P", "-5P", "-6M", "-7M"]
        );
    }

    #[test]
    fn test_invert_intervals() {
        assert_eq!(
            map_str("1P 2M 3M 4P 5P 6M 7M", invert),
            ["1P", "7m", "6m", "5P", "4P", "3m", "2m"]
        );
        assert_eq!(
            map_str("1d 2m 3m 4d 5d 6m 7m", invert),
            ["1A", "7M", "6M", "5A", "4A", "3M", "2M"]
        );
        assert_eq!(
            map_str("1A 2A 3A 4A 5A 6A 7A", invert),
            ["1d", "7d", "6d", "5d", "4d", "3d", "2d"]
        );
        assert_eq!(
            map_str("-1P -2M -3M -4P -5P -6M -7M", invert),
            ["-1P", "-7m", "-6m", "-5P", "-4P", "-3m", "-2m"]
        );
        assert_eq!(
            map_str("8P 9M 10M 11P 12P 13M 14M", invert),
            ["8P", "14m", "13m", "12P", "11P", "10m", "9m"]
        );
    }

    #[test]
    fn test_huge_intervals_are_not_valid() {
        let a256 = format!("1{}", "A".repeat(256));
        assert_eq!(
            name(&format!("1{}", "A".repeat(255))).map(|n| n.len()),
            Some(256)
        );
        assert_eq!(name(&a256), None);
        assert_eq!(name(&format!("{}5", "d".repeat(256))), None);
        assert_eq!(name("99999999999P"), None);
        assert_eq!(name("-2147483648P"), None);
        assert_eq!(name("2000000000P"), None);
        let a254 = format!("1{}", "A".repeat(254));
        assert_eq!(add(&a254, "1A"), Some(format!("1{}", "A".repeat(255))));
        assert_eq!(add(&a254, "1AA"), None);
        assert_eq!(transpose_fifths("5P", i32::MAX), None);
    }

    #[test]
    fn test_any_number_of_augmented_or_diminished() {
        assert_eq!(semitones("4AAAAA"), Some(10));
        assert_eq!(name("AAAAA4").as_deref(), Some("4AAAAA"));
        assert_eq!(name("ddd5").as_deref(), Some("5ddd"));
        assert_eq!(semitones("-5ddddd"), Some(-2));
        assert_eq!(add("4AAAA", "1A").as_deref(), Some("4AAAAA"));
    }

    #[test]
    fn test_from_semitones() {
        let map_semis =
            |semis: &[i32]| -> Vec<String> { semis.iter().map(|s| from_semitones(*s)).collect() };
        assert_eq!(
            map_semis(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
            [
                "1P", "2m", "2M", "3m", "3M", "4P", "5d", "5P", "6m", "6M", "7m", "7M"
            ]
        );
        assert_eq!(
            map_semis(&[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]),
            [
                "8P", "9m", "9M", "10m", "10M", "11P", "12d", "12P", "13m", "13M", "14m", "14M"
            ]
        );
        assert_eq!(
            map_semis(&[0, -1, -2, -3, -4, -5, -6, -7, -8, -9, -10, -11]),
            [
                "1P", "-2m", "-2M", "-3m", "-3M", "-4P", "-5d", "-5P", "-6m", "-6M", "-7m", "-7M"
            ]
        );
        assert_eq!(
            map_semis(&[-12, -13, -14, -15, -16, -17, -18, -19, -20, -21, -22, -23]),
            [
                "-8P", "-9m", "-9M", "-10m", "-10M", "-11P", "-12d", "-12P", "-13m", "-13M",
                "-14m", "-14M"
            ]
        );
    }

    #[test]
    fn test_add() {
        assert_eq!(add("3m", "5P"), Some("7m".to_string()));
        let from_fifth: Vec<String> = names().iter().map(|n| add("5P", n).unwrap()).collect();
        assert_eq!(from_fifth, ["5P", "6M", "7M", "8P", "9M", "10m", "11P"]);
        let via_add_to: Vec<String> = names().iter().map(|n| add_to("5P")(n).unwrap()).collect();
        assert_eq!(via_add_to, ["5P", "6M", "7M", "8P", "9M", "10m", "11P"]);
    }

    #[test]
    fn test_subtract() {
        assert_eq!(subtract("5P", "3M"), Some("3m".to_string()));
        assert_eq!(subtract("3M", "5P"), Some("-3m".to_string()));
        let subs: Vec<String> = names().iter().map(|n| subtract("5P", n).unwrap()).collect();
        assert_eq!(subs, ["5P", "4P", "3m", "2M", "1P", "-2m", "-3m"]);
    }

    // Every interval up to two octaves, with qualities from dd to AA, up and
    // down.
    fn all_intervals() -> Vec<String> {
        let ascending: Vec<String> = (1..=15)
            .flat_map(|num| {
                let qs: &[&str] = if [1, 4, 5, 8, 11, 12, 15].contains(&num) {
                    &["dd", "d", "P", "A", "AA"]
                } else {
                    &["dd", "d", "m", "M", "A", "AA"]
                };
                qs.iter().map(move |q| format!("{num}{q}"))
            })
            .collect();
        let descending = ascending.iter().map(|i| format!("-{i}"));
        ascending.clone().into_iter().chain(descending).collect()
    }

    #[test]
    fn test_consonance_textbook_categories() {
        let default = ConsonanceOptions::default();
        let perfect = ["1P", "5P", "8P", "12P", "15P"];
        let imperfect = ["3m", "3M", "6m", "6M", "10m", "10M", "13m", "13M"];
        for i in all_intervals() {
            let unsigned = i.trim_start_matches('-');
            let expected = if perfect.contains(&unsigned) {
                Consonance::Perfect
            } else if imperfect.contains(&unsigned) {
                Consonance::Imperfect
            } else {
                Consonance::Dissonant
            };
            assert_eq!(consonance(&i, default), Some(expected), "{i}");
            assert_eq!(
                is_consonant(&i, default),
                expected != Consonance::Dissonant,
                "{i}"
            );
        }
    }

    #[test]
    fn test_consonance_fourth() {
        let default = ConsonanceOptions::default();
        let options = ConsonanceOptions {
            consonant_fourth: true,
        };
        assert_eq!(consonance("4P", default), Some(Consonance::Dissonant));
        assert_eq!(consonance("4P", options), Some(Consonance::Perfect));
        assert_eq!(consonance("-11P", options), Some(Consonance::Perfect));
        assert!(is_consonant("4P", options));
        assert_eq!(consonance("4A", options), Some(Consonance::Dissonant));
        assert_eq!(consonance("4d", options), Some(Consonance::Dissonant));
        for i in all_intervals() {
            let is_fourth = ["4P", "11P"].contains(&i.trim_start_matches('-'));
            let expected = if is_fourth {
                Some(Consonance::Perfect)
            } else {
                consonance(&i, default)
            };
            assert_eq!(consonance(&i, options), expected, "{i}");
        }
    }

    #[test]
    fn test_consonance_spelling_decides() {
        let c = |i: &str| consonance(i, ConsonanceOptions::default()).unwrap();
        use Consonance::*;
        assert_eq!(c("4d"), Dissonant);
        assert_eq!(c("3M"), Imperfect);
        assert_eq!(c("5A"), Dissonant);
        assert_eq!(c("6m"), Imperfect);
        assert_eq!(c("2A"), Dissonant);
        assert_eq!(c("3m"), Imperfect);
        assert_eq!(c("7d"), Dissonant);
        assert_eq!(c("6M"), Imperfect);
        assert_eq!(c("8d"), Dissonant);
        assert_eq!(c("1A"), Dissonant);
    }

    #[test]
    fn test_consonance_other_notations() {
        let c = |i: &str| consonance(i, ConsonanceOptions::default());
        assert_eq!(c("P5"), Some(Consonance::Perfect));
        assert_eq!(c("M10"), Some(Consonance::Imperfect));
        assert_eq!(c("22P"), Some(Consonance::Perfect));
        assert_eq!(c("17M"), Some(Consonance::Imperfect));
        assert_eq!(c(&dist("C4", "F3")), Some(Consonance::Perfect));
    }

    #[test]
    fn test_consonance_invalid() {
        for i in ["", "blah", "3P"] {
            assert_eq!(consonance(i, ConsonanceOptions::default()), None);
            assert!(!is_consonant(i, ConsonanceOptions::default()));
        }
    }

    #[test]
    fn test_consonance_display() {
        assert_eq!(Consonance::Perfect.to_string(), "perfect");
        assert_eq!(Consonance::Imperfect.to_string(), "imperfect");
        assert_eq!(Consonance::Dissonant.to_string(), "dissonant");
    }

    #[test]
    fn test_transpose_fifths() {
        assert_eq!(transpose_fifths("4P", 1), Some("8P".to_string()));
        let up: Vec<String> = [0, 1, 2, 3, 4]
            .iter()
            .map(|f| transpose_fifths("1P", *f).unwrap())
            .collect();
        assert_eq!(up, ["1P", "5P", "9M", "13M", "17M"]);
        let down: Vec<String> = [0, -1, -2, -3, -4]
            .iter()
            .map(|f| transpose_fifths("1P", *f).unwrap())
            .collect();
        assert_eq!(down, ["1P", "-5P", "-9M", "-13M", "-17M"]);
    }
}
