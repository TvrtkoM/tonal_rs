//! Parse note names into [`Note`] values.
//!
//! This module owns the [`Note`] type and its parsing from scientific-notation
//! strings such as `"C4"`, `"Bb"` or `"F##3"`. The higher-level [`note`](crate::note)
//! module builds on it. [`note`] is re-exported there as `note::get`.

use std::{borrow::Cow, str::FromStr};

use crate::{
    error::TonalParseError,
    pitch::{Named, Pitch, PitchCoordinates},
    regexes,
};

type NoteTokens = (String, String, String, String);

/// A parsed note with all of its computed properties.
///
/// Fields are private; read them through [`Note::parts`] or the accessors in
/// the [`note`](crate::note) module.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub(crate) step: usize,
    pub(crate) alt: i32,
    pub(crate) oct: Option<i32>,
    pub(crate) name: String,
    pub(crate) letter: char,
    pub(crate) acc: String,
    pub(crate) pc: String,
    pub(crate) chroma: i32,
    pub(crate) height: i32,
    pub(crate) coord: PitchCoordinates,
    pub(crate) midi: Option<i32>,
    pub(crate) freq: Option<f32>,
}

/// A borrowing, fully public view of a [`Note`]'s fields, returned by
/// [`Note::parts`].
#[derive(Clone, Copy, Debug)]
pub struct NoteParts<'a> {
    /// Diatonic step, `0` (C) to `6` (B).
    pub step: usize,
    /// Alteration in semitones (positive = sharps, negative = flats).
    pub alt: i32,
    /// Octave, if any.
    pub oct: Option<i32>,
    /// Full name, e.g. `"C#4"`.
    pub name: &'a str,
    /// Letter, e.g. `'C'`.
    pub letter: char,
    /// Accidentals, e.g. `"#"`.
    pub acc: &'a str,
    /// Pitch class (name without octave), e.g. `"C#"`.
    pub pc: &'a str,
    /// Chroma, the pitch class as a number 0–11.
    pub chroma: i32,
    /// Height in semitones.
    pub height: i32,
    /// Coordinates on the line of fifths.
    pub coord: PitchCoordinates,
    /// MIDI number, if in range and octave is present.
    pub midi: Option<i32>,
    /// Frequency in Hz, if octave is present.
    pub freq: Option<f32>,
}

impl Note {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> NoteParts<'_> {
        NoteParts {
            step: self.step,
            alt: self.alt,
            oct: self.oct,
            name: &self.name,
            letter: self.letter,
            acc: &self.acc,
            pc: &self.pc,
            chroma: self.chroma,
            height: self.height,
            coord: self.coord,
            midi: self.midi,
            freq: self.freq,
        }
    }
}

impl Named for Note {
    fn name(&self) -> Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Parse a note name into a [`Note`], or `None` if it is not a valid note.
///
/// ```rust
/// use tonal_rs::pitch_note;
/// assert_eq!(pitch_note::note("Bb4").unwrap().parts().midi, Some(70));
/// assert!(pitch_note::note("x").is_none());
/// ```
pub fn note(name: &str) -> Option<Note> {
    parse(name)
}

impl TryFrom<&Pitch> for Note {
    type Error = TonalParseError;
    fn try_from(p: &Pitch) -> Result<Self, Self::Error> {
        let name = p.name();
        note(&name).ok_or(TonalParseError {
            entity: String::from("note"),
            input: name.to_string(),
        })
    }
}

impl TryFrom<&str> for Note {
    type Error = TonalParseError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        note(s).ok_or_else(|| TonalParseError {
            entity: String::from("note"),
            input: s.to_string(),
        })
    }
}

impl FromStr for Note {
    type Err = TonalParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Note::try_from(s)
    }
}

/// Conversion into a [`Note`], implemented for note names (`&str`, `String`),
/// [`Note`] values and [`Pitch`] references.
///
/// This lets the [`note`](crate::note) functions accept either a name or an
/// already-parsed note.
pub trait IntoNote {
    /// Parse or convert `self` into a [`Note`], returning `None` if invalid.
    fn into_note(self) -> Option<Note>;
}

impl IntoNote for String {
    fn into_note(self) -> Option<Note> {
        note(&self)
    }
}

impl IntoNote for &str {
    fn into_note(self) -> Option<Note> {
        note(self)
    }
}

impl IntoNote for Note {
    fn into_note(self) -> Option<Note> {
        Some(self)
    }
}

impl IntoNote for &Note {
    fn into_note(self) -> Option<Note> {
        Some(self.clone())
    }
}

impl IntoNote for &Pitch {
    fn into_note(self) -> Option<Note> {
        Note::try_from(self).ok()
    }
}

/// Convert an accidental string into an alteration number
/// (`"#"` => `1`, `"bb"` => `-2`, `""` => `0`).
///
/// ```rust
/// use tonal_rs::pitch_note;
/// assert_eq!(pitch_note::acc_to_alt("#"), 1);
/// assert_eq!(pitch_note::acc_to_alt("bb"), -2);
/// ```
pub fn acc_to_alt(acc: &str) -> i32 {
    let len = acc.chars().count() as i32;
    acc.chars()
        .next()
        .map_or(len, |c| if c == 'b' { -len } else { len })
}

/// Convert an alteration number into an accidental string
/// (`1` => `"#"`, `-2` => `"bb"`, `0` => `""`).
///
/// ```rust
/// use tonal_rs::pitch_note;
/// assert_eq!(pitch_note::alt_to_acc(1), "#");
/// assert_eq!(pitch_note::alt_to_acc(0), "");
/// ```
pub fn alt_to_acc(alt: i32) -> String {
    if alt < 0 {
        "b".repeat(alt.unsigned_abs() as usize)
    } else {
        "#".repeat(alt as usize)
    }
}

pub(crate) fn tokenize_note(s: &str) -> NoteTokens {
    match regexes::NOTE.captures(s) {
        Some(c) => (
            c[1].to_uppercase(),
            c[2].replace('x', "##"),
            c[3].to_string(),
            c[4].to_string(),
        ),
        None => (String::new(), String::new(), String::new(), String::new()),
    }
}

fn parse(note_name: &str) -> Option<Note> {
    let (letter, acc, oct_str, rest) = tokenize_note(note_name);

    if letter.is_empty() || !rest.is_empty() {
        return None;
    }

    let letter = letter.chars().next().unwrap();
    let step = ((letter as usize) + 3) % 7;
    let alt = acc_to_alt(&acc);
    let oct = oct_str.parse::<i32>().ok();

    let pitch = Pitch {
        step,
        alt,
        oct,
        dir: None,
    };
    let coord = pitch.coordinates();
    let chroma = pitch.chroma();
    // note height differs from Pitch height: notes are MIDI aligned (+12),
    // pitch classes are chroma-based.
    let height = match oct {
        Some(_) => pitch.height() + 12,
        None => chroma - 12 * 99,
    };
    let midi = pitch.midi();
    let name = pitch.name().to_string();

    let pc = format!("{}{}", letter, acc);

    let freq = oct.map(|_| ((height as f32 - 69.) / 12.).exp2() * 440.);

    Some(Note {
        acc,
        alt,
        chroma,
        coord,
        freq,
        height,
        letter,
        midi,
        name,
        oct,
        pc,
        step,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::NoteCoordinates;

    // Build a NoteTokens tuple from &str, so the tokenize asserts read like the TS.
    fn tok(a: &str, b: &str, c: &str, d: &str) -> NoteTokens {
        (a.into(), b.into(), c.into(), d.into())
    }

    // note(n).height for each space-separated name (all names must be valid).
    fn heights(s: &str) -> Vec<i32> {
        s.split(' ').map(|n| note(n).unwrap().height).collect()
    }

    // note(n).midi for each space-separated name.
    fn midis(s: &str) -> Vec<Option<i32>> {
        s.split(' ').map(|n| note(n).unwrap().midi).collect()
    }

    // f32 comparison with relative tolerance (freq is f32 here; tonal uses f64).
    fn assert_close(a: f32, b: f32) {
        assert!(
            (a - b).abs() <= 1e-4 * b.abs().max(1.0),
            "expected {a} to be close to {b}"
        );
    }

    #[test]
    fn test_tokenize() {
        assert_eq!(tokenize_note("Cbb5 major"), tok("C", "bb", "5", "major"));
        assert_eq!(tokenize_note("Ax"), tok("A", "##", "", ""));
        assert_eq!(tokenize_note("CM"), tok("C", "", "", "M"));
        assert_eq!(tokenize_note("maj7"), tok("", "", "", "maj7"));
        assert_eq!(tokenize_note(""), tok("", "", "", ""));
        assert_eq!(tokenize_note("bb"), tok("B", "b", "", ""));
        assert_eq!(tokenize_note("##"), tok("", "##", "", ""));
        assert_eq!(tokenize_note(" |\n"), tok("", "", "", ""));
        assert_eq!(tokenize_note("C-"), tok("C", "", "", "-"));
        assert_eq!(tokenize_note("C-1"), tok("C", "", "-1", ""));
    }

    #[test]
    fn test_name_has_the_octave_as_a_number() {
        let names: Vec<String> = "C04 Eb004 F#09 C-0 B-00 C-01"
            .split(' ')
            .map(|n| note(n).unwrap().name)
            .collect();
        assert_eq!(names, ["C4", "Eb4", "F#9", "C0", "B0", "C-1"]);
        assert_eq!(note("C04"), note("C4"));
        assert_eq!(note("C-0"), note("C0"));
    }

    #[test]
    fn test_minus_sign_without_octave_is_not_a_note() {
        assert!(note("C-").is_none());
        assert!(note("Bb-").is_none());
        assert_eq!(note("C-4").unwrap().name, "C-4");
    }

    #[test]
    fn test_properties() {
        let n = note("A4").unwrap();
        assert_eq!(n.name, "A4");
        assert_eq!(n.letter, 'A');
        assert_eq!(n.acc, "");
        assert_eq!(n.pc, "A");
        assert_eq!(n.step, 5);
        assert_eq!(n.alt, 0);
        assert_eq!(n.oct, Some(4));
        assert_eq!(n.coord, PitchCoordinates::Note(NoteCoordinates(3, 3)));
        assert_eq!(n.height, 69);
        assert_eq!(n.chroma, 9);
        assert_eq!(n.midi, Some(69));
        assert_close(n.freq.unwrap(), 440.0);
    }

    #[test]
    fn test_roundtrip_from_note_name() {
        // TS: note(note("C4")) === note("C4"). Here we re-parse a note's own name.
        let c4 = note("C4").unwrap();
        assert_eq!(note(&c4.name), note("C4"));
    }

    #[test]
    fn test_height() {
        assert_eq!(heights("C4 D4 E4 F4 G4"), [60, 62, 64, 65, 67]);
        assert_eq!(heights("B-2 C-1 D-1"), [-1, 0, 2]);
        assert_eq!(heights("F9 G9 A9"), [125, 127, 129]);
        assert_eq!(heights("C-4 D-4 E-4 F-4 G-4"), [-36, -34, -32, -31, -29]);
        assert_eq!(heights("C D E F G"), [-1188, -1186, -1184, -1183, -1181]);
        // enharmonic notes (with octave)
        assert_eq!(
            heights("Cb4 Cbb4 Cbbb4 B#4 B##4 B###4"),
            heights("B3 Bb3 Bbb3 C5 C#5 C##5"),
        );
        // enharmonic pitch classes (folded by chroma)
        assert_eq!(
            heights("Cb Cbb Cbbb B# B## B###"),
            heights("B Bb Bbb C C# C##"),
        );
    }

    #[test]
    fn test_midi() {
        assert_eq!(
            midis("C4 D4 E4 F4 G4"),
            [Some(60), Some(62), Some(64), Some(65), Some(67)]
        );
        assert_eq!(midis("B-2 C-1 D-1"), [None, Some(0), Some(2)]);
        assert_eq!(midis("F9 G9 A9"), [Some(125), Some(127), None]);
        assert_eq!(midis("C-4 D-4 E-4 F-4"), [None, None, None, None]);
        assert_eq!(midis("C D E F"), [None, None, None, None]);
    }

    #[test]
    fn test_freq() {
        assert_close(note("C4").unwrap().freq.unwrap(), 261.625_57);
        assert_close(note("B-2").unwrap().freq.unwrap(), 7.716_926_6);
        assert_close(note("F9").unwrap().freq.unwrap(), 11175.303);
        assert_close(note("C-4").unwrap().freq.unwrap(), 1.021_974_9);
        assert_eq!(note("C").unwrap().freq, None);
        // TS: note("x").freq === null. Here "x" is not a valid note at all.
        assert!(note("x").is_none());
    }

    #[test]
    fn test_from_pitch() {
        let pitch = |step, alt, oct| Pitch {
            step,
            alt,
            oct,
            dir: None,
        };

        assert_eq!(Note::try_from(&pitch(1, -1, None)).unwrap().name, "Db");
        assert_eq!(Note::try_from(&pitch(2, 1, None)).unwrap().name, "E#");
        assert_eq!(Note::try_from(&pitch(2, 1, Some(4))).unwrap().name, "E#4");
        assert_eq!(Note::try_from(&pitch(5, 0, None)).unwrap().name, "A");
        // out-of-range step -> no letter -> invalid
        assert!(Note::try_from(&pitch(8, 0, None)).is_err());
        // NOTE: the TS `{ step: -1 }` case is unrepresentable here because `step`
        // is `usize`; the type system rules out negative steps entirely.
    }

    #[test]
    fn test_invalid_returns_none() {
        // TS returns a frozen NoNote object with empty:true; we return None.
        assert!(note("").is_none());
        assert!(note("blah").is_none());
        assert!(note("x").is_none());
        assert!(note("C4 major").is_none()); // trailing text -> not a note
    }

    #[test]
    fn test_try_from_str_error() {
        assert!(Note::try_from("A4").is_ok());
        let err = Note::try_from("x").unwrap_err();
        assert_eq!(
            err,
            TonalParseError {
                entity: "note".into(),
                input: "x".into()
            }
        );
    }

    #[test]
    fn test_acc_to_alt() {
        assert_eq!(acc_to_alt(""), 0);
        assert_eq!(acc_to_alt("b"), -1);
        assert_eq!(acc_to_alt("bb"), -2);
        assert_eq!(acc_to_alt("#"), 1);
        assert_eq!(acc_to_alt("##"), 2);
    }

    #[test]
    fn test_alt_to_acc() {
        assert_eq!(alt_to_acc(0), "");
        assert_eq!(alt_to_acc(-1), "b");
        assert_eq!(alt_to_acc(-2), "bb");
        assert_eq!(alt_to_acc(1), "#");
        assert_eq!(alt_to_acc(2), "##");
    }
}
