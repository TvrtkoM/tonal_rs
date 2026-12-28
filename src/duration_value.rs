//! Note duration values (whole, half, quarter, …) and their fractions.
//!
//! Parse a duration name or shorthand (with dots, e.g. `"q.."`) into a
//! [`DurationValue`] with [`get`], reading its `value` and `fraction`. [`names`]
//! and [`shorthands`] enumerate the known values.

use std::{borrow::Cow, str::FromStr, sync::LazyLock};

use crate::{error::TonalParseError, pitch::Named, regexes};

/// A rhythmic fraction as `(numerator, denominator)`.
pub type Fraction = (f64, f64);

/// A note duration value with its fraction of a whole note.
#[derive(Debug, Clone, PartialEq)]
pub struct DurationValue {
    /// The value as a fraction of a whole note (a quarter note is `0.25`).
    pub value: f64,
    /// The parsed name, e.g. `"q."`.
    pub name: String,
    /// The value as an exact `(numerator, denominator)` fraction.
    pub fraction: Fraction,
    /// The single-letter shorthand, e.g. `"q"`.
    pub shorthand: &'static str,
    /// The trailing dots, e.g. `"."` or `".."`.
    pub dots: String,
    /// All names for this value, e.g. `["quarter", "crotchet"]`.
    pub names: &'static [&'static str],
}

impl Named for DurationValue {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for DurationValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

static VALUES: LazyLock<Vec<DurationValue>> = LazyLock::new(build_values);

fn build_values() -> Vec<DurationValue> {
    let mut v: Vec<DurationValue> = vec![];
    for &(denominator, shorthand, names) in DATA {
        let value = 1. / denominator;
        v.push(DurationValue {
            value,
            name: String::new(),
            fraction: if denominator < 1. {
                (value, 1.)
            } else {
                (1., denominator)
            },
            shorthand,
            dots: String::new(),
            names,
        });
    }
    v
}

/// All duration names, from largest to smallest.
pub fn names() -> Vec<&'static str> {
    let mut res: Vec<&'static str> = vec![];

    for duration in VALUES.iter() {
        res.extend_from_slice(duration.names);
    }

    res
}

/// All duration shorthands (`"w"`, `"h"`, `"q"`, …).
pub fn shorthands() -> Vec<&'static str> {
    VALUES.iter().map(|v| v.shorthand).collect()
}

/// Parse a duration name or shorthand (with optional dots) into a
/// [`DurationValue`].
///
/// Returns `None` for an unknown duration.
///
/// ```rust
/// use tonal_rs::duration_value;
/// assert_eq!(duration_value::get("q").unwrap().value, 0.25);
/// assert_eq!(duration_value::get("q").unwrap().fraction, (1.0, 4.0));
/// assert!(duration_value::get("zz").is_none());
/// ```
pub fn get(name: &str) -> Option<DurationValue> {
    let c = regexes::DURATION.captures(name)?;
    let simple = &c[1];
    let dots = c[2].to_string();
    let base = VALUES
        .iter()
        .find(|dur| dur.shorthand == simple || dur.names.contains(&simple))?;
    let fraction = calc_dots(base.fraction, dots.len());
    let value = fraction.0 / fraction.1;
    Some(DurationValue {
        value,
        name: name.to_string(),
        fraction,
        shorthand: base.shorthand,
        dots,
        names: base.names,
    })
}

impl TryFrom<&str> for DurationValue {
    type Error = TonalParseError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match get(value) {
            Some(parsed) => Ok(parsed),
            _ => Err(TonalParseError {
                entity: String::from("duration value"),
                input: value.to_string(),
            }),
        }
    }
}

impl FromStr for DurationValue {
    type Err = TonalParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        DurationValue::try_from(s)
    }
}

/// Get the value of a duration as a fraction of a whole note.
///
/// Returns `None` for an unknown duration.
///
/// ```rust
/// use tonal_rs::duration_value;
/// assert_eq!(duration_value::value("q"), Some(0.25));
/// assert_eq!(duration_value::value("zz"), None);
/// ```
pub fn value(name: &str) -> Option<f64> {
    get(name).map(|d| d.value)
}

/// Get the exact `(numerator, denominator)` fraction of a duration.
///
/// Returns `None` for an unknown duration.
///
/// ```rust
/// use tonal_rs::duration_value;
/// assert_eq!(duration_value::fraction("q"), Some((1.0, 4.0)));
/// assert_eq!(duration_value::fraction("zz"), None);
/// ```
pub fn fraction(name: &str) -> Option<Fraction> {
    get(name).map(|d| d.fraction)
}

fn calc_dots(fraction: Fraction, dots: usize) -> Fraction {
    let pow = (dots as f64).exp2();

    let mut numerator = fraction.0 * pow;
    let mut denominator = fraction.1 * pow;

    let base = numerator;

    for i in 0..dots {
        numerator += base / (i as f64 + 1.).exp2();
    }

    while numerator.rem_euclid(2.) == 0. && denominator.rem_euclid(2.) == 0. {
        numerator /= 2.;
        denominator /= 2.;
    }

    (numerator, denominator)
}

// source: https://en.wikipedia.org/wiki/Note_value
#[rustfmt::skip]
const DATA: &[(f64, &str, &[&str])] = &[
    (0.125, "dl", &["large", "duplex longa", "maxima", "octuple", "octuple whole"]),
    (0.25, "l", &["long", "longa"]),
    (0.5, "d", &["double whole", "double", "breve"]),
    (1.0, "w", &["whole", "semibreve"]),
    (2.0, "h", &["half", "minim"]),
    (4.0, "q", &["quarter", "crotchet"]),
    (8.0, "e", &["eighth", "quaver"]),
    (16.0, "s", &["sixteenth", "semiquaver"]),
    (32.0, "t", &["thirty-second", "demisemiquaver"]),
    (64.0, "sf", &["sixty-fourth", "hemidemisemiquaver"]),
    (128.0, "h", &["hundred twenty-eighth"]),
    (256.0, "th", &["two hundred fifty-sixth"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_shorthand() {
        let q = get("q").unwrap();
        assert_eq!(q.name, "q");
        assert_eq!(q.value, 0.25);
        assert_eq!(q.fraction, (1., 4.));
        assert_eq!(q.dots, "");
        assert_eq!(q.shorthand, "q");
        assert_eq!(q.names, ["quarter", "crotchet"]);

        let dl = get("dl.").unwrap();
        assert_eq!(dl.name, "dl.");
        assert_eq!(dl.dots, ".");
        assert_eq!(dl.value, 12.);
        assert_eq!(dl.fraction, (12., 1.));
        assert_eq!(
            dl.names,
            [
                "large",
                "duplex longa",
                "maxima",
                "octuple",
                "octuple whole"
            ]
        );
        assert_eq!(dl.shorthand, "dl");
    }

    #[test]
    fn test_get_long_name() {
        let d = get("large.").unwrap();
        assert_eq!(d.name, "large.");
        assert_eq!(d.shorthand, "dl");
    }

    #[test]
    fn test_value() {
        let map =
            |names: &[&str]| -> Vec<f64> { names.iter().map(|n| value(n).unwrap()).collect() };
        assert_eq!(map(&["dl", "dl.", "dl..", "dl..."]), [8., 12., 14., 15.]);
        assert_eq!(map(&["l", "l.", "l..", "l..."]), [4., 6., 7., 7.5]);
        assert_eq!(
            map(&["q", "q.", "q..", "q..."]),
            [0.25, 0.375, 0.4375, 0.46875]
        );
    }

    #[test]
    fn test_fraction() {
        let fr: Vec<Fraction> = ["w", "w.", "w..", "w..."]
            .iter()
            .map(|n| fraction(n).unwrap())
            .collect();
        assert_eq!(fr, [(1., 1.), (3., 2.), (7., 4.), (15., 8.)]);
        assert_eq!(fraction("zz"), None);
        assert_eq!(value("zz"), None);
    }

    #[test]
    fn test_shorthands() {
        assert_eq!(shorthands().join(","), "dl,l,d,w,h,q,e,s,t,sf,h,th");
    }

    #[test]
    fn test_names() {
        assert_eq!(
            names().join(","),
            "large,duplex longa,maxima,octuple,octuple whole,long,longa,double whole,double,breve,whole,semibreve,half,minim,quarter,crotchet,eighth,quaver,sixteenth,semiquaver,thirty-second,demisemiquaver,sixty-fourth,hemidemisemiquaver,hundred twenty-eighth,two hundred fifty-sixth"
        );
    }
}
