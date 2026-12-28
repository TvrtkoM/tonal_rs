//! Parse roman numeral chord symbols.
//!
//! A roman numeral such as `"bIImaj7"` describes a scale degree with an
//! accidental and a chord type. Use [`get`] to parse one into a
//! [`RomanNumeral`], reading its `interval`, `roman` and `chord_type`; a roman
//! numeral converts to an interval, so it can be transposed against a tonic.
//!
//! An applied chord, like `"V7/V"`, is a chord on a degree of another
//! degree's major scale: its interval is that of the degree it lands on
//! (`"V7/V"` is `"2M"`), and [`RomanNumeral::of`] is the degree it is applied
//! to.

use std::{borrow::Cow, str::FromStr};

use crate::{
    error::TonalParseError,
    pitch::{Direction, Named, Pitch, alt_to_acc},
    pitch_interval::{Interval, IntoInterval},
    pitch_note::acc_to_alt,
    regexes,
};

/// A parsed roman numeral with its degree, accidental and chord type.
///
/// Fields are private; read them through [`RomanNumeral::parts`].
#[derive(Clone, Debug, PartialEq)]
pub struct RomanNumeral {
    pub(crate) step: usize,
    pub(crate) alt: i32,
    pub(crate) oct: i32,
    pub(crate) dir: Direction,
    pub(crate) name: String,
    pub(crate) roman: String,
    pub(crate) interval: String,
    pub(crate) acc: String,
    pub(crate) chord_type: String,
    pub(crate) major: bool,
    pub(crate) of: Option<String>,
}

/// A borrowing, fully public view of a [`RomanNumeral`]'s fields, returned by
/// [`RomanNumeral::parts`].
#[derive(Clone, Copy, Debug)]
pub struct RomanNumeralParts<'a> {
    /// Diatonic step, `0` (I) to `6` (VII).
    pub step: usize,
    /// Alteration from the accidental.
    pub alt: i32,
    /// Octave (always `0`).
    pub oct: i32,
    /// Direction (always ascending).
    pub dir: Direction,
    /// The full name, e.g. `"#VIIb5"`.
    pub name: &'a str,
    /// The roman part, uppercased, e.g. `"VII"`.
    pub roman: &'a str,
    /// The interval this degree represents, e.g. `"7A"`.
    pub interval: &'a str,
    /// The accidental, e.g. `"#"`.
    pub acc: &'a str,
    /// The trailing chord type, e.g. `"b5"`.
    pub chord_type: &'a str,
    /// Whether the numeral is uppercase (major).
    pub major: bool,
    /// The degree an applied chord is built on, like `"V"` in `"V7/V"`, or
    /// `None` (see [`RomanNumeral::of`]).
    pub of: Option<&'a str>,
}

impl RomanNumeral {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> RomanNumeralParts<'_> {
        RomanNumeralParts {
            step: self.step,
            alt: self.alt,
            oct: self.oct,
            dir: self.dir,
            name: &self.name,
            roman: &self.roman,
            interval: &self.interval,
            acc: &self.acc,
            chord_type: &self.chord_type,
            major: self.major,
            of: self.of.as_deref(),
        }
    }

    /// The degree an applied chord is built on, like `"V"` in `"V7/V"`, or
    /// `None` if the chord isn't applied. Nested applied chords keep the rest:
    /// the `of` of `"V/V/ii"` is `"V/ii"`.
    ///
    /// ```rust
    /// use tonal_rs::roman_numeral;
    /// let applied = roman_numeral::get("V7/V").unwrap();
    /// assert_eq!(applied.of(), Some("V"));
    /// assert_eq!(applied.parts().chord_type, "7");
    /// assert_eq!(applied.parts().interval, "2M");
    /// assert_eq!(applied.parts().of, Some("V"));
    /// assert_eq!(roman_numeral::get("V7").unwrap().of(), None);
    /// ```
    pub fn of(&self) -> Option<&str> {
        self.of.as_deref()
    }
}

impl Named for RomanNumeral {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for RomanNumeral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

static NAMES: &[&str] = &["I", "II", "III", "IV", "V", "VI", "VII"];
static NAMES_MINOR: &[&str] = &["i", "ii", "iii", "iv", "v", "vi", "vii"];

/// The seven roman numeral names, uppercase (`major = true`) or lowercase.
///
/// ```rust
/// use tonal_rs::roman_numeral;
/// assert_eq!(roman_numeral::names(true)[0], "I");
/// assert_eq!(roman_numeral::names(false)[0], "i");
/// ```
pub fn names(major: bool) -> &'static [&'static str] {
    if major { NAMES } else { NAMES_MINOR }
}

/// Split a roman numeral string into `(name, accidental, roman, chord_type,
/// of)`, where `of` is the degree an applied chord is built on (`"V"` in
/// `"V7/V"`, `"bVI/ii"` in `"viio7/bVI/ii"`), or `None`.
///
/// A slash that isn't followed by a degree stays in the chord type (the bass
/// in `"I/E"`). Every part is empty, and `of` is `None`, if the string isn't a
/// roman numeral.
///
/// ```rust
/// use tonal_rs::roman_numeral;
/// let (_name, acc, roman, chord_type, of) = roman_numeral::tokenize("#VIIb5");
/// assert_eq!((acc.as_str(), roman.as_str(), chord_type.as_str(), of), ("#", "VII", "b5", None));
/// let (name, acc, roman, chord_type, of) = roman_numeral::tokenize("V7/V");
/// assert_eq!((name.as_str(), acc.as_str(), roman.as_str()), ("V7/V", "", "V"));
/// assert_eq!((chord_type.as_str(), of.as_deref()), ("7", Some("V")));
/// let (_, _, roman, chord_type, of) = roman_numeral::tokenize("viidim7");
/// assert_eq!((roman.as_str(), chord_type.as_str(), of), ("vii", "dim7", None));
/// ```
pub fn tokenize(s: &str) -> (String, String, String, String, Option<String>) {
    let [a, b, c, d, e] = regexes::ROMAN_NUMERAL
        .captures(s)
        .map_or(["", "", "", "", ""], |c| {
            [0, 1, 2, 3, 4].map(|i| c.get(i).map_or("", |m| m.as_str()))
        });
    let of = e.strip_prefix('/').unwrap_or(e);
    (
        a.into(),
        b.into(),
        c.into(),
        d.into(),
        Some(of).filter(|of| !of.is_empty()).map(String::from),
    )
}

/// Split a roman numeral string into `(name, accidental, roman, chord_type,
/// of)`. The same as [`tokenize`].
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::roman_numeral;
/// assert_eq!(roman_numeral::tokenize_applied("V7/V"), roman_numeral::tokenize("V7/V"));
/// ```
#[deprecated(note = "use `roman_numeral::tokenize`, which returns the same 5-tuple")]
pub fn tokenize_applied(s: &str) -> (String, String, String, String, Option<String>) {
    tokenize(s)
}

// semitones of each degree of the major scale
const SIZES: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

// The degree of the tonic's major scale that is `degree` of the major scale
// built on `target`: V of V is II, and IV of IV is bVII.
fn applied(degree: (usize, i32), target: (usize, i32)) -> (usize, i32) {
    let step = (degree.0 + target.0) % 7;
    let semitones = SIZES[degree.0] + degree.1 + SIZES[target.0] + target.1;
    let alt = (((semitones - SIZES[step]) % 12) + 18) % 12 - 6;
    (step, alt)
}

fn parse(src: &str) -> Option<RomanNumeral> {
    let (name, acc, roman, chord_type, of) = tokenize(src);
    // a bass note makes no sense in an applied chord ("I/E/V")
    if roman.is_empty() || (of.is_some() && chord_type.contains('/')) {
        return None;
    }

    let upper_roman = roman.to_uppercase();
    let major = upper_roman == roman;
    let step = NAMES.iter().position(|&n| n == upper_roman)?;
    let alt = acc_to_alt(&acc);
    let (step, alt) = match &of {
        None => (step, alt),
        Some(of) => {
            let target = parse(of)?;
            applied((step, alt), (target.step, target.alt))
        }
    };

    let p = Pitch {
        step,
        alt,
        oct: Some(0),
        dir: Some(Direction::Up),
    };

    let interval = (&p).into_interval()?;

    Some(RomanNumeral {
        step,
        alt,
        oct: 0,
        dir: Direction::Up,
        name,
        major,
        roman,
        interval: interval.name,
        acc,
        chord_type,
        of,
    })
}

fn from_pitch(pitch: &Pitch) -> Option<RomanNumeral> {
    let src = format!("{}{}", alt_to_acc(pitch.alt), NAMES[pitch.step]);
    parse(&src)
}

fn from_size(n: usize) -> Option<RomanNumeral> {
    let src = *NAMES.get(n)?;
    parse(src)
}

/// Conversion into a [`RomanNumeral`], implemented for a name (`&str`), a
/// degree index (`usize`), and [`Pitch`]/[`Interval`] references.
pub trait IntoRomanNumeral {
    /// Parse or convert `self` into a [`RomanNumeral`].
    fn into_roman_numeral(self) -> Option<RomanNumeral>;
}

impl IntoRomanNumeral for &str {
    fn into_roman_numeral(self) -> Option<RomanNumeral> {
        parse(self)
    }
}

impl IntoRomanNumeral for usize {
    fn into_roman_numeral(self) -> Option<RomanNumeral> {
        from_size(self)
    }
}

impl IntoRomanNumeral for &Pitch {
    fn into_roman_numeral(self) -> Option<RomanNumeral> {
        from_pitch(self)
    }
}

impl IntoRomanNumeral for &Interval {
    fn into_roman_numeral(self) -> Option<RomanNumeral> {
        let p = Pitch {
            step: self.step,
            alt: self.alt,
            oct: Some(self.oct),
            dir: Some(self.dir),
        };
        from_pitch(&p)
    }
}

impl TryFrom<&str> for RomanNumeral {
    type Error = TonalParseError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value.into_roman_numeral() {
            Some(parsed) => Ok(parsed),
            _ => Err(TonalParseError {
                entity: String::from("roman numeral"),
                input: value.to_string(),
            }),
        }
    }
}

impl FromStr for RomanNumeral {
    type Err = TonalParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        RomanNumeral::try_from(s)
    }
}

/// Get a [`RomanNumeral`] from a name, degree index, pitch or interval.
///
/// Returns `None` for an invalid roman numeral.
///
/// ```rust
/// use tonal_rs::roman_numeral;
/// assert_eq!(roman_numeral::get("bIImaj7").unwrap().parts().interval, "2m");
/// assert_eq!(roman_numeral::get(0usize).unwrap().parts().name, "I");
/// assert!(roman_numeral::get("nope").is_none());
/// ```
pub fn get<T: IntoRomanNumeral>(src: T) -> Option<RomanNumeral> {
    src.into_roman_numeral()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch_interval::{IntoInterval, interval};

    fn split(s: &str) -> Vec<&str> {
        s.split(' ').collect()
    }

    #[test]
    fn test_names() {
        assert_eq!(
            names(true).to_vec(),
            ["I", "II", "III", "IV", "V", "VI", "VII"]
        );
        assert_eq!(
            names(false).to_vec(),
            ["i", "ii", "iii", "iv", "v", "vi", "vii"]
        );
    }

    #[test]
    fn test_properties() {
        let r = get("#VIIb5").unwrap();
        assert_eq!(r.name, "#VIIb5");
        assert_eq!(r.roman, "VII");
        assert_eq!(r.interval, "7A");
        assert_eq!(r.acc, "#");
        assert_eq!(r.chord_type, "b5");
        assert_eq!(r.of, None);
        assert!(r.major);
        assert_eq!(r.step, 6);
        assert_eq!(r.alt, 1);
        assert_eq!(r.oct, 0);
        assert_eq!(r.dir, Direction::Up);
    }

    #[test]
    fn test_compatible_with_pitch() {
        let roman_names = |ivls: &str| -> Vec<String> {
            ivls.split(' ')
                .map(|i| get(&interval(i).unwrap()).unwrap().name)
                .collect()
        };
        assert_eq!(
            roman_names("1P 2M 3M 4P 5P 6M 7M"),
            split("I II III IV V VI VII")
        );
        assert_eq!(
            roman_names("1d 2m 3m 4d 5d 6m 7m"),
            split("bI bII bIII bIV bV bVI bVII")
        );
        assert_eq!(
            roman_names("1A 2A 3A 4A 5A 6A 7A"),
            split("#I #II #III #IV #V #VI #VII")
        );
    }

    #[test]
    fn test_can_convert_to_intervals() {
        assert_eq!(get("I").unwrap().interval, "1P");
        assert_eq!(get("bIIImaj4").unwrap().interval, "3m");
        assert_eq!(get("#IV7").unwrap().interval, "4A");
    }

    #[test]
    fn test_step() {
        let steps: Vec<usize> = names(true).iter().map(|x| get(*x).unwrap().step).collect();
        assert_eq!(steps, [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn test_invalid() {
        assert!(get("nothing").is_none());
        assert!(get("iI").is_none());
        for key in ["constructor", "toString", "__proto__", "hasOwnProperty"] {
            assert!(get(key).is_none(), "{key}");
        }
    }

    #[test]
    fn test_roman() {
        assert_eq!(get("IIIMaj7").unwrap().roman, "III");
        let got: Vec<String> = names(true).iter().map(|x| get(*x).unwrap().name).collect();
        assert_eq!(got, names(true).to_vec());
    }

    #[test]
    fn test_create_from_degrees() {
        let got: Vec<String> = (0usize..7).map(|i| get(i).unwrap().name).collect();
        assert_eq!(got, names(true).to_vec());
    }

    fn tok(s: &str) -> ([String; 4], Option<String>) {
        let (a, b, c, d, e) = tokenize(s);
        ([a, b, c, d], e)
    }

    fn expect(
        a: &str,
        b: &str,
        c: &str,
        d: &str,
        e: Option<&str>,
    ) -> ([String; 4], Option<String>) {
        ([a, b, c, d].map(String::from), e.map(String::from))
    }

    #[test]
    fn test_applied_chords() {
        let r = get("V7/V").unwrap();
        assert_eq!(r.name, "V7/V");
        assert_eq!(r.roman, "V");
        assert_eq!(r.interval, "2M");
        assert_eq!(r.acc, "");
        assert_eq!(r.chord_type, "7");
        assert_eq!(r.of(), Some("V"));
        assert!(r.major);
        assert_eq!(r.step, 1);
        assert_eq!(r.alt, 0);
        assert_eq!(r.oct, 0);
        assert_eq!(r.dir, Direction::Up);
        assert_eq!(get("#VIIb5").unwrap().of(), None);

        let ivls = |names: &str| -> Vec<String> {
            names.split(' ').map(|x| get(x).unwrap().interval).collect()
        };
        assert_eq!(
            ivls("V/I V/ii V/iii V/IV V/V V/vi"),
            split("5P 6M 7M 1P 2M 3M")
        );
        assert_eq!(
            ivls("IV/IV viio7/V V/bVI V/#IV bII/V"),
            split("7m 4A 3m 1A 6m")
        );
        // nested: V of (V of V)
        assert_eq!(get("V/V/V").unwrap().interval, "6M");
        assert_eq!(get("V/V/V").unwrap().of(), Some("V/V"));
        assert!(!get("viio7/V").unwrap().major);
    }

    #[test]
    fn test_applied_chords_are_pitches() {
        let applied = get("V7/V").unwrap();
        let ivl = (&applied).into_interval().unwrap();
        assert_eq!(ivl.name, "2M");
        assert_eq!(get(&ivl).unwrap().name, "II");
    }

    #[test]
    fn test_invalid_applied_chords() {
        for name in ["V/VIII", "V7/ii7", "V//V", "I/E/V", "V/V7"] {
            assert!(get(name).is_none(), "{name}");
        }
    }

    #[test]
    fn test_tokenize() {
        assert_eq!(
            tok("bVIIMaj7"),
            expect("bVIIMaj7", "b", "VII", "Maj7", None)
        );
        assert_eq!(tok("V7/V"), expect("V7/V", "", "V", "7", Some("V")));
        assert_eq!(
            tok("viio7/bVI/ii"),
            expect("viio7/bVI/ii", "", "vii", "o7", Some("bVI/ii"))
        );
        // a slash not followed by a degree stays in the chord type
        assert_eq!(tok("I/E"), expect("I/E", "", "I", "/E", None));
        assert_eq!(tok("C"), expect("", "", "", "", None));
        #[allow(deprecated)]
        let applied = tokenize_applied("viio7/bVI/ii");
        assert_eq!(applied, tokenize("viio7/bVI/ii"));
    }

    #[test]
    fn test_tokenize_chord_types_with_i_or_v() {
        assert_eq!(tok("viidim7"), expect("viidim7", "", "vii", "dim7", None));
        assert_eq!(tok("iimin7"), expect("iimin7", "", "ii", "min7", None));
        assert_eq!(tok("IVdim"), expect("IVdim", "", "IV", "dim", None));
        assert_eq!(tok("#ivmi7"), expect("#ivmi7", "#", "iv", "mi7", None));
        assert_eq!(
            tok("viidim7/V"),
            expect("viidim7/V", "", "vii", "dim7", Some("V"))
        );
        assert_eq!(tok("Idim/E"), expect("Idim/E", "", "I", "dim/E", None));
        let r = get("VIIdim7").unwrap();
        assert_eq!((r.step, r.alt, r.chord_type.as_str()), (6, 0, "dim7"));
        // the roman numeral still takes as many letters as it can
        assert_eq!(tok("VII"), expect("VII", "", "VII", "", None));
        assert_eq!(tok("viii"), expect("", "", "", "", None));
        assert_eq!(tok("V/v/E"), expect("", "", "", "", None));
    }
}
