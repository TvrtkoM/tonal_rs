//! Parse interval names into [`Interval`] values.
//!
//! This module owns the [`Interval`] type and the [`Quality`] enum, and parses
//! interval names such as `"5P"` or `"M-3"`. The higher-level
//! [`interval`](crate::interval) module builds on it; [`interval`] is
//! re-exported there as `interval::get`.

use std::{borrow::Cow, str::FromStr};

use crate::{
    error::TonalParseError,
    pitch::{
        Direction, IntervalCoordinates, Named, NoteCoordinates, Pitch, PitchCoordinates, chroma,
        coordinates, semitones,
    },
    regexes,
    roman_numeral::RomanNumeral,
};

/// Whether an interval number can be perfect (unison, fourth, fifth, octave) or
/// major/minor (second, third, sixth, seventh).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntervalType {
    /// Perfectable: 1, 4, 5, 8 — can be diminished, perfect or augmented.
    Perfectable,
    /// Majorable: 2, 3, 6, 7 — can be diminished, minor, major or augmented.
    Majorable,
}

/// The quality of an interval.
///
/// An interval can be augmented or diminished any number of times, up to
/// [`u8::MAX`] (255 `A` or `d`). Longer runs are not valid intervals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Quality {
    /// Diminished, with the number of diminutions (`d`, `dd`, …).
    Diminished(u8),
    /// Minor (`m`).
    Minor,
    /// Major (`M`).
    Major,
    /// Perfect (`P`).
    Perfect,
    /// Augmented, with the number of augmentations (`A`, `AA`, …).
    Augmented(u8),
}

impl std::fmt::Display for Quality {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Quality::Diminished(n) => write!(f, "{}", "d".repeat(*n as usize)),
            Quality::Minor => f.write_str("m"),
            Quality::Major => f.write_str("M"),
            Quality::Perfect => f.write_str("P"),
            Quality::Augmented(n) => write!(f, "{}", "A".repeat(*n as usize)),
        }
    }
}

impl TryFrom<&str> for Quality {
    type Error = TonalParseError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Ok(match s {
            "M" => Quality::Major,
            "m" => Quality::Minor,
            "P" => Quality::Perfect,
            s if !s.is_empty() && s.len() <= u8::MAX as usize && s.chars().all(|c| c == 'd') => {
                Quality::Diminished(s.len() as u8)
            }
            s if !s.is_empty() && s.len() <= u8::MAX as usize && s.chars().all(|c| c == 'A') => {
                Quality::Augmented(s.len() as u8)
            }
            _ => {
                return Err(TonalParseError {
                    entity: String::from("quality"),
                    input: s.to_string(),
                });
            }
        })
    }
}

impl Quality {
    /// The alteration (in semitones) this quality represents for the given
    /// interval type.
    ///
    /// ```rust
    /// use tonal_rs::pitch_interval::{Quality, IntervalType};
    /// assert_eq!(Quality::Minor.to_alt(IntervalType::Majorable), -1);
    /// assert_eq!(Quality::Perfect.to_alt(IntervalType::Perfectable), 0);
    /// ```
    pub fn to_alt(self, ty: IntervalType) -> i32 {
        use IntervalType::*;
        use Quality::*;
        match (self, ty) {
            (Perfect, Perfectable) | (Major, Majorable) => 0,
            (Minor, Majorable) => -1,
            (Augmented(n), _) => n as i32,
            (Diminished(n), Perfectable) => -(n as i32),
            (Diminished(n), Majorable) => -(n as i32) - 1, // below minor
            _ => 0,
        }
    }

    /// The quality corresponding to an alteration for the given interval type.
    ///
    /// The number of `A` or `d` is kept in a `u8`, so an alteration needing
    /// more than [`u8::MAX`] of them doesn't fit and wraps around.
    ///
    /// ```rust
    /// use tonal_rs::pitch_interval::{Quality, IntervalType};
    /// assert_eq!(Quality::from_alt(IntervalType::Majorable, -1), Quality::Minor);
    /// assert_eq!(Quality::from_alt(IntervalType::Perfectable, 0), Quality::Perfect);
    /// ```
    pub fn from_alt(ty: IntervalType, alt: i32) -> Quality {
        if alt == 0 {
            if ty == IntervalType::Majorable {
                Quality::Major
            } else {
                Quality::Perfect
            }
        } else if alt == -1 && ty == IntervalType::Majorable {
            Quality::Minor
        } else if alt > 0 {
            Quality::Augmented(alt as u8)
        } else {
            // alt is negative here; the number of `d`s is its magnitude
            // (one less for majorable, since diminished sits below minor).
            let count = if ty == IntervalType::Perfectable {
                -alt
            } else {
                -alt - 1
            };
            Quality::Diminished(count as u8)
        }
    }

    // Like `from_alt`, but `None` when the number of `A` or `d` doesn't fit
    // in a `u8`.
    fn checked_from_alt(ty: IntervalType, alt: i32) -> Option<Quality> {
        let count = match ty {
            _ if alt > 0 => alt,
            IntervalType::Perfectable => -alt,
            IntervalType::Majorable => -alt - 1,
        };
        (count <= u8::MAX as i32).then(|| Quality::from_alt(ty, alt))
    }
}

type IntervalTokens = (String, String);

pub(crate) fn tokenize_interval(s: &str) -> IntervalTokens {
    match regexes::INTERVAL.captures(s) {
        // group 1 present => tonal alternative matched (number = 1, quality = 2)
        Some(c) if c.get(1).is_some() => (c[1].to_string(), c[2].to_string()),
        // otherwise the shorthand alternative matched (quality = 3, number = 4)
        Some(c) => (c[4].to_string(), c[3].to_string()),
        None => (String::new(), String::new()),
    }
}

const TYPES: [IntervalType; 7] = [
    IntervalType::Perfectable, // 1  unison
    IntervalType::Majorable,   // 2  second
    IntervalType::Majorable,   // 3  third
    IntervalType::Perfectable, // 4  fourth
    IntervalType::Perfectable, // 5  fifth
    IntervalType::Majorable,   // 6  sixth
    IntervalType::Majorable,   // 7  seventh
];

/// A parsed interval with all of its computed properties.
///
/// Fields are private; read them through [`Interval::parts`] or the accessors
/// in the [`interval`](crate::interval) module.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    pub(crate) step: usize,
    pub(crate) alt: i32,
    pub(crate) oct: i32,
    pub(crate) dir: Direction,
    pub(crate) name: String,
    pub(crate) num: i32,
    pub(crate) q: Quality,
    pub(crate) kind: IntervalType,
    pub(crate) simple: i32,
    pub(crate) semitones: i32,
    pub(crate) chroma: i32,
    // intentionally using NoteCoordinates here for ease of transposition
    // direction is encoded struct itself and sign in NoteCoordinates
    pub(crate) coord: NoteCoordinates,
}

/// A borrowing, fully public view of an [`Interval`]'s fields, returned by
/// [`Interval::parts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalParts<'a> {
    /// Diatonic step, `0`–`6`.
    pub step: usize,
    /// Alteration in semitones.
    pub alt: i32,
    /// Number of octaves spanned.
    pub oct: i32,
    /// Direction (ascending or descending).
    pub dir: Direction,
    /// Canonical name, e.g. `"5P"`.
    pub name: &'a str,
    /// Interval number (negative when descending).
    pub num: i32,
    /// Quality.
    pub q: Quality,
    /// Whether the interval is perfectable or majorable.
    pub kind: IntervalType,
    /// The number reduced to an octave or less, keeping the octave and the
    /// direction: `8`, `15` and `22` are `8`, `9` is `2`, and only a unison is
    /// `1`.
    pub simple: i32,
    /// Number of semitones spanned.
    pub semitones: i32,
    /// Chroma (0–11).
    pub chroma: i32,
    /// Coordinates on the line of fifths (direction folded into the sign).
    // intentionally using NoteCoordinates here for ease of transposition
    // direction is encoded struct itself and sign in NoteCoordinates
    pub coord: NoteCoordinates,
}

impl Interval {
    /// The interval coordinates, used for transposition.
    pub fn coord(&self) -> NoteCoordinates {
        self.coord
    }
    /// A borrowing view of all fields.
    pub fn parts(&self) -> IntervalParts<'_> {
        IntervalParts {
            step: self.step,
            alt: self.alt,
            oct: self.oct,
            dir: self.dir,
            name: &self.name,
            num: self.num,
            q: self.q,
            kind: self.kind,
            simple: self.simple,
            semitones: self.semitones,
            chroma: self.chroma,
            coord: self.coord,
        }
    }
}

impl Named for Interval {
    fn name(&self) -> Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for Interval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Parse an interval name into an [`Interval`], or `None` if it is not valid.
///
/// ```rust
/// use tonal_rs::pitch_interval;
/// assert_eq!(pitch_interval::interval("5P").unwrap().parts().semitones, 7);
/// assert!(pitch_interval::interval("nope").is_none());
/// ```
pub fn interval(src: &str) -> Option<Interval> {
    parse(src)
}

impl TryFrom<&Pitch> for Interval {
    type Error = TonalParseError;
    fn try_from(p: &Pitch) -> Result<Self, Self::Error> {
        let error = |input: String| TonalParseError {
            entity: String::from("interval"),
            input,
        };
        let name = pitch_name(p).ok_or_else(|| error(p.to_string()))?;
        interval(&name).ok_or_else(|| error(name))
    }
}

impl TryFrom<&str> for Interval {
    type Error = TonalParseError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        interval(s).ok_or_else(|| TonalParseError {
            entity: String::from("interval"),
            input: s.to_string(),
        })
    }
}

impl FromStr for Interval {
    type Err = TonalParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Interval::try_from(s)
    }
}

/// Conversion into an [`Interval`], implemented for interval names (`&str`),
/// [`Interval`] values, [`Pitch`] references and roman numerals.
pub trait IntoInterval {
    /// Parse or convert `self` into an [`Interval`], returning `None` if
    /// invalid.
    fn into_interval(self) -> Option<Interval>;
}

impl IntoInterval for &str {
    fn into_interval(self) -> Option<Interval> {
        interval(self)
    }
}

impl IntoInterval for Interval {
    fn into_interval(self) -> Option<Interval> {
        Some(self)
    }
}

impl IntoInterval for &Interval {
    fn into_interval(self) -> Option<Interval> {
        Some(self.clone())
    }
}

impl IntoInterval for &Pitch {
    fn into_interval(self) -> Option<Interval> {
        Interval::try_from(self).ok()
    }
}

impl IntoInterval for &RomanNumeral {
    fn into_interval(self) -> Option<Interval> {
        let pitch = Pitch {
            step: self.step,
            alt: self.alt,
            oct: Some(self.oct),
            dir: Some(self.dir),
        };
        pitch.into_interval()
    }
}

fn parse(str: &str) -> Option<Interval> {
    let (tok1, tok2) = tokenize_interval(str);
    if tok1.is_empty() || tok2.is_empty() {
        return None;
    }
    // the regex only lets digits through, but they may not fit in an i32
    let num = tok1.parse::<i32>().ok()?;
    if num == 0 {
        return None;
    }
    // fails for more than u8::MAX `A` or `d`
    let q: Quality = tok2.as_str().try_into().ok()?;
    let step = ((num.checked_abs()? - 1) % 7) as usize;
    let typ = TYPES[step];
    // 2, 3, 6 and 7 can't be perfect; 1, 4, 5 and 8 can't be major or minor
    let valid = match typ {
        IntervalType::Majorable => q != Quality::Perfect,
        IntervalType::Perfectable => !matches!(q, Quality::Major | Quality::Minor),
    };
    if !valid {
        return None;
    }

    let name = format!("{}{}", num, q);
    let dir = if num < 0 {
        Direction::Down
    } else {
        Direction::Up
    };

    // semi-simple, like music21: 15 and 22 reduce to 8, only a unison is 1
    let simple = (dir as i32)
        * if step == 0 && num.abs() > 1 {
            8
        } else {
            step as i32 + 1
        };

    let alt = q.to_alt(typ);
    let oct = (num.abs() - 1).div_euclid(7);
    // the semitones (and so every other field) must fit in an i32
    let _ = i32::try_from(12 * i64::from(oct) + 11 + i64::from(alt.abs())).ok()?;
    let semitones = semitones(step, alt, oct, Some(dir));
    let chroma = chroma(step, alt, Some(dir));
    let PitchCoordinates::Note(coord) = coordinates(step, alt, Some(oct), Some(dir)) else {
        unreachable!("coordinates() always yield NoteCoordinates here");
    };

    Some(Interval {
        step,
        alt,
        oct,
        dir,
        name,
        num,
        q,
        kind: typ,
        simple,
        semitones,
        chroma,
        coord,
    })
}

// interval name from pitch, or None without direction or when the quality
// needs more than u8::MAX `A` or `d`
fn pitch_name(p: &Pitch) -> Option<String> {
    let Pitch {
        step,
        alt,
        oct,
        dir,
    } = *p;
    let dir = dir?;
    let oct = oct.unwrap_or(0);
    let calc_num = step as i32 + 1 + 7 * oct;
    let num = if calc_num == 0 {
        step as i32 + 1
    } else {
        calc_num
    };
    let dir = if dir == Direction::Down { "-" } else { "" };
    let ty = TYPES[step];
    let q = Quality::checked_from_alt(ty, alt)?;
    Some(format!("{}{}{}", dir, num, q))
}

// An interval `f` fifths away has an alteration of about `f / 7`.
const MAX_FIFTHS: u32 = 7 * (u8::MAX as u32 + 2);
const MAX_OCTAVES: u32 = i32::MAX as u32 / 8;

/// The interval at `coord` (`(fifths, octaves)`).
///
/// The letter steps give the direction, even when the sound goes the other
/// way: one letter step up and one semitone down is `2dd`. Only a unison takes
/// its direction from the semitones: one semitone down is `-1A`.
/// `force_descending` names the interval descending regardless.
pub(crate) fn coord_to_interval(
    coord: &PitchCoordinates,
    force_descending: bool,
) -> Option<Interval> {
    let (f, o, _) = coord.into();
    let o = o.unwrap_or(0);
    // Past these, the quality needs more than u8::MAX `A` or `d`, or the
    // octaves overflow the arithmetic below.
    if f.unsigned_abs() > MAX_FIFTHS || o.unsigned_abs() > MAX_OCTAVES {
        return None;
    }
    // a fifth is 4 letter steps and 7 semitones, an octave 7 and 12
    let steps = f * 4 + o * 7;
    let is_descending = steps < 0 || (steps == 0 && f * 7 + o * 12 < 0);
    let i_coord = if force_descending || is_descending {
        IntervalCoordinates(-f, -o, Direction::Down)
    } else {
        IntervalCoordinates(f, o, Direction::Up)
    };
    let p: Pitch = (&PitchCoordinates::Interval(i_coord)).into();
    Interval::try_from(&p).ok()
}

/// The simple interval between pitch classes `fifths` apart, ascending by
/// letter: its letter steps are 0 to 6, even when it sounds lower (`1d`).
pub(crate) fn pitch_class_interval(fifths: i32) -> Option<Interval> {
    if fifths.unsigned_abs() > MAX_FIFTHS {
        return None;
    }
    let octs = -(fifths * 4).div_euclid(7);
    let p: Pitch =
        (&PitchCoordinates::Interval(IntervalCoordinates(fifths, octs, Direction::Up))).into();
    Interval::try_from(&p).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // interval(i).name for each space-separated interval, rejoined (all valid).
    fn names(s: &str) -> String {
        s.split(' ')
            .map(|i| interval(i).unwrap().name)
            .collect::<Vec<_>>()
            .join(" ")
    }

    // interval(i).q rendered to string, for each space-separated interval.
    fn qs(s: &str) -> Vec<String> {
        s.split(' ')
            .map(|i| interval(i).unwrap().q.to_string())
            .collect()
    }

    fn alts(s: &str) -> Vec<i32> {
        s.split(' ').map(|i| interval(i).unwrap().alt).collect()
    }

    fn simples(s: &str) -> Vec<i32> {
        s.split(' ').map(|i| interval(i).unwrap().simple).collect()
    }

    // interval from pitch props, returning the name (or None if invalid).
    fn from_pitch(
        step: usize,
        alt: i32,
        oct: Option<i32>,
        dir: Option<Direction>,
    ) -> Option<String> {
        Interval::try_from(&Pitch {
            step,
            alt,
            oct,
            dir,
        })
        .ok()
        .map(|i| i.name)
    }

    #[test]
    fn test_tokenize() {
        assert_eq!(tokenize_interval("-2M"), ("-2".into(), "M".into()));
        assert_eq!(tokenize_interval("M-3"), ("-3".into(), "M".into()));
    }

    #[test]
    fn test_properties() {
        let i = interval("4d").unwrap();
        assert_eq!(i.name, "4d");
        assert_eq!(i.num, 4);
        assert_eq!(i.q, Quality::Diminished(1));
        assert_eq!(i.q.to_string(), "d");
        assert_eq!(i.kind, IntervalType::Perfectable);
        assert_eq!(i.alt, -1);
        assert_eq!(i.chroma, 4);
        assert_eq!(i.dir, Direction::Up);
        assert_eq!(i.coord, NoteCoordinates(-8, 5));
        assert_eq!(i.oct, 0);
        assert_eq!(i.semitones, 4);
        assert_eq!(i.simple, 4);
        assert_eq!(i.step, 3);
    }

    #[test]
    fn test_accepts_interval_as_parameter() {
        // TS: interval(interval("5P")) === interval("5P"). Re-parse its own name.
        let p5 = interval("5P").unwrap();
        assert_eq!(interval(&p5.name), interval("5P"));
    }

    #[test]
    fn test_name() {
        assert_eq!(names("1P 2M 3M 4P 5P 6M 7M"), "1P 2M 3M 4P 5P 6M 7M");
        assert_eq!(names("P1 M2 M3 P4 P5 M6 M7"), "1P 2M 3M 4P 5P 6M 7M");
        assert_eq!(
            names("-1P -2M -3M -4P -5P -6M -7M"),
            "-1P -2M -3M -4P -5P -6M -7M"
        );
        assert_eq!(
            names("P-1 M-2 M-3 P-4 P-5 M-6 M-7"),
            "-1P -2M -3M -4P -5P -6M -7M"
        );
        assert!(interval("not-an-interval").is_none());
        assert!(interval("2P").is_none());
    }

    #[test]
    fn test_rejects_major_and_minor_perfectable_numbers() {
        for name in "1M 1m 4M 4m 5M 5m 8M 8m 11m 12M -5m M4 m5 m-8".split(' ') {
            assert!(interval(name).is_none(), "{name}");
        }
        assert_eq!(interval("5P").unwrap().semitones, 7);
        assert_eq!(interval("4A").unwrap().semitones, 6);
        assert_eq!(interval("5d").unwrap().semitones, 6);
    }

    #[test]
    fn test_rejects_malformed_intervals() {
        for name in ["Pdd5", "MAA5", "garbageP5", "5Pgarbage"] {
            assert!(interval(name).is_none(), "{name}");
            assert_eq!(tokenize_interval(name), (String::new(), String::new()));
        }
    }

    #[test]
    fn test_rejects_interval_number_0() {
        for name in ["0P", "0M", "-0A", "P0"] {
            assert!(interval(name).is_none(), "{name}");
        }
        assert!(interval("1P").is_some());
        assert!(interval("-1P").is_some());
    }

    #[test]
    fn test_quality_run_limit() {
        assert_eq!(
            Quality::try_from("A".repeat(255).as_str()),
            Ok(Quality::Augmented(255))
        );
        assert!(Quality::try_from("A".repeat(256).as_str()).is_err());
        assert!(Quality::try_from("d".repeat(256).as_str()).is_err());
        // an alteration that needs 256 `A` is not an interval
        assert!(from_pitch(0, 256, Some(0), Some(Direction::Up)).is_none());
        assert!(from_pitch(1, -257, Some(0), Some(Direction::Up)).is_none());
        assert!(from_pitch(1, -256, Some(0), Some(Direction::Up)).is_some());
    }

    #[test]
    fn test_q() {
        assert_eq!(qs("1dd 1d 1P 1A 1AA"), ["dd", "d", "P", "A", "AA"]);
        assert_eq!(qs("4AAAAA ddddd5 AAA5"), ["AAAAA", "ddddd", "AAA"]);
        assert_eq!(qs("2dd 2d 2m 2M 2A 2AA"), ["dd", "d", "m", "M", "A", "AA"]);
    }

    #[test]
    fn test_alt() {
        assert_eq!(alts("1dd 2dd 3dd 4dd"), [-2, -3, -3, -2]);
    }

    #[test]
    fn test_simple() {
        assert_eq!(simples("1P 2M 3M 4P"), [1, 2, 3, 4]);
        assert_eq!(simples("8P 9M 10M 11P"), [8, 2, 3, 4]);
        assert_eq!(simples("-8P -9M -10M -11P"), [-8, -2, -3, -4]);
        assert_eq!(simples("1A 15P 22d -15P 16M"), [1, 8, 8, -8, 2]);
    }

    #[test]
    fn test_from_pitch_props() {
        use Direction::*;
        assert_eq!(from_pitch(0, 0, None, Some(Up)).as_deref(), Some("1P"));
        assert_eq!(from_pitch(0, -2, None, Some(Up)).as_deref(), Some("1dd"));
        assert_eq!(from_pitch(1, 1, None, Some(Up)).as_deref(), Some("2A"));
        assert_eq!(from_pitch(2, -2, None, Some(Up)).as_deref(), Some("3d"));
        assert_eq!(from_pitch(1, 1, None, Some(Down)).as_deref(), Some("-2A"));
        // no dir -> not an interval
        assert!(from_pitch(1000, 0, None, None).is_none());
    }

    #[test]
    fn test_from_pitch_props_with_octave() {
        use Direction::*;
        assert_eq!(from_pitch(0, 0, Some(0), Some(Up)).as_deref(), Some("1P"));
        assert_eq!(
            from_pitch(0, -1, Some(1), Some(Down)).as_deref(),
            Some("-8d")
        );
        assert_eq!(
            from_pitch(0, 1, Some(2), Some(Down)).as_deref(),
            Some("-15A")
        );
        assert_eq!(
            from_pitch(1, -1, Some(1), Some(Down)).as_deref(),
            Some("-9m")
        );
    }
}
