//! Shared, lazily-compiled regexes.
use std::sync::LazyLock;

use regex::Regex;

/// Tokenizes a note name into `(letter, accidental, octave, rest)`.
///
/// The octave needs at least one digit, so `"C-"` leaves `"-"` in the rest.
///
/// Shared by [`crate::pitch_note`] and [`crate::notation_scientific`].
pub(crate) static NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([a-gA-G]?)(#+|b+|x+|)(-?\d+|)\s*(.*)$").unwrap());

/// Matches a bare accidental string (only flats or only sharps).
pub(crate) static ACCIDENTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(b+|#+)$").unwrap());

/// Splits a duration shorthand into `(base, dots)`.
pub(crate) static DURATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^.]+)(\.*)$").unwrap());

/// Matches a time signature `numerator/denominator`, allowing additive
/// numerators (e.g. `3+2/8`).
pub(crate) static TIME_SIGNATURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+(?:\+\d)*)/(\d+)$").unwrap());

/// Tokenizes an interval in either tonal (number then quality) or shorthand
/// (quality then number) notation.
///
/// - group 1-2: tonal notation (number then quality)
/// - group 3-4: shorthand notation (quality then number)
pub(crate) static INTERVAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:([-+]?\d+)(d+|m|M|P|A+)|(A+|P|M|m|d+)([-+]?\d+))$").unwrap());

/// Tokenizes an ABC note into `(accidental, letter, octave)`.
pub(crate) static ABC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(_+|=|\^+|)([a-gA-G])([,']*)$").unwrap());

/// Tokenizes a roman numeral into `(accidental, numeral, chord type, applied)`.
///
/// The chord type is lazy, so a trailing `/<degree>` (`V7/V`, `V/V/ii`) is
/// read as the applied part, and anything else after a slash (the bass in
/// `I/E`) stays in the chord type. The chord type can't start with a numeral
/// letter, but an `i` or a `v` can follow another of its letters (`viidim7`).
pub(crate) static ROMAN_NUMERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(#+|b+|x+|)(IV|I{1,3}|VI{0,2}|iv|i{1,3}|vi{0,2})((?:[^IViv/][iv]?|/)*?)",
        r"((?:/(?:#+|b+|x+|)(?:IV|I{1,3}|VI{0,2}|iv|i{1,3}|vi{0,2}))*)$"
    ))
    .unwrap()
});

/// Matches one alteration token of a chord symbol: an optional `add`, then
/// a tone (`b9`, `#11`, `13`), an omission (`no3`), a suspension (`sus4`) or
/// a major seventh (`maj7`, `^7`).
pub(crate) static CHORD_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(add)?([b#+]?[0-9]+|no[35]|sus[24]?|maj7|Maj7|ma7|M7|Δ7|\^7)").unwrap()
});

/// Matches a diminished chord with a ninth or an eleventh (`dim9`, `o11`).
/// The caller checks that no digit follows.
pub(crate) static DIMINISHED_EXTENSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(dim|o|°)(9|11)").unwrap());

/// Matches a 12-bit chroma string.
pub(crate) static CHROMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[01]{12}$").unwrap());
