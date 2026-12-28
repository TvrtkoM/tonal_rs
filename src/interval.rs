//! Create and manipulate music intervals.
//!
//! An interval is written as a number plus a quality, e.g. `"5P"` (perfect
//! fifth) or `"3M"` (major third). Use [`get`] for all properties, the
//! shorthand accessors for individual ones, and [`add`]/[`subtract`] for
//! interval arithmetic.
//!
//! Interval arithmetic follows the letters: the letter steps of the result
//! decide its number and direction, even when the sound goes the other way
//! (`subtract("2d", "1A")` is `2dd`). Only a unison takes its direction from
//! the sound (`subtract("1P", "1A")` is `-1A`).

use crate::{
    pitch::{Direction, NoteCoordinates, Pitch, PitchCoordinates},
    pitch_interval::{
        IntervalType, IntoInterval, Quality, coord_to_interval, pitch_class_interval,
    },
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

/// Simplify an interval, reducing it to an octave or less and keeping its
/// direction.
///
/// An octave stays an octave, however many octaves it spans: only a unison
/// simplifies to a unison.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::simplify("9M").as_deref(), Some("2M"));
/// assert_eq!(interval::simplify("2M").as_deref(), Some("2M"));
/// assert_eq!(interval::simplify("15P").as_deref(), Some("8P"));
/// assert_eq!(interval::simplify("-9M").as_deref(), Some("-2M"));
/// ```
pub fn simplify(name: &str) -> Option<String> {
    name.into_interval().map(|i| format!("{}{}", i.simple, i.q))
}

/// Get the inversion of an interval: the interval that completes it to an
/// octave, keeping its direction.
///
/// Compound intervals are simplified first. A unison inverts to an octave and
/// an octave to a unison.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::invert("3M").as_deref(), Some("6m"));
/// assert_eq!(interval::invert("2m").as_deref(), Some("7M"));
/// assert_eq!(interval::invert("1P").as_deref(), Some("8P"));
/// assert_eq!(interval::invert("9M").as_deref(), Some("7m"));
/// assert_eq!(interval::invert("-10m").as_deref(), Some("-6M"));
/// ```
pub fn invert(name: &str) -> Option<String> {
    let i = name.into_interval()?;

    let inverted = 9 - i.simple.abs();
    let (step, oct) = if inverted == 8 {
        (0, 1)
    } else {
        ((inverted - 1) as usize, 0)
    };
    let alt = if i.kind == IntervalType::Perfectable {
        -i.alt
    } else {
        -(i.alt + 1)
    };

    let res = Pitch {
        step,
        alt,
        oct: Some(oct),
        dir: Some(i.dir),
    }
    .into_interval()?;

    Some(res.name)
}

/// Get the interval between the pitch classes of an interval: a simple
/// interval, ascending by letter, as the distance between two pitch classes.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::pitch_class("10M").as_deref(), Some("3M"));
/// assert_eq!(interval::pitch_class("-3M").as_deref(), Some("6m"));
/// assert_eq!(interval::pitch_class("-1A").as_deref(), Some("1d"));
/// assert_eq!(interval::pitch_class("x"), None);
/// ```
pub fn pitch_class(name: &str) -> Option<String> {
    let i = name.into_interval()?;
    Some(pitch_class_interval(i.coord.0)?.name)
}

/// Get the interval that goes the same way in the opposite direction.
///
/// A unison is named in the direction of its sound: `1d` (one semitone down)
/// negates to `1A`.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::negate("3M").as_deref(), Some("-3M"));
/// assert_eq!(interval::negate("-15P").as_deref(), Some("15P"));
/// assert_eq!(interval::negate("1A").as_deref(), Some("-1A"));
/// assert_eq!(interval::negate("x"), None);
/// ```
pub fn negate(name: &str) -> Option<String> {
    multiply(name, -1)
}

/// Get the ascending form of an interval: the interval itself, or its
/// negation if it descends.
///
/// A unison is named by its sound, so `1d` (one semitone down) is `1A`.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::abs("-3M").as_deref(), Some("3M"));
/// assert_eq!(interval::abs("9m").as_deref(), Some("9m"));
/// assert_eq!(interval::abs("1d").as_deref(), Some("1A"));
/// assert_eq!(interval::abs("x"), None);
/// ```
pub fn abs(name: &str) -> Option<String> {
    let i = name.into_interval()?;
    let named = coord_to_interval(&PitchCoordinates::Note(i.coord), false)?;
    if named.dir == Direction::Down {
        negate(&named.name)
    } else {
        Some(named.name)
    }
}

/// Multiply an interval: add it to itself `times` times (a negative `times`
/// goes the other way).
///
/// Returns `None` for an invalid interval, or when the result is too large to
/// represent.
///
/// ```rust
/// use tonal_rs::interval;
/// assert_eq!(interval::multiply("5P", 2).as_deref(), Some("9M"));
/// assert_eq!(interval::multiply("2M", 3).as_deref(), Some("4A"));
/// assert_eq!(interval::multiply("3M", -2).as_deref(), Some("-5A"));
/// assert_eq!(interval::multiply("5P", 0).as_deref(), Some("1P"));
/// ```
pub fn multiply(name: &str, times: i32) -> Option<String> {
    let NoteCoordinates(fifths, octs) = name.into_interval()?.coord;
    let coord = NoteCoordinates(fifths.checked_mul(times)?, octs.checked_mul(times)?);
    Some(coord_to_interval(&PitchCoordinates::Note(coord), false)?.name)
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
            ["1d", "1P", "1A", "8d", "8P", "8A", "8d", "8P", "8A"]
        );
        assert_eq!(
            map_str("-1P -2M -3M -4P -5P -6M -7M", simplify),
            ["-1P", "-2M", "-3M", "-4P", "-5P", "-6M", "-7M"]
        );
        assert_eq!(
            map_str("-8P -9M -10M -11P -12P -13M -14M", simplify),
            ["-8P", "-2M", "-3M", "-4P", "-5P", "-6M", "-7M"]
        );
        // an octave stays an octave, however many octaves it spans
        assert_eq!(
            map_str("15P 22P 29P -15P -22P", simplify),
            ["8P", "8P", "8P", "-8P", "-8P"]
        );
        assert_eq!(simplify("x"), None);
    }

    #[test]
    fn test_invert_intervals() {
        assert_eq!(
            map_str("1P 2M 3M 4P 5P 6M 7M 8P", invert),
            ["8P", "7m", "6m", "5P", "4P", "3m", "2m", "1P"]
        );
        assert_eq!(
            map_str("1d 2m 3m 4d 5d 6m 7m 8d", invert),
            ["8A", "7M", "6M", "5A", "4A", "3M", "2M", "1A"]
        );
        assert_eq!(
            map_str("1A 2A 3A 4A 5A 6A 7A 8A", invert),
            ["8d", "7d", "6d", "5d", "4d", "3d", "2d", "1d"]
        );
        assert_eq!(
            map_str("-1P -2M -3M -4P -5P -6M -7M -8P", invert),
            ["-8P", "-7m", "-6m", "-5P", "-4P", "-3m", "-2m", "-1P"]
        );
        // compound intervals are simplified first
        assert_eq!(
            map_str("9M 10M 11P 12P 13M 14M 15P", invert),
            ["7m", "6m", "5P", "4P", "3m", "2m", "1P"]
        );
        assert_eq!(map_str("-9M -10m 16A", invert), ["-7m", "-6M", "7d"]);
        assert_eq!(invert("x"), None);
    }

    #[test]
    fn test_pitch_class() {
        assert_eq!(
            map_str("1P 3M 8P 10M 15P 17M", pitch_class),
            ["1P", "3M", "1P", "3M", "1P", "3M"]
        );
        assert_eq!(
            map_str("-2M -3M -5P -8P -10m", pitch_class),
            ["7m", "6m", "4P", "1P", "6M"]
        );
        // ascending by letter, like the distance between pitch classes
        assert_eq!(
            map_str("1A 1d -1A 8d 2dd", pitch_class),
            ["1A", "1d", "1d", "1d", "2dd"]
        );
        assert_eq!(pitch_class("x"), None);
    }

    #[test]
    fn test_negate() {
        assert_eq!(
            map_str("1P 3M -3M 9m -15P", negate),
            ["1P", "-3M", "3M", "-9m", "15P"]
        );
        // a unison is named in the direction of the sound
        assert_eq!(map_str("1A -1A 1d", negate), ["-1A", "1A", "1A"]);
        assert_eq!(negate("x"), None);
    }

    #[test]
    fn test_abs() {
        assert_eq!(
            map_str("1P 3M -3M -9m 2dd", abs),
            ["1P", "3M", "3M", "9m", "2dd"]
        );
        // "1d" is one semitone down, like "-1A"
        assert_eq!(map_str("1A -1A 1d", abs), ["1A", "1A", "1A"]);
        assert_eq!(abs("x"), None);
    }

    #[test]
    fn test_multiply() {
        let fifths: Vec<String> = (0..5).map(|n| multiply("5P", n).unwrap()).collect();
        assert_eq!(fifths, ["1P", "5P", "9M", "13M", "17M"]);
        assert_eq!(multiply("2M", 3).as_deref(), Some("4A"));
        assert_eq!(multiply("3M", 3).as_deref(), Some("7A"));
        assert_eq!(multiply("3m", 4).as_deref(), Some("9d"));
        assert_eq!(multiply("3M", -2).as_deref(), Some("-5A"));
        assert_eq!(multiply("-3M", -2).as_deref(), Some("5A"));
        assert_eq!(multiply("1A", 5).as_deref(), Some("1AAAAA"));
        assert_eq!(multiply("x", 2), None);
        // too large to represent
        assert_eq!(multiply("5P", i32::MAX), None);
        assert_eq!(multiply("1A", 300), None);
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
        assert_eq!(multiply("1000000000P", 2), None);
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

    #[test]
    fn test_letters_decide_the_direction() {
        assert_eq!(subtract("2d", "1A").as_deref(), Some("2dd"));
        assert_eq!(subtract("2m", "1AA").as_deref(), Some("2dd"));
        assert_eq!(subtract("-2d", "-1A").as_deref(), Some("-2dd"));
        assert_eq!(add("2d", "-1A").as_deref(), Some("2dd"));
    }

    #[test]
    fn test_unison_direction_from_the_sound() {
        assert_eq!(subtract("1P", "1A").as_deref(), Some("-1A"));
        assert_eq!(subtract("2m", "2M").as_deref(), Some("-1A"));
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
        for i in ["", "blah", "4M", "3P", "5m"] {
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
    fn test_consonance_laws() {
        for consonant_fourth in [false, true] {
            let options = ConsonanceOptions { consonant_fourth };
            let c = |i: &str| consonance(i, options);
            for i in all_intervals() {
                assert!(c(&i).is_some(), "{i}");
                assert_eq!(c(&negate(&i).unwrap()), c(&i), "{i}");
                let octave = if i.starts_with('-') { "-8P" } else { "8P" };
                assert_eq!(c(&add(&i, octave).unwrap()), c(&i), "{i}");
                // a fourth inverts to a fifth: they only agree if the fourth
                // is a consonance
                let pc = pitch_class(&abs(&i).unwrap()).unwrap();
                let fourth_or_fifth = pc == "4P" || pc == "5P";
                let inverted = c(&invert(&i).unwrap());
                if consonant_fourth || !fourth_or_fifth {
                    assert_eq!(inverted, c(&i), "{i}");
                } else {
                    assert_ne!(inverted, c(&i), "{i}");
                }
            }
        }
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

// The laws of notes and intervals. Intervals behave like vectors and notes
// like points: an interval can be added to a note (transpose) or to another
// interval (add), and the difference of two notes (distance) or two intervals
// (subtract) is an interval. These tests check the laws that follow, over
// every combination of a set of notes and intervals.
#[cfg(test)]
mod laws {
    use super::*;
    use crate::note::{self, distance, transpose};

    // Includes octaves outside the MIDI range on purpose.
    fn notes() -> Vec<String> {
        let pcs: Vec<String> = "CDEFGAB"
            .chars()
            .flat_map(|l| [format!("{l}b"), format!("{l}"), format!("{l}#")])
            .collect();
        [-1, 4, 10]
            .iter()
            .flat_map(|oct| pcs.iter().map(move |pc| format!("{pc}{oct}")))
            .collect()
    }

    fn intervals(max: i32, all: bool) -> Vec<String> {
        (1..=max)
            .flat_map(|num| {
                let perfectable = [1, 4, 5].contains(&((num - 1) % 7 + 1));
                let qs: &[&str] = match (perfectable, all) {
                    (true, true) => &["d", "P", "A"],
                    (true, false) => &["P"],
                    (false, true) => &["d", "m", "M", "A"],
                    (false, false) => &["m", "M"],
                };
                qs.iter()
                    .flat_map(move |q| [format!("{num}{q}"), format!("-{num}{q}")])
            })
            .collect()
    }

    // Up to two octaves and a half, diminished to augmented.
    fn all_intervals() -> Vec<String> {
        intervals(15, true)
    }

    // Within an octave, without augmented or diminished, to keep the number
    // of triples small.
    fn simple_intervals() -> Vec<String> {
        intervals(8, false)
    }

    // Two interval names are the same interval when they move a note the
    // same way: "1d" and "-1A" are both one semitone down.
    fn coord(ivl: &str) -> Option<NoteCoordinates> {
        get(ivl).map(|i| i.coord)
    }

    fn pc(n: &str) -> String {
        note::pitch_class(n)
    }

    fn height(n: &str) -> Option<i32> {
        note::get(n).map(|n| n.parts().height)
    }

    fn add_or_empty(a: &str, b: &str) -> String {
        add(a, b).unwrap_or_default()
    }

    // Collects the failures of a law and reports how many, and the first few.
    #[derive(Default)]
    struct Law(Vec<String>);

    impl Law {
        fn check(&mut self, ok: bool, message: impl FnOnce() -> String) {
            if !ok {
                self.0.push(message());
            }
        }
        fn assert_no_failures(self) {
            let count = self.0.len();
            let first: Vec<&String> = self.0.iter().take(20).collect();
            assert!(count == 0, "{count} failures, first: {first:#?}");
        }
    }

    #[test]
    fn transposing_by_the_distance_gives_back_the_note() {
        let mut l = Law::default();
        let notes = notes();
        for a in &notes {
            for b in &notes {
                let ivl = distance(a.as_str(), b.as_str());
                let result = transpose(a.as_str(), ivl.as_str());
                l.check(&result == b, || {
                    format!("{a} + ({a} to {b} = {ivl}) = {result}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_distance_to_a_transposed_note_is_the_interval() {
        let mut l = Law::default();
        for a in &notes() {
            for ivl in &all_intervals() {
                let b = transpose(a.as_str(), ivl.as_str());
                let d = distance(a.as_str(), b.as_str());
                l.check(coord(&d) == coord(ivl), || {
                    format!("{a} to ({a} + {ivl} = {b}) is {d}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn transposing_twice_is_transposing_by_the_sum() {
        let mut l = Law::default();
        let ivls = all_intervals();
        for a in &notes() {
            for i in &ivls {
                let first = transpose(a.as_str(), i.as_str());
                for j in &ivls {
                    let twice = transpose(first.as_str(), j.as_str());
                    let sum = add_or_empty(i, j);
                    let once = transpose(a.as_str(), sum.as_str());
                    l.check(twice == once, || {
                        format!("{a} + {i} + {j} = {twice}, but {a} + {sum} = {once}")
                    });
                }
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn distances_add_up() {
        let mut l = Law::default();
        let notes = notes();
        for a in &notes {
            for b in &notes {
                let ab = distance(a.as_str(), b.as_str());
                for c in &notes {
                    let sum = add_or_empty(&ab, &distance(b.as_str(), c.as_str()));
                    let direct = distance(a.as_str(), c.as_str());
                    l.check(coord(&sum) == coord(&direct), || {
                        format!("{a} to {b} to {c} is {sum}, but {a} to {c} is {direct}")
                    });
                }
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_semitones_of_the_distance_are_the_difference_of_heights() {
        let mut l = Law::default();
        let notes = notes();
        for a in &notes {
            for b in &notes {
                let ivl = distance(a.as_str(), b.as_str());
                let st = semitones(&ivl);
                let diff = height(b).zip(height(a)).map(|(b, a)| b - a);
                l.check(st == diff, || {
                    format!("{a} to {b} is {ivl} ({st:?} semitones), not {diff:?}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn transposing_a_pitch_class_is_transposing_the_note_and_dropping_the_octave() {
        let mut l = Law::default();
        for a in &notes() {
            for ivl in &all_intervals() {
                let from_note = pc(&transpose(a.as_str(), ivl.as_str()));
                let from_pc = transpose(pc(a).as_str(), ivl.as_str());
                l.check(from_note == from_pc, || {
                    format!(
                        "{a} + {ivl} is {from_note}, but {} + {ivl} is {from_pc}",
                        pc(a)
                    )
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_distance_between_pitch_classes_ignores_octaves() {
        let mut l = Law::default();
        let notes = notes();
        for a in &notes {
            for b in &notes {
                let (pa, pb) = (pc(a), pc(b));
                let ivl = distance(pa.as_str(), pb.as_str());
                let result = transpose(pa.as_str(), ivl.as_str());
                l.check(result == pb, || {
                    format!("{pa} + ({pa} to {pb} = {ivl}) = {result}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn adding_a_unison_changes_nothing() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let sum = add_or_empty(i, "1P");
            l.check(coord(&sum) == coord(i), || format!("{i} + 1P = {sum}"));
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_order_of_the_sum_does_not_matter() {
        let mut l = Law::default();
        let ivls = all_intervals();
        for i in &ivls {
            for j in &ivls {
                let (ij, ji) = (add_or_empty(i, j), add_or_empty(j, i));
                l.check(coord(&ij) == coord(&ji), || {
                    format!("{i} + {j} = {ij}, but {j} + {i} = {ji}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_grouping_of_the_sum_does_not_matter() {
        let mut l = Law::default();
        let ivls = simple_intervals();
        for i in &ivls {
            for j in &ivls {
                for k in &ivls {
                    let left = add_or_empty(&add_or_empty(i, j), k);
                    let right = add_or_empty(i, &add_or_empty(j, k));
                    l.check(coord(&left) == coord(&right), || {
                        format!("({i} + {j}) + {k} = {left}, but {i} + ({j} + {k}) = {right}")
                    });
                }
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn subtracting_undoes_adding() {
        let mut l = Law::default();
        let ivls = all_intervals();
        for i in &ivls {
            for j in &ivls {
                let back = subtract(&add_or_empty(i, j), j).unwrap_or_default();
                l.check(coord(&back) == coord(i), || {
                    format!("{i} + {j} - {j} = {back}")
                });
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn an_interval_plus_its_opposite_is_a_unison() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let opposite = subtract("1P", i).unwrap_or_default();
            let sum = add_or_empty(i, &opposite);
            l.check(coord(&sum) == coord("1P"), || {
                format!("{i} + {opposite} = {sum}")
            });
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_semitones_of_a_sum_are_the_sum_of_the_semitones() {
        let mut l = Law::default();
        let ivls = all_intervals();
        for i in &ivls {
            for j in &ivls {
                let sum = add_or_empty(i, j);
                let st = semitones(&sum);
                let expected = semitones(i).zip(semitones(j)).map(|(a, b)| a + b);
                l.check(st == expected, || {
                    format!("{i} + {j} = {sum} ({st:?} semitones), not {expected:?}")
                });
            }
        }
        l.assert_no_failures();
    }

    fn octave(i: &str) -> &'static str {
        match get(i).map(|i| i.dir) {
            Some(Direction::Down) => "-8P",
            _ => "8P",
        }
    }

    fn dir(i: &str) -> Option<Direction> {
        get(i).map(|i| i.dir)
    }

    #[test]
    fn simplifying_keeps_the_pitch_class_and_the_direction() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let s = simplify(i).unwrap_or_default();
            let n = num(&s).map(i32::abs);
            l.check(
                pitch_class(&s) == pitch_class(i)
                    && dir(&s) == dir(i)
                    && n.is_some_and(|n| (1..=8).contains(&n))
                    && simplify(&s).as_ref() == Some(&s),
                || format!("{i} simplifies to {s}"),
            );
        }
        l.assert_no_failures();
    }

    #[test]
    fn only_a_unison_simplifies_to_a_unison() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let s = simplify(i).unwrap_or_default();
            let is_unison = num(i).map(i32::abs) == Some(1);
            l.check((num(&s).map(i32::abs) == Some(1)) == is_unison, || {
                format!("{i} simplifies to {s}")
            });
        }
        l.assert_no_failures();
    }

    #[test]
    fn an_interval_and_its_inversion_make_an_octave() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let inv = invert(i).unwrap_or_default();
            let s = simplify(i).unwrap_or_default();
            let sum = add_or_empty(&s, &inv);
            l.check(coord(&sum) == coord(octave(i)), || {
                format!("{s} + (inversion of {i} = {inv}) = {sum}")
            });
        }
        l.assert_no_failures();
    }

    #[test]
    fn inverting_twice_is_simplifying() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let twice = invert(&invert(i).unwrap_or_default());
            let s = simplify(i);
            l.check(twice == s, || {
                format!("{i} inverted twice is {twice:?}, not {s:?}")
            });
        }
        l.assert_no_failures();
    }

    #[test]
    fn the_pitch_class_of_an_interval_is_the_distance_between_pitch_classes() {
        let mut l = Law::default();
        for a in &notes() {
            for i in &all_intervals() {
                let b = transpose(a.as_str(), i.as_str());
                let (pa, pb) = (pc(a), pc(&b));
                let d = distance(pa.as_str(), pb.as_str());
                let p = pitch_class(i).unwrap_or_default();
                l.check(d == p, || format!("{pa} to {pb} is {d}, not {p} ({i})"));
            }
        }
        l.assert_no_failures();
    }

    #[test]
    fn inverting_and_negating_give_the_same_pitch_class() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let inv = invert(i).and_then(|i| pitch_class(&i));
            let neg = negate(i).and_then(|i| pitch_class(&i));
            l.check(inv == neg, || {
                format!("{i}: inverted {inv:?}, negated {neg:?}")
            });
        }
        l.assert_no_failures();
    }

    #[test]
    fn an_interval_plus_its_negation_is_a_unison() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let neg = negate(i).unwrap_or_default();
            let sum = add_or_empty(i, &neg);
            l.check(
                coord(&sum) == coord("1P")
                    && Some(&neg) == subtract("1P", i).as_ref()
                    && coord(&negate(&neg).unwrap_or_default()) == coord(i),
                || format!("{i} + {neg} = {sum}"),
            );
        }
        l.assert_no_failures();
    }

    #[test]
    fn abs_is_the_interval_or_its_negation_whichever_ascends() {
        let mut l = Law::default();
        for i in &all_intervals() {
            let a = abs(i).unwrap_or_default();
            let neg = negate(i).unwrap_or_default();
            let is_one_of = coord(&a) == coord(i) || coord(&a) == coord(&neg);
            l.check(
                is_one_of
                    && dir(&a) == Some(Direction::Up)
                    && Some(&a) == abs(&neg).as_ref()
                    && Some(&a) == abs(&a).as_ref(),
                || format!("abs of {i} is {a}"),
            );
        }
        l.assert_no_failures();
    }

    #[test]
    fn multiplying_is_adding_the_interval_that_many_times() {
        let mut l = Law::default();
        for i in &all_intervals() {
            l.check(multiply(i, 0).as_deref() == Some("1P"), || {
                format!("{i} * 0")
            });
            l.check(multiply(i, -1) == negate(i), || {
                format!("{i} * -1 is {:?}", multiply(i, -1))
            });
            for n in -4..=4 {
                let next = multiply(i, n + 1).unwrap_or_default();
                let sum = add_or_empty(&multiply(i, n).unwrap_or_default(), i);
                let st = semitones(&next);
                let expected = semitones(i).map(|s| (n + 1) * s);
                l.check(coord(&next) == coord(&sum) && st == expected, || {
                    format!("{i} * {} is {next} ({st:?}), but adding gives {sum}", n + 1)
                });
            }
        }
        l.assert_no_failures();
    }
}
