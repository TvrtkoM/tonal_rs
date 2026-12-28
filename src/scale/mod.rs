//! Build and query scales.
//!
//! A scale pairs a scale type (see [`scale_type`](crate::scale_type)) with a
//! tonic. Use [`get`] to build a [`Scale`] from a name like `"C major"`,
//! reading its `notes`, `intervals` and related data. Other functions detect
//! scales from notes ([`detect`]) or rank the scales that fit notes and chords
//! ([`rank`]), find related scales ([`extended`], [`reduced`]), and map
//! degrees or steps to notes ([`degrees`], [`steps`], [`altered_degrees`],
//! [`altered_steps`]).
//!
//! Within a scale, [`transpose_by_steps`] moves a note by scale steps,
//! [`nearest`] finds the closest scale note and [`approaches`] the notes that
//! lead to a target. [`chords`] builds the chord on each degree,
//! [`scale_chords`] lists the chord types that fit in a scale, and
//! [`outside`] tells which chord notes are not in it.

mod rank;

use std::{borrow::Cow, collections::HashSet, str::FromStr};

pub use self::rank::{RankOptions, RankedScale, rank};
use crate::{
    chord::get as get_chord,
    chord_detect::{DetectOptions, detect as detect_chord},
    chord_type::{ChordType, all as chord_types, get as get_chord_type},
    collection::{range, rotate, rotated},
    error::TonalParseError,
    midi::ToMidi,
    note::{enharmonic, from_midi, simplify, sorted_uniq_names},
    pcset::{chroma, is_chroma, is_subset_of, is_superset_of, modes},
    pitch::Named,
    pitch_distance::{tonic_intervals_transposer, transpose, transpose_with_coord},
    pitch_interval::IntoInterval,
    pitch_note::{IntoNote, Note},
    scale_type::{all as scale_types, get as get_scale_type, names as scale_type_names},
};

/// A scale: a scale type applied to a tonic, with its resulting notes.
///
/// Fields are private; read them through [`Scale::parts`].
#[derive(Debug, Clone, PartialEq)]
pub struct Scale {
    pub(crate) name: String,
    pub(crate) set_num: i32,
    pub(crate) chroma: &'static str,
    pub(crate) normalized: &'static str,
    pub(crate) intervals: &'static [String],
    pub(crate) aliases: &'static [String],
    pub(crate) tonic: String,
    pub(crate) kind: String,
    pub(crate) notes: Vec<String>,
    pub(crate) family: Option<&'static str>,
    pub(crate) degree: Option<u32>,
}

/// A borrowing, fully public view of a [`Scale`]'s fields, returned by
/// [`Scale::parts`].
#[derive(Clone, Copy, Debug)]
pub struct ScaleParts<'a> {
    /// Full name, e.g. `"C major"` (or just the type when there is no tonic).
    pub name: &'a str,
    /// Set number of the scale type.
    pub set_num: i32,
    /// Chroma bitmap of the scale type.
    pub chroma: &'a str,
    /// Rotation-invariant chroma.
    pub normalized: &'a str,
    /// Intervals from the tonic.
    pub intervals: &'a [String],
    /// Alternative type names.
    pub aliases: &'a [String],
    /// The tonic note, or `None` if the scale has no tonic.
    pub tonic: Option<&'a str>,
    /// The scale-type name, e.g. `"major"`.
    pub kind: &'a str,
    /// The scale notes (empty when there is no tonic).
    pub notes: &'a [String],
}

impl Scale {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> ScaleParts<'_> {
        ScaleParts {
            name: &self.name,
            set_num: self.set_num,
            chroma: self.chroma,
            normalized: self.normalized,
            intervals: self.intervals,
            aliases: self.aliases,
            tonic: Some(self.tonic.as_str()).filter(|t| !t.is_empty()),
            kind: &self.kind,
            notes: &self.notes,
        }
    }

    /// The name of the scale family the scale type is a mode of, as
    /// [`ScaleType::family`](crate::scale_type::ScaleType::family) gives it.
    ///
    /// ```rust
    /// use tonal_rs::scale;
    /// assert_eq!(scale::get("D dorian").unwrap().family(), Some("major"));
    /// assert_eq!(scale::get("C chromatic").unwrap().family(), None);
    /// ```
    pub fn family(&self) -> Option<&'static str> {
        self.family
    }

    /// The 1-based position of the scale type among the modes of its
    /// [`family`](Scale::family), as
    /// [`ScaleType::degree`](crate::scale_type::ScaleType::degree) gives it.
    ///
    /// ```rust
    /// use tonal_rs::scale;
    /// assert_eq!(scale::get("C major").unwrap().degree(), Some(1));
    /// assert_eq!(scale::get("A minor").unwrap().degree(), Some(6));
    /// assert_eq!(scale::get("C chromatic").unwrap().degree(), None);
    /// ```
    pub fn degree(&self) -> Option<u32> {
        self.degree
    }
}

impl Named for Scale {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for Scale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Split a scale name into `(tonic, type)`.
///
/// The type is the text after the first space, in lower case, also when the
/// tonic's name is longer than the text it was read from (`Cx` is `C##`).
///
/// ```rust
/// use tonal_rs::scale;
/// let (tonic, kind) = scale::tokenize("C major");
/// assert_eq!(tonic, "C");
/// assert_eq!(kind, "major");
/// assert_eq!(scale::tokenize("Cx major"), ("C##".into(), "major".into()));
/// ```
pub fn tokenize(name: &str) -> (String, String) {
    let head = match name.find(' ') {
        Some(i) => &name[..i],
        None => "",
    };

    let Some(tonic) = head.into_note() else {
        let Some(n) = name.into_note() else {
            return (String::new(), name.to_lowercase());
        };
        return (n.name, String::new());
    };

    // the type starts after the space: the tonic's name can be longer than
    // the text it was read from ("Cx" is "C##")
    let typ = name[head.len() + 1..].to_lowercase();

    (tonic.name, typ)
}

/// All known scale-type names.
pub fn names() -> Vec<&'static str> {
    scale_type_names()
}

fn parse_tuple(src: (&str, &str)) -> Option<Scale> {
    let note = src.0.into_note();
    let tonic = note.map_or(String::new(), |n| n.name);
    let st = get_scale_type(src.1)?;

    let kind = &st.name;
    let notes = if !tonic.is_empty() {
        st.intervals
            .iter()
            .map(|i| transpose(tonic.as_str(), i.as_str()))
            .collect()
    } else {
        Vec::new()
    };

    let name = if tonic.is_empty() {
        kind.clone()
    } else {
        format!("{tonic} {kind}")
    };

    Some(Scale {
        name,
        normalized: st.normalized.as_str(),
        intervals: st.intervals.as_slice(),
        kind: kind.clone(),
        set_num: st.set_num,
        chroma: st.chroma.as_str(),
        aliases: &st.aliases,
        tonic,
        notes,
        family: st.family(),
        degree: st.degree(),
    })
}

fn parse_str(src: &str) -> Option<Scale> {
    let (t1, t2) = tokenize(src);
    parse_tuple((t1.as_str(), t2.as_str()))
}

/// Conversion into a [`Scale`], implemented for a name (`&str`) or a
/// `(tonic, type)` tuple.
pub trait IntoScale {
    /// Parse or build a [`Scale`], returning `None` if the type is unknown.
    fn into_scale(self) -> Option<Scale>;
}

impl IntoScale for &str {
    fn into_scale(self) -> Option<Scale> {
        parse_str(self)
    }
}

impl IntoScale for (&str, &str) {
    fn into_scale(self) -> Option<Scale> {
        parse_tuple(self)
    }
}

impl TryFrom<&str> for Scale {
    type Error = TonalParseError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value.into_scale() {
            Some(parsed) => Ok(parsed),
            _ => Err(TonalParseError {
                entity: String::from("scale"),
                input: value.to_string(),
            }),
        }
    }
}

impl FromStr for Scale {
    type Err = TonalParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Scale::try_from(s)
    }
}

/// Get a [`Scale`] from a name or `(tonic, type)` tuple.
///
/// Returns `None` for an unknown scale type.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(
///     scale::get("C major").unwrap().parts().notes.to_vec(),
///     ["C", "D", "E", "F", "G", "A", "B"],
/// );
/// assert!(scale::get("C nope").is_none());
/// ```
pub fn get<T: IntoScale>(src: T) -> Option<Scale> {
    src.into_scale()
}

/// Options for [`detect`].
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleDetectOptions};
/// let exact = ScaleDetectOptions { exact_match: true, ..Default::default() };
/// assert_eq!(scale::detect(&["D", "E", "F#", "A", "B"], exact), ["D major pentatonic"]);
/// let from_b = ScaleDetectOptions { tonic: Some("B".into()), exact_match: true };
/// assert_eq!(scale::detect(&["D", "E", "F#", "A", "B"], from_b), ["B minor pentatonic"]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct ScaleDetectOptions {
    /// The tonic of the detected scales, instead of the first note.
    pub tonic: Option<String>,
    /// Only the scale with exactly these notes, without the scales that
    /// contain them and more.
    pub exact_match: bool,
}

/// Detect the scales that a set of notes could belong to.
///
/// The first note (or `options.tonic`) is used as the tonic. With
/// `exact_match`, only scales matching the notes exactly are returned;
/// otherwise supersets are included too. Returns an empty vector when no notes
/// are given or the tonic is invalid.
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleDetectOptions};
/// let found = scale::detect(&["C", "D", "E", "F", "G", "A", "B"], ScaleDetectOptions::default());
/// assert_eq!(found[0], "C major");
/// ```
pub fn detect(notes: &[&str], options: ScaleDetectOptions) -> Vec<String> {
    // A list of notes always has a chroma, so this only guards the type.
    let Some(notes_chroma) = chroma(notes) else {
        return Vec::new();
    };
    let tonic = if let Some(t) = options.tonic {
        t.as_str().into_note()
    } else if !notes.is_empty() {
        notes.first().unwrap().into_note()
    } else {
        "".into_note()
    };
    let tonic_ref = tonic.as_ref();
    let tonic_chroma = tonic_ref.map(|t| t.chroma);
    let tonic_name = tonic_ref.map_or(String::new(), |t| t.name.clone());

    let Some(tonic_chroma) = tonic_chroma else {
        return Vec::new();
    };

    let mut pitch_classes: Vec<char> = notes_chroma.chars().collect();
    if let Some(slot) = pitch_classes.get_mut(tonic_chroma as usize) {
        *slot = '1';
    }
    rotate(tonic_chroma, &mut pitch_classes[..]);

    let scale_chroma: String = pitch_classes.iter().collect();

    let m = scale_types().iter().find(|st| st.chroma == scale_chroma);

    let mut results: Vec<String> = vec![];

    if let Some(m) = m {
        results.push(format!("{} {}", tonic_name, m.name));
    }

    if options.exact_match {
        return results;
    }

    for name in extended(&scale_chroma).iter() {
        results.push(format!("{} {}", tonic_name, name))
    }

    results
}

/// Get the names of all scales that are supersets of the given scale (contain
/// all its notes and at least one more).
///
/// Accepts a scale name or a chroma string. Returns an empty vector for invalid
/// input.
pub fn extended(name: &str) -> Vec<String> {
    let chroma = if is_chroma(name) {
        name
    } else {
        get(name).map_or("", |s| s.chroma)
    };
    let is_superset = is_superset_of(chroma);

    scale_types()
        .iter()
        .filter_map(|st| {
            if is_superset(&st.chroma) {
                Some(st.name.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Get the names of all scales that are subsets of the given scale (all their
/// notes are contained in it).
///
/// Returns an empty vector for invalid input.
pub fn reduced(name: &str) -> Vec<String> {
    let chroma = get(name).map_or("", |s| s.chroma);
    let is_subset = is_subset_of(chroma);

    scale_types()
        .iter()
        .filter_map(|st| {
            if is_subset(&st.chroma) {
                Some(st.name.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Get the unique pitch classes of a set of notes, sorted starting from the
/// first note as tonic.
///
/// Returns an empty vector for an empty input.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::scale_notes(&["C4", "e3", "g3"]), ["C", "E", "G"]);
/// assert_eq!(scale::scale_notes(&["C4", "c3", "C5", "C4", "c4"]), ["C"]);
/// ```
pub fn scale_notes(notes: &[&str]) -> Vec<String> {
    let pcset: Vec<_> = notes
        .iter()
        .filter_map(|n| {
            let note = n.into_note();
            note.map(|ni| ni.pc)
        })
        .collect();
    let Some(tonic) = pcset.first() else {
        return vec![];
    };
    let scale = sorted_uniq_names(&pcset);
    let Some(pos) = scale.iter().position(|x| x == tonic) else {
        return vec![];
    };
    rotated(pos as i32, &scale)
}

/// Get the modes of a scale as `(tonic, mode_name)` pairs.
///
/// Only rotations that correspond to a named scale are included. Returns an
/// empty vector for an invalid scale.
///
/// ```rust
/// use tonal_rs::scale;
/// let modes = scale::mode_names("C major");
/// assert_eq!(modes[0].0, "C");
/// assert_eq!(modes[0].1, "major");
/// assert_eq!(modes[1].1, "dorian");
/// ```
pub fn mode_names(name: &str) -> Vec<(String, String)> {
    let s = get(name);

    let Some(s) = s else {
        return Vec::new();
    };

    let tonics = if s.tonic.is_empty() {
        s.intervals
    } else {
        s.notes.as_slice()
    };

    modes(s.chroma, true)
        .iter()
        .enumerate()
        .filter_map(|(i, chroma)| {
            let mode_name = get(chroma.as_str()).map(|s| s.name)?;
            Some((tonics[i].clone(), mode_name))
        })
        .collect()
}

/// Conversion into a list of scale notes, implemented for a scale name
/// (`&str`) or an explicit slice of note names.
pub trait IntoScaleNotes {
    /// The scale notes.
    fn into_scale_notes(self) -> Vec<String>;
}

impl IntoScaleNotes for &str {
    fn into_scale_notes(self) -> Vec<String> {
        self.into_scale().map_or(Vec::new(), |s| s.notes)
    }
}

impl IntoScaleNotes for &[&str] {
    fn into_scale_notes(self) -> Vec<String> {
        scale_notes(self)
    }
}

fn get_note_name_of<S, M>(scale: S) -> impl Fn(M) -> Option<String>
where
    S: IntoScaleNotes,
    M: ToMidi,
{
    let names = scale.into_scale_notes();
    let chromas: Vec<_> = names
        .iter()
        // safe to unwrap . names has valid note names
        .map(|n| n.as_str().into_note().unwrap().chroma)
        .collect();

    move |note_or_midi: M| -> Option<String> {
        let midi = note_or_midi.to_midi()?;
        let curr_note = from_midi(midi).as_str().into_note()?;
        let pos = chromas.iter().position(|&c| c == curr_note.chroma)?;
        let enh = enharmonic(curr_note.name.as_str(), names.get(pos).map(|s| s.as_str()));
        if enh.is_empty() { None } else { Some(enh) }
    }
}

/// Build a function returning the scale notes between two notes (inclusive).
///
/// The returned function yields an empty vector if either endpoint is invalid.
///
/// ```rust
/// use tonal_rs::scale;
/// let range = scale::range_of("C major");
/// let notes = range("C4", "C5");
/// assert_eq!(notes.first().unwrap(), "C4");
/// assert_eq!(notes.last().unwrap(), "C5");
/// ```
pub fn range_of<S: IntoScaleNotes>(scale: S) -> impl Fn(&str, &str) -> Vec<String> {
    let get_name = get_note_name_of(scale);

    move |from, to| {
        let [Some(from), Some(to)] = [from, to].map(|n| n.into_note().and_then(|n| n.midi)) else {
            return vec![];
        };

        range(from, to).iter().flat_map(|&m| get_name(m)).collect()
    }
}

/// Build a function mapping a 1-based scale degree to a note.
///
/// Degree `0` returns an empty string; negative degrees descend.
///
/// ```rust
/// use tonal_rs::scale;
/// let d = scale::degrees("C major");
/// assert_eq!(d(1), "C");
/// assert_eq!(d(2), "D");
/// assert_eq!(d(0), "");
/// ```
pub fn degrees<S: IntoScale>(s: S) -> impl Fn(i32) -> String {
    let (intervals, tonic) = match get(s) {
        Some(s) => (s.intervals.to_owned(), Some(s.tonic)),
        None => (vec![], None),
    };
    let transpose = tonic_intervals_transposer(intervals, tonic);
    move |degree| {
        if degree == 0 {
            String::new()
        } else {
            transpose(if degree > 0 { degree - 1 } else { degree })
        }
    }
}

/// Build a function mapping a 0-based scale step to a note.
///
/// Like [`degrees`] but 0-indexed: step `0` is the tonic.
///
/// ```rust
/// use tonal_rs::scale;
/// let s = scale::steps("C major");
/// assert_eq!(s(0), "C");
/// assert_eq!(s(1), "D");
/// ```
pub fn steps<S: IntoScale>(s: S) -> impl Fn(i32) -> String {
    let (intervals, tonic) = match get(s) {
        Some(s) => (s.intervals.to_owned(), Some(s.tonic)),
        None => (Vec::new(), None),
    };
    tonic_intervals_transposer(intervals, tonic)
}

// A scale step written as a number followed by accidentals ("7b", "4#",
// "-2b", "3"): the number and the alteration in semitones.
fn parse_step(step: &str) -> Option<(i32, i32)> {
    let start = usize::from(step.starts_with('-'));
    let end = step[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(step.len(), |i| start + i);
    if end == start {
        return None;
    }
    let num = step[..end].parse::<i32>().ok()?;
    let acc = &step[end..];
    let count = i32::try_from(acc.len()).ok()?;
    let alt = if acc.bytes().all(|b| b == b'#') {
        count
    } else if acc.bytes().all(|b| b == b'b') {
        -count
    } else {
        return None;
    };
    Some((num, alt))
}

// Raise or lower a note by chromatic semitones, keeping its letter.
fn alter(note_name: String, alt: i32) -> String {
    if alt == 0 {
        return note_name;
    }
    match (alt.checked_mul(7), alt.checked_mul(-4)) {
        (Some(fifths), Some(octaves)) => {
            transpose_with_coord(note_name.as_str(), (fifths, octaves))
        }
        _ => String::new(),
    }
}

/// Build a function mapping a 1-based scale degree, written with accidentals
/// after the number, to a note.
///
/// The degree is a whole number followed by `#` or `b` signs (`"7b"`, `"4#"`,
/// `"-2b"`, `"3"`): the scale degree raised or lowered, keeping its letter.
/// Without accidentals it is [`degrees`]. The accidentals go after the
/// number: `"b7"` is an interval name, not a scale degree, and gives an empty
/// string, as do degree `0`, any other text and a scale without tonic.
///
/// ```rust
/// use tonal_rs::scale;
/// let c_major = scale::altered_degrees("C major");
/// assert_eq!(c_major("7b"), "Bb");
/// assert_eq!(c_major("4#"), "F#");
/// assert_eq!(c_major("3"), "E");
/// assert_eq!(c_major("b7"), "");
/// assert_eq!(scale::altered_degrees("A major")("7b"), "G");
/// assert_eq!(scale::altered_degrees("C4 major")("-2b"), "Ab3");
/// ```
pub fn altered_degrees<S: IntoScale>(s: S) -> impl Fn(&str) -> String {
    let degree = degrees(s);
    move |step| match parse_step(step) {
        Some((num, alt)) => alter(degree(num), alt),
        None => String::new(),
    }
}

/// Build a function mapping a 0-based scale step, written with accidentals
/// after the number, to a note.
///
/// It is [`altered_degrees`] counted from 0, as [`steps`] is [`degrees`]:
/// step `"0"` is the tonic, negative steps go down, and `"6b"` is the 7th
/// scale note lowered. An invalid step or a scale without tonic gives an
/// empty string.
///
/// ```rust
/// use tonal_rs::scale;
/// let c4_major = scale::altered_steps("C4 major");
/// assert_eq!(c4_major("6b"), "Bb4");
/// assert_eq!(c4_major("0"), "C4");
/// assert_eq!(c4_major("-1b"), "Bb3");
/// assert_eq!(c4_major("#4"), "");
/// ```
pub fn altered_steps<S: IntoScale>(s: S) -> impl Fn(&str) -> String {
    let step_name = steps(s);
    move |step| match parse_step(step) {
        Some((num, alt)) => alter(step_name(num), alt),
        None => String::new(),
    }
}

/// Get the chord types whose notes all fit in a scale, as their first
/// symbol.
///
/// A chord type fits when its pitch classes are a proper subset of the
/// scale's. Returns an empty vector for an unknown scale.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::scale_chords("pentatonic"), ["5", "M", "6", "sus2", "Madd9"]);
/// assert!(scale::scale_chords("none").is_empty());
/// ```
pub fn scale_chords(name: &str) -> Vec<String> {
    let chroma = get(name).map_or("", |s| s.chroma);
    let in_scale = is_subset_of(chroma);
    chord_types()
        .iter()
        .filter(|ct| in_scale(ct.chroma.as_str()))
        .map(|ct| ct.aliases.first().cloned().unwrap_or_default())
        .collect()
}

/// Get the notes of a chord that are not in a scale, as pitch classes.
///
/// The scale and the chord are names (`"C major"`, `"Bb7"`); use
/// [`outside_notes`] for lists of notes. The notes keep the chord's
/// spelling and order, each pitch class once, and an enharmonic note counts
/// as in the scale (`Gb` is in D major). An invalid scale or chord, or a
/// scale without tonic, gives an empty vector.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::outside("C major", "Bb7"), ["Bb", "Ab"]);
/// assert_eq!(scale::outside("C major", "G7(b9)"), ["Ab"]);
/// assert!(scale::outside("C major", "Dm7").is_empty());
/// ```
pub fn outside(scale: &str, chord: &str) -> Vec<String> {
    let scale_notes = get(scale).map(|s| s.notes).unwrap_or_default();
    let chord_notes = get_chord(chord).map(|c| c.notes).unwrap_or_default();
    outside_of(&scale_notes, &chord_notes)
}

/// Get the notes of a list that are not in a list of scale notes, as pitch
/// classes.
///
/// It is [`outside`] for lists of note names, with or without octaves.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::outside_notes(&["C", "D", "E", "G", "A"], &["F"]), ["F"]);
/// assert_eq!(
///     scale::outside_notes(&["A", "B", "C", "D", "E", "F", "G"], &["E4", "G#4", "B4"]),
///     ["G#"],
/// );
/// assert!(scale::outside_notes(&[], &["C"]).is_empty());
/// ```
pub fn outside_notes(scale: &[&str], chord: &[&str]) -> Vec<String> {
    outside_of(scale, chord)
}

fn outside_of<A: AsRef<str>, B: AsRef<str>>(scale: &[A], chord: &[B]) -> Vec<String> {
    let scale: Vec<&str> = scale.iter().map(|n| n.as_ref()).collect();
    // A list of notes always has a chroma, so this only guards the type.
    let Some(in_scale) = chroma(&scale[..]).map(String::into_bytes) else {
        return Vec::new();
    };
    if !in_scale.contains(&b'1') {
        return Vec::new();
    }
    let mut seen = [false; 12];
    chord
        .iter()
        .filter_map(|n| n.as_ref().into_note())
        .filter(|n| {
            let c = n.chroma as usize;
            !std::mem::replace(&mut seen[c], true) && in_scale[c] == b'0'
        })
        .map(|n| n.pc)
        .collect()
}

// The steps of a scale, counted from its tonic in octave 4, and the step
// closest to a note height.
struct ScaleStepper<F: Fn(i32) -> String> {
    step_name: F,
    // the semitones of each scale interval
    semitones: Vec<i32>,
    ref_height: i32,
}

fn scale_stepper(scale: &str) -> Option<ScaleStepper<impl Fn(i32) -> String>> {
    let s = get(scale)?;
    let pc = s.tonic.as_str().into_note()?.pc;
    if s.intervals.is_empty() {
        return None;
    }
    let semitones = s
        .intervals
        .iter()
        .map(|ivl| ivl.as_str().into_interval().map(|i| i.semitones))
        .collect::<Option<Vec<i32>>>()?;
    let reference = format!("{pc}4");
    let ref_height = reference.as_str().into_note()?.height;
    let step_name = tonic_intervals_transposer(s.intervals.to_vec(), Some(reference));
    Some(ScaleStepper {
        step_name,
        semitones,
        ref_height,
    })
}

impl<F: Fn(i32) -> String> ScaleStepper<F> {
    // The height of a step: the height of its note.
    fn height(&self, step: i64) -> i64 {
        let len = self.semitones.len() as i64;
        let index = step.rem_euclid(len) as usize;
        i64::from(self.ref_height) + 12 * step.div_euclid(len) + i64::from(self.semitones[index])
    }

    // The step closest to a height (ties go up) and its distance in
    // semitones, positive when the step is above.
    fn closest(&self, height: i32) -> Option<(i32, i32)> {
        let len = self.semitones.len() as i64;
        let height = i64::from(height);
        let base = (height - i64::from(self.ref_height)).div_euclid(12) * len;
        let mut best: Option<(i64, i64)> = None;
        for step in base - 1..=base + len {
            let d = self.height(step) - height;
            let closer = match best {
                None => true,
                Some((_, dist)) => d.abs() < dist.abs() || (d == -dist && d > 0),
            };
            if closer {
                best = Some((step, d));
            }
        }
        let (step, dist) = best?;
        Some((i32::try_from(step).ok()?, i32::try_from(dist).ok()?))
    }
}

// The height of a note: a pitch class is placed in octave 4.
fn height_of(n: &Note) -> Option<i32> {
    match n.oct {
        Some(_) => Some(n.height),
        None => format!("{}4", n.pc).into_note().map(|n| n.height),
    }
}

/// Transpose a note of a scale by a number of scale steps.
///
/// The note can be a pitch class or have an octave, and the result is the
/// same. Enharmonic notes are the same note (`B#3` is the `C4` of C major),
/// and the result is spelled as in the scale. A note that isn't in the
/// scale, an invalid note or a scale without tonic gives an empty string:
/// use [`nearest`] to move a note into the scale first.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::transpose_by_steps("C major", "E4", 2), "G4");
/// assert_eq!(scale::transpose_by_steps("C major", "E4", -3), "B3");
/// assert_eq!(scale::transpose_by_steps("C major", "E", 2), "G");
/// assert_eq!(scale::transpose_by_steps("C major", "F#4", 1), "");
/// ```
pub fn transpose_by_steps(scale: &str, note: &str, steps: i32) -> String {
    let Some(n) = note.into_note() else {
        return String::new();
    };
    let Some(stepper) = scale_stepper(scale) else {
        return String::new();
    };
    let Some((step, 0)) = height_of(&n).and_then(|h| stepper.closest(h)) else {
        return String::new();
    };
    let Some(to) = step.checked_add(steps) else {
        return String::new();
    };
    let name = (stepper.step_name)(to);
    if n.oct.is_some() {
        name
    } else {
        name.into_note().map(|n| n.pc).unwrap_or_default()
    }
}

/// Find the scale note closest to a note, by pitch.
///
/// A note halfway between two scale notes goes up, so `F#4` and `Gb4` both
/// give `G4` in C major. The result is spelled as in the scale, and it's a
/// pitch class if the note is a pitch class. An invalid note or a scale
/// without tonic gives an empty string.
///
/// ```rust
/// use tonal_rs::scale;
/// assert_eq!(scale::nearest("C major", "F#4"), "G4");
/// assert_eq!(scale::nearest("C major", "Gb4"), "G4");
/// assert_eq!(scale::nearest("C major", "Eb"), "E");
/// assert_eq!(scale::nearest("C major", "B#3"), "C4");
/// assert_eq!(scale::nearest("C minor pentatonic", "D4"), "Eb4");
/// ```
pub fn nearest(scale: &str, note: &str) -> String {
    let Some(n) = note.into_note() else {
        return String::new();
    };
    let Some(stepper) = scale_stepper(scale) else {
        return String::new();
    };
    let Some((step, _)) = height_of(&n).and_then(|h| stepper.closest(h)) else {
        return String::new();
    };
    let name = (stepper.step_name)(step);
    if n.oct.is_some() {
        name
    } else {
        name.into_note().map(|n| n.pc).unwrap_or_default()
    }
}

/// A chord built on a scale degree, returned by [`chords`].
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleChord};
/// assert_eq!(
///     scale::chords("C major", Default::default())[1],
///     ScaleChord { degree: 2, notes: vec!["D".into(), "F".into(), "A".into()], symbol: Some("Dm".into()) },
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleChord {
    /// The scale degree of the root, from 1.
    pub degree: u32,
    /// The notes, with octaves if the scale tonic has one.
    pub notes: Vec<String>,
    /// The chord symbol, or `None` when no chord type has these notes.
    pub symbol: Option<String>,
}

/// The order of the chords on each degree with [`ScaleChordsOptions::all`].
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleChordOrder, ScaleChordsOptions};
/// let first = |order| {
///     let all = ScaleChordsOptions { all: true, order, ..Default::default() };
///     scale::chords("C major", all)[0].symbol.clone().unwrap()
/// };
/// assert_eq!(first(ScaleChordOrder::Common), "C");
/// assert_eq!(first(ScaleChordOrder::Dictionary), "C5");
/// assert_eq!(ScaleChordOrder::Dictionary.to_string(), "dictionary");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScaleChordOrder {
    /// The common chords first: by chord type complexity, then the chords
    /// with a 3rd and a 5th, then those with a 3rd, then those without, then
    /// the dictionary's order.
    #[default]
    Common,
    /// The order of the chord type dictionary.
    Dictionary,
}

impl std::fmt::Display for ScaleChordOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ScaleChordOrder::Common => "common",
            ScaleChordOrder::Dictionary => "dictionary",
        })
    }
}

/// Options for [`chords`].
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleChordsOptions};
/// let sevenths = ScaleChordsOptions { size: 4, ..Default::default() };
/// assert_eq!(scale::chords("C major", sevenths)[4].symbol.as_deref(), Some("G7"));
/// ```
#[derive(Debug, Clone)]
pub struct ScaleChordsOptions {
    /// Notes per chord. Default 3 (triads).
    pub size: u32,
    /// Scale steps between chord notes. Default 2 (thirds), 3 for fourths, 1
    /// for seconds.
    pub step: u32,
    /// Every chord type whose notes are in the scale, on each degree,
    /// instead of one stacked chord per degree (`size` and `step` don't
    /// apply).
    pub all: bool,
    /// With `all`: only these chord types (names or symbols, like `"M"` or
    /// `"m7"`). `None` means every chord type; `Some(vec![])` means none.
    pub types: Option<Vec<String>>,
    /// With `all`: the order of each degree's chords.
    pub order: ScaleChordOrder,
}

impl Default for ScaleChordsOptions {
    /// Triads stacked in thirds (`size` 3, `step` 2), every other option unset.
    ///
    /// ```rust
    /// use tonal_rs::scale::ScaleChordsOptions;
    /// let options = ScaleChordsOptions::default();
    /// assert_eq!((options.size, options.step), (3, 2));
    /// assert!(!options.all);
    /// ```
    fn default() -> Self {
        Self {
            size: 3,
            step: 2,
            all: false,
            types: None,
            order: ScaleChordOrder::default(),
        }
    }
}

/// Get the chord built on each degree of a scale, by stacking scale notes.
///
/// The symbol is the chord type whose intervals spell the notes, as
/// [`chord_detect::detect`](crate::chord_detect::detect) names them (Eb G B D
/// is `Ebmaj7#5`, not `EbM7b6`). When no type spells them, it is a type with
/// the same notes over the same root, which can spell a note differently: the
/// diminished scale's Eb Gb A is `Ebdim`. A major triad is written without
/// quality (`C`). When no chord type has the notes, the symbol is `None`. A
/// scale without tonic gives an empty vector, as does a `size` or `step` of
/// 0.
///
/// With `all`, it lists every chord type whose notes are all in the scale,
/// rooted on each degree: the chords to choose from in a key. They come by
/// degree, and on each degree in [`ScaleChordOrder`]. `types` limits the
/// chord types. Types match by pitch class, and the notes are spelled as in
/// the chord, from its root: D in the diminished scale is D F# A, though the
/// scale has Gb. The symbol is the root and the type's first symbol (a major
/// triad without quality).
///
/// ```rust
/// use tonal_rs::scale::{self, ScaleChordsOptions};
/// let symbols: Vec<String> = scale::chords("C major", Default::default())
///     .into_iter()
///     .filter_map(|c| c.symbol)
///     .collect();
/// assert_eq!(symbols, ["C", "Dm", "Em", "F", "G", "Am", "Bdim"]);
///
/// let sevenths = scale::chords("C major", ScaleChordsOptions { size: 4, ..Default::default() });
/// assert_eq!(sevenths[6].degree, 7);
/// assert_eq!(sevenths[6].notes, ["B", "D", "F", "A"]);
/// assert_eq!(sevenths[6].symbol.as_deref(), Some("Bm7b5"));
///
/// assert_eq!(scale::chords("C4 major", Default::default())[4].notes, ["G4", "B4", "D5"]);
///
/// let fourths = ScaleChordsOptions { size: 4, step: 3, ..Default::default() };
/// assert_eq!(scale::chords("C major", fourths)[1].notes, ["D", "G", "C", "F"]);
///
/// let key = ScaleChordsOptions {
///     all: true,
///     types: Some(["M", "m", "7", "m7", "maj7"].map(String::from).to_vec()),
///     ..Default::default()
/// };
/// let symbols: Vec<String> = scale::chords("B minor", key).into_iter().filter_map(|c| c.symbol).collect();
/// assert_eq!(
///     symbols,
///     ["Bm", "Bm7", "D", "Dmaj7", "Em", "Em7", "F#m", "F#m7", "G", "Gmaj7", "A", "A7"],
/// );
///
/// let all = ScaleChordsOptions { all: true, ..Default::default() };
/// let on_seventh: Vec<String> = scale::chords("C major", all)
///     .into_iter()
///     .filter(|c| c.degree == 7)
///     .filter_map(|c| c.symbol)
///     .collect();
/// assert_eq!(
///     on_seventh,
///     ["Bdim", "Bm7b5", "Bm7#5", "Bmb6b9", "Bquartal", "Bm#5", "B7#5sus4"],
/// );
/// ```
pub fn chords(scale: &str, options: ScaleChordsOptions) -> Vec<ScaleChord> {
    let Some(s) = get(scale) else {
        return Vec::new();
    };
    if s.tonic.is_empty() {
        return Vec::new();
    }
    if options.all {
        return all_chords(&s, &options);
    }
    let (Ok(size), Ok(step)) = (i32::try_from(options.size), i32::try_from(options.step)) else {
        return Vec::new();
    };
    if size == 0 || step == 0 {
        return Vec::new();
    }
    let len = s.intervals.len() as i32;
    // the step of the last note of the last chord must fit in an i32
    if (size - 1)
        .checked_mul(step)
        .and_then(|l| l.checked_add(len))
        .is_none()
    {
        return Vec::new();
    }
    let step_name = tonic_intervals_transposer(s.intervals.to_vec(), Some(s.tonic.clone()));
    (0..len)
        .map(|index| {
            let notes: Vec<String> = (0..size).map(|i| step_name(index + i * step)).collect();
            let symbol = chord_symbol(&notes);
            ScaleChord {
                degree: index as u32 + 1,
                notes,
                symbol,
            }
        })
        .collect()
}

// Every chord type whose notes are in the scale, on each degree.
fn all_chords(scale: &Scale, options: &ScaleChordsOptions) -> Vec<ScaleChord> {
    let types: Vec<&ChordType> = match &options.types {
        None => chord_types().iter().collect(),
        Some(names) => names.iter().filter_map(|t| get_chord_type(t)).collect(),
    };
    let common = options.order == ScaleChordOrder::Common;
    let roots: Vec<Note> = scale
        .notes
        .iter()
        .filter_map(|n| n.as_str().into_note())
        .collect();
    let chromas: HashSet<i32> = roots.iter().map(|n| n.chroma).collect();
    let mut result = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        // (chord, complexity, shape, dictionary position)
        let mut found: Vec<(ScaleChord, u32, u8, usize)> = Vec::new();
        for (at, kind) in types.iter().enumerate() {
            // spelled as the chord spells it, from the scale note
            let notes: Vec<String> = kind
                .intervals
                .iter()
                .map(|ivl| transpose(root.name.as_str(), ivl.as_str()))
                .collect();
            let fits = notes.iter().all(|n| {
                n.as_str()
                    .into_note()
                    .is_some_and(|n| chromas.contains(&n.chroma))
            });
            if !fits {
                continue;
            }
            let symbol = if kind.name == "major" {
                root.pc.clone()
            } else {
                format!(
                    "{}{}",
                    root.pc,
                    kind.aliases.first().map_or("", |a| a.as_str())
                )
            };
            let has = |num: &str| kind.intervals.iter().any(|ivl| ivl.starts_with(num));
            // a 3rd and a 5th first, then a 3rd, then neither (5, sus4)
            let shape = match (has("3"), has("5")) {
                (true, true) => 0,
                (true, false) => 1,
                _ => 2,
            };
            let chord = ScaleChord {
                degree: index as u32 + 1,
                notes,
                symbol: Some(symbol),
            };
            found.push((chord, kind.complexity(), shape, at));
        }
        if common {
            found.sort_by_key(|&(_, complexity, shape, at)| (complexity, shape, at));
        }
        result.extend(found.into_iter().map(|(chord, ..)| chord));
    }
    result
}

// The name of the notes over their first note, without the "M" of a major
// triad.
fn chord_symbol(notes: &[String]) -> Option<String> {
    let root = notes.first().and_then(|n| n.as_str().into_note())?;
    let names: Vec<&str> = notes.iter().map(|n| n.as_str()).collect();
    let options = DetectOptions {
        missing_fifth: false,
        ..Default::default()
    };
    let symbol = detect_chord(&names, options)
        .into_iter()
        .find(|name| !name.contains('/'))?;
    let kind = symbol.strip_prefix(root.pc.as_str()).unwrap_or_default();
    if get_chord_type(kind).is_some_and(|t| t.name == "major") {
        Some(root.pc)
    } else {
        Some(symbol)
    }
}

/// The notes that lead to a target note, returned by [`approaches`].
///
/// ```rust
/// use tonal_rs::scale;
/// let a = scale::approaches("C major", "E3").unwrap();
/// assert_eq!(a.double_below, ["D3", "D#3"]);
/// assert_eq!(a.chromatic_enclosure, ["F3", "D#3"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproachNotes {
    /// A half step below: the leading tone.
    pub below: String,
    /// A half step above.
    pub above: String,
    /// The nearest scale note below the target, or `None` without a scale.
    pub scale_below: Option<String>,
    /// The nearest scale note above the target, or `None` without a scale.
    pub scale_above: Option<String>,
    /// The target's fifth, a fourth below it.
    pub dominant_below: String,
    /// The target's fifth, a fifth above it.
    pub dominant_above: String,
    /// The scale note above, then the half step below, or `None` without a
    /// scale.
    pub enclosure: Option<Vec<String>>,
    /// The half step above, then the half step below.
    pub chromatic_enclosure: Vec<String>,
    /// Two half steps up to the target: a whole step below, then a half step
    /// below.
    pub double_below: Vec<String>,
    /// Two half steps down to the target: a whole step above, then a half
    /// step above.
    pub double_above: Vec<String>,
}

// Transpose, and respell a double sharp or flat; `simpler` takes the
// simplest spelling (B, not Cb).
fn approach_note(target: &str, interval: &str, simpler: bool) -> String {
    let name = transpose(target, interval);
    if simpler {
        simplify(name.as_str())
    } else if name.contains("bb") || name.contains("##") {
        enharmonic(&name, None)
    } else {
        name
    }
}

/// Get the notes that lead to a target note: a half step below or above, the
/// nearest scale note below or above, the target's fifth (its dominant), and
/// the two-note figures made of them.
///
/// Each is a note with octave next to the target. The half step below is
/// the leading tone (`E#2` below `F#2`). The notes above take the simplest
/// spelling (`B2` above `Bb2`, not `Cb3`), as a bass line is written. The
/// whole step below and the fifths are spelled from the target, respelled
/// only when they would need a double sharp or flat. The scale notes are
/// spelled as in the scale, and the target doesn't need to be in it.
///
/// A target without octave or an invalid one gives `None`. Without a valid
/// scale with tonic (like `""`), only the scale notes and the enclosure are
/// `None`.
///
/// ```rust
/// use tonal_rs::scale;
/// let a = scale::approaches("G mixolydian", "G2").unwrap();
/// assert_eq!(a.below, "F#2");
/// assert_eq!(a.scale_below.as_deref(), Some("F2"));
/// assert_eq!(a.dominant_below, "D2");
/// assert_eq!(a.enclosure, Some(vec!["A2".to_string(), "F#2".to_string()]));
/// assert_eq!(scale::approaches("", "Bb1").unwrap().above, "B1");
/// assert_eq!(scale::approaches("", "Bb1").unwrap().scale_below, None);
/// assert_eq!(scale::approaches("C major", "G"), None);
/// ```
pub fn approaches(scale: &str, target: &str) -> Option<ApproachNotes> {
    let n = target.into_note()?;
    let _ = n.oct?;
    let name = n.name.as_str();
    let below = approach_note(name, "-2m", false);
    let above = approach_note(name, "2m", true);
    let (mut scale_below, mut scale_above) = (None, None);
    if let Some(stepper) = scale_stepper(scale)
        && let Some((step, dist)) = stepper.closest(n.height)
    {
        let below_step = if dist < 0 {
            Some(step)
        } else {
            step.checked_sub(1)
        };
        let above_step = if dist > 0 {
            Some(step)
        } else {
            step.checked_add(1)
        };
        if let (Some(b), Some(a)) = (below_step, above_step) {
            scale_below = Some((stepper.step_name)(b));
            scale_above = Some((stepper.step_name)(a));
        }
    }
    Some(ApproachNotes {
        enclosure: scale_above
            .as_ref()
            .map(|above_note| vec![above_note.clone(), below.clone()]),
        chromatic_enclosure: vec![above.clone(), below.clone()],
        double_below: vec![approach_note(name, "-2M", false), below.clone()],
        double_above: vec![approach_note(name, "2M", true), above.clone()],
        dominant_below: approach_note(name, "-4P", false),
        dominant_above: approach_note(name, "5P", false),
        below,
        above,
        scale_below,
        scale_above,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn test_get_major() {
        let s = get("major").unwrap();
        assert_eq!(s.tonic, "");
        assert_eq!(s.notes, Vec::<String>::new());
        assert_eq!(s.kind, "major");
        assert_eq!(s.name, "major");
        assert_eq!(s.intervals, w("1P 2M 3M 4P 5P 6M 7M"));
        assert_eq!(s.aliases, ["ionian"]);
        assert_eq!(s.set_num, 2773);
        assert_eq!(s.chroma, "101011010101");
        assert_eq!(s.normalized, "101010110101");
    }

    #[test]
    fn test_get_pentatonic_with_tonic() {
        let s = get("c5 pentatonic").unwrap();
        assert_eq!(s.name, "C5 major pentatonic");
        assert_eq!(s.kind, "major pentatonic");
        assert_eq!(s.tonic, "C5");
        assert_eq!(s.notes, w("C5 D5 E5 G5 A5"));
        assert_eq!(s.intervals, w("1P 2M 3M 5P 6M"));
        assert_eq!(s.aliases, ["pentatonic"]);
        assert_eq!(s.set_num, 2708);
        assert_eq!(s.chroma, "101010010100");
        assert_eq!(s.normalized, "100101001010");
    }

    #[test]
    fn test_get_equivalences() {
        assert_eq!(get("C4 major"), get(("C4", "major")));
        assert_eq!(get("C4 Major"), get("C4 major"));
    }

    #[test]
    fn test_parts_tonic_is_optional() {
        assert_eq!(get("C major").unwrap().parts().tonic, Some("C"));
        assert_eq!(get("major").unwrap().parts().tonic, None);
    }

    #[test]
    fn test_tokenize() {
        assert_eq!(tokenize("c major"), ("C".into(), "major".into()));
        assert_eq!(tokenize("cb3 major"), ("Cb3".into(), "major".into()));
        assert_eq!(tokenize("Cx major"), ("C##".into(), "major".into()));
        assert_eq!(tokenize("fx4 dorian"), ("F##4".into(), "dorian".into()));
        assert_eq!(tokenize("Cx"), ("C##".into(), "".into()));
        assert_eq!(
            tokenize("melodic minor"),
            ("".into(), "melodic minor".into())
        );
        assert_eq!(tokenize("dorian"), ("".into(), "dorian".into()));
        assert_eq!(tokenize("c"), ("C".into(), "".into()));
        assert_eq!(tokenize(""), ("".into(), "".into()));
    }

    #[test]
    fn test_is_known() {
        assert!(get("major").is_some());
        assert!(get("Db major").is_some());
        assert!(get("hello").is_none());
        assert!(get("").is_none());
        assert!(get("Maj7").is_none());
    }

    #[test]
    fn test_mixed_cases() {
        assert_eq!(
            get("C lydian #5P pentatonic"),
            get("C lydian #5p pentatonic")
        );
        assert_eq!(get("lydian #5p PENTATONIC"), get("lydian #5P pentatonic"));
    }

    #[test]
    fn test_interval_qualifiers_in_name() {
        let lydian5p = get("C lydian #5p pentatonic").unwrap();
        assert_eq!(lydian5p.name, "C lydian #5p pentatonic");
        assert_eq!(lydian5p.notes, w("C E F# G# B"));

        let minor7m = get("C minor #7m pentatonic").unwrap();
        assert_eq!(minor7m.name, "C minor #7m pentatonic");
        assert_eq!(minor7m.notes, w("C Eb F G B"));
    }

    #[test]
    fn test_intervals() {
        assert_eq!(get("major").unwrap().intervals, w("1P 2M 3M 4P 5P 6M 7M"));
        assert_eq!(get("C major").unwrap().intervals, w("1P 2M 3M 4P 5P 6M 7M"));
        assert!(get("blah").is_none());
    }

    #[test]
    fn test_notes() {
        assert_eq!(get("C major").unwrap().notes, w("C D E F G A B"));
        assert_eq!(get("C lydian #9").unwrap().notes, w("C D# E F# G A B"));
        assert_eq!(get(("C", "major")).unwrap().notes, w("C D E F G A B"));
        assert_eq!(
            get(("C4", "major")).unwrap().notes,
            w("C4 D4 E4 F4 G4 A4 B4")
        );
        assert_eq!(
            get(("eb", "bebop")).unwrap().notes,
            w("Eb F G Ab Bb C Db D")
        );
        assert!(get(("C", "no-scale")).is_none());
        assert_eq!(
            get(("no-note", "major")).unwrap().notes,
            Vec::<String>::new()
        );
    }

    #[test]
    fn test_ukrainian_dorian() {
        assert_eq!(
            get("C romanian minor").unwrap().notes,
            w("C D Eb F# G A Bb")
        );
        assert_eq!(
            get("C ukrainian dorian").unwrap().notes,
            w("C D Eb F# G A Bb")
        );
        assert_eq!(
            get("B romanian minor").unwrap().notes,
            w("B C# D E# F# G# A")
        );
        assert_eq!(get("B dorian #4").unwrap().notes, w("B C# D E# F# G# A"));
        assert_eq!(
            get("B altered dorian").unwrap().notes,
            w("B C# D E# F# G# A")
        );
    }

    #[test]
    fn test_whole_tone_uses_sixth() {
        assert_eq!(
            get("C whole tone").unwrap().notes.join(" "),
            "C D E F# G# A#"
        );
        assert_eq!(
            get("Db whole tone").unwrap().notes.join(" "),
            "Db Eb F G A B"
        );
    }

    #[test]
    fn test_extended() {
        assert_eq!(
            extended("major"),
            ["bebop", "bebop major", "ichikosucho", "chromatic"]
        );
        assert_eq!(extended("none"), Vec::<String>::new());
    }

    #[test]
    fn test_reduced() {
        assert_eq!(
            reduced("major"),
            ["major pentatonic", "ionian pentatonic", "ritusen"]
        );
        assert_eq!(reduced("D major"), reduced("major"));
        assert_eq!(reduced("none"), Vec::<String>::new());
    }

    #[test]
    fn test_scale_notes() {
        assert_eq!(scale_notes(&["C4", "c3", "C5", "C4", "c4"]), ["C"]);
        assert_eq!(
            scale_notes(&["C4", "f3", "c#10", "b5", "d4", "cb4"]),
            w("C C# D F B Cb")
        );
        assert_eq!(scale_notes(&["D4", "c#5", "A5", "F#6"]), w("D F# A C#"));
        assert_eq!(scale_notes(&["C4", "B#3", "C5", "E4"]), w("C B# E"));
    }

    #[test]
    fn test_mode_names() {
        let expect = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        assert_eq!(
            mode_names("pentatonic"),
            expect(&[
                ("1P", "major pentatonic"),
                ("2M", "egyptian"),
                ("3M", "malkos raga"),
                ("5P", "ritusen"),
                ("6M", "minor pentatonic"),
            ])
        );
        assert_eq!(
            mode_names("whole tone pentatonic"),
            expect(&[("1P", "whole tone pentatonic")])
        );
        assert_eq!(
            mode_names("C pentatonic"),
            expect(&[
                ("C", "major pentatonic"),
                ("D", "egyptian"),
                ("E", "malkos raga"),
                ("G", "ritusen"),
                ("A", "minor pentatonic"),
            ])
        );
        assert_eq!(
            mode_names("C whole tone pentatonic"),
            expect(&[("C", "whole tone pentatonic")])
        );
        assert_eq!(
            mode_names("C harmonic major"),
            expect(&[
                ("C", "harmonic major"),
                ("D", "dorian b5"),
                ("E", "phrygian b4"),
                ("F", "lydian diminished"),
                ("G", "mixolydian b2"),
                ("Ab", "lydian augmented #2"),
                ("B", "locrian bb7"),
            ])
        );
    }

    #[test]
    fn test_mode_names_of_every_seven_note_family() {
        for family in [
            "major",
            "melodic minor",
            "harmonic minor",
            "harmonic major",
            "neapolitan major",
            "neapolitan minor",
            "double harmonic major",
        ] {
            assert_eq!(mode_names(family).len(), 7, "{family}");
        }
    }

    #[test]
    fn test_balinese_is_an_alias_of_neapolitan_minor() {
        let scale = get("C balinese").unwrap();
        assert_eq!(scale.name, "C neapolitan minor");
        assert_eq!(scale.kind, "neapolitan minor");
        assert_eq!(scale.notes, w("C Db Eb F G Ab B"));
    }

    #[test]
    fn test_the_notes_of_a_new_mode() {
        assert_eq!(get("D dorian b5").unwrap().notes, w("D E F G Ab B C"));
        assert_eq!(get("B altered bb3").unwrap().notes, w("B C Db Eb F G A"));
    }

    #[test]
    fn test_range_of_name() {
        let r = range_of("C pentatonic");
        assert_eq!(r("C4", "C5").join(" "), "C4 D4 E4 G4 A4 C5");
        assert_eq!(r("C5", "C4").join(" "), "C5 A4 G4 E4 D4 C4");
        assert_eq!(r("g3", "a2").join(" "), "G3 E3 D3 C3 A2");
    }

    #[test]
    fn test_range_of_flat_and_sharp() {
        let flat = range_of("Cb major");
        assert_eq!(
            flat("Cb4", "Cb5").join(" "),
            "Cb4 Db4 Eb4 Fb4 Gb4 Ab4 Bb4 Cb5"
        );
        let sharp = range_of("C# major");
        assert_eq!(
            sharp("C#4", "C#5").join(" "),
            "C#4 D#4 E#4 F#4 G#4 A#4 B#4 C#5"
        );
    }

    #[test]
    fn test_range_of_no_tonic_and_list() {
        let no_tonic = range_of("pentatonic");
        assert_eq!(no_tonic("C4", "C5"), Vec::<String>::new());
        let list = range_of(&["c4", "g4", "db3", "g"][..]);
        assert_eq!(list("c4", "c5").join(" "), "C4 Db4 G4 C5");
    }

    #[test]
    fn test_degrees_positive() {
        let d = degrees("C major");
        let got: Vec<String> = (1..=10).map(&d).collect();
        assert_eq!(got.join(" "), "C D E F G A B C D E");

        let d = degrees("C4 major");
        let got: Vec<String> = (1..=10).map(&d).collect();
        assert_eq!(got.join(" "), "C4 D4 E4 F4 G4 A4 B4 C5 D5 E5");

        let d = degrees("C4 pentatonic");
        let got: Vec<String> = (1..=11).map(&d).collect();
        assert_eq!(got.join(" "), "C4 D4 E4 G4 A4 C5 D5 E5 G5 A5 C6");
    }

    #[test]
    fn test_degrees_invalid() {
        assert_eq!(degrees("C major")(0), "");
        assert_eq!(degrees("C nonsense")(0), "");
    }

    #[test]
    fn test_degrees_negative() {
        let d = degrees("C major");
        let got: Vec<String> = (1..=10).map(|i| d(-i)).collect();
        assert_eq!(got.join(" "), "B A G F E D C B A G");

        let d = degrees("C4 major");
        let got: Vec<String> = (1..=10).map(|i| d(-i)).collect();
        assert_eq!(got.join(" "), "B3 A3 G3 F3 E3 D3 C3 B2 A2 G2");

        let d = degrees("C4 pentatonic");
        let got: Vec<String> = (1..=11).map(|i| d(-i)).collect();
        assert_eq!(got.join(" "), "A3 G3 E3 D3 C3 A2 G2 E2 D2 C2 A1");
    }

    #[test]
    fn test_steps() {
        let s = steps("C4 major");
        let got: Vec<String> = [-3, -2, -1, 0, 1, 2].iter().map(|&i| s(i)).collect();
        assert_eq!(got, w("G3 A3 B3 C4 D4 E4"));
    }

    #[test]
    fn test_detect_exact() {
        let exact = || ScaleDetectOptions {
            tonic: None,
            exact_match: true,
        };
        assert_eq!(
            detect(&["D", "E", "F#", "A", "B"], exact()),
            ["D major pentatonic"]
        );
        assert_eq!(
            detect(
                &["D", "E", "F#", "A", "B"],
                ScaleDetectOptions {
                    tonic: Some("B".into()),
                    exact_match: true
                }
            ),
            ["B minor pentatonic"]
        );
        assert_eq!(
            detect(&["D", "F#", "B", "C", "C#"], exact()),
            Vec::<String>::new()
        );
        assert_eq!(
            detect(&["c", "d", "e", "f", "g", "a", "b"], exact()),
            ["C major"]
        );
        assert_eq!(
            detect(
                &["c2", "d6", "e3", "f1", "g7", "a6", "b5"],
                ScaleDetectOptions {
                    tonic: Some("d".into()),
                    exact_match: true
                }
            ),
            ["D dorian"]
        );
    }

    #[test]
    fn test_detect_fit() {
        assert_eq!(
            detect(
                &["C", "D", "E", "F", "G", "A", "B"],
                ScaleDetectOptions::default()
            ),
            [
                "C major",
                "C bebop",
                "C bebop major",
                "C ichikosucho",
                "C chromatic"
            ]
        );
        assert_eq!(
            detect(&["D", "F#", "B", "C", "C#"], ScaleDetectOptions::default()),
            ["D bebop", "D kafi raga", "D chromatic"]
        );
    }

    #[test]
    fn test_detect_tonic_added() {
        assert_eq!(
            detect(
                &["c", "d", "e", "f", "g", "b"],
                ScaleDetectOptions {
                    tonic: None,
                    exact_match: true
                }
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            detect(
                &["c", "d", "e", "f", "g", "b"],
                ScaleDetectOptions {
                    tonic: Some("a".into()),
                    exact_match: true
                }
            ),
            ["A minor"]
        );
    }

    #[test]
    fn test_family_and_degree() {
        let major = get("major").unwrap();
        assert_eq!(major.family(), Some("major"));
        assert_eq!(major.degree(), Some(1));
        let pentatonic = get("c5 pentatonic").unwrap();
        assert_eq!(pentatonic.family(), Some("major pentatonic"));
        assert_eq!(pentatonic.degree(), Some(1));
    }

    #[test]
    fn test_get_with_x() {
        assert_eq!(get("Cx major"), get("C## major"));
        assert_eq!(get("Cx major").unwrap().tonic, "C##");
        assert_eq!(
            get("Fx4 minor").unwrap().notes,
            w("F##4 G##4 A#4 B#4 C##5 D#5 E#5")
        );
        // the type starts right after the first space
        assert_eq!(get("Cx  major"), None);
        assert_eq!(get("Cx xmajor"), None);
    }

    #[test]
    fn test_scale_chords() {
        assert_eq!(scale_chords("pentatonic"), w("5 M 6 sus2 Madd9"));
        assert_eq!(scale_chords("none"), Vec::<String>::new());
    }

    // outside

    const TONICS: &str = "C Db D Eb E F F# G Ab A Bb B";

    fn some(size: u32) -> ScaleChordsOptions {
        ScaleChordsOptions {
            size,
            ..Default::default()
        }
    }

    fn refs(v: &[String]) -> Vec<&str> {
        v.iter().map(|s| s.as_str()).collect()
    }

    #[test]
    fn test_outside_diatonic_chords() {
        for tonic in TONICS.split(' ') {
            let scale = format!("{tonic} major");
            for size in [3, 4] {
                for chord in chords(&scale, some(size)) {
                    let scale_notes = get(scale.as_str()).unwrap().notes;
                    assert!(outside_notes(&refs(&scale_notes), &refs(&chord.notes)).is_empty());
                    assert!(
                        outside(&scale, chord.symbol.as_ref().unwrap()).is_empty(),
                        "{scale} {:?}",
                        chord.symbol
                    );
                }
            }
        }
    }

    #[test]
    fn test_outside_borrowed_chords() {
        assert_eq!(outside("C major", "Bb7"), ["Bb", "Ab"]);
        assert_eq!(outside("C major", "Bb"), ["Bb"]);
        assert_eq!(outside("C major", "Fm"), ["Ab"]);
        assert_eq!(outside("C major", "Ab"), ["Ab", "Eb"]);
        assert_eq!(outside("E major", "D"), ["D"]);
        assert_eq!(outside("E major", "Am"), ["C"]);
        assert_eq!(outside("E major", "C"), ["C", "G"]);
    }

    #[test]
    fn test_outside_enharmonic() {
        assert_eq!(outside("D major", "Gb"), ["Bb"]);
        let c_major = get("C major").unwrap().notes;
        assert!(outside_notes(&refs(&c_major), &["B#", "E", "G"]).is_empty());
    }

    #[test]
    fn test_outside_note_lists() {
        let a_minor = get("A minor").unwrap().notes;
        assert_eq!(outside_notes(&refs(&a_minor), &["E4", "G#4", "B4"]), ["G#"]);
        let c_major = get("C major").unwrap().notes;
        assert_eq!(
            outside_notes(&refs(&c_major), &["C#4", "Db5", "E4"]),
            ["C#"]
        );
        assert_eq!(outside_notes(&["C", "D", "E", "G", "A"], &["F"]), ["F"]);
        assert!(outside_notes(&["C", "D", "E", "G", "A"], &["C", "E", "G"]).is_empty());
    }

    #[test]
    fn test_outside_composed_and_slash() {
        assert_eq!(outside("C major", "G7(b9)"), ["Ab"]);
        assert_eq!(outside("C major", "D7/F#"), ["F#"]);
    }

    #[test]
    fn test_outside_invalid() {
        assert!(outside("major", "C").is_empty());
        assert!(outside("C nonsense", "C").is_empty());
        assert!(outside("C major", "nonsense").is_empty());
        assert!(outside_notes(&[], &["C"]).is_empty());
    }

    #[test]
    fn test_outside_agrees_with_is_subset_of() {
        for kind in ["major", "minor", "dorian", "lydian"] {
            let scale = format!("D {kind}");
            let notes = get(scale.as_str()).unwrap().notes;
            let scale_chroma = chroma(&refs(&notes)[..]).unwrap();
            // is_subset_of is a proper subset: a chord with the scale notes fits too
            for ct in chord_types() {
                for tonic in ["C", "D", "E", "F#", "Bb"] {
                    let chord = format!("{tonic}{}", ct.aliases[0]);
                    let chord_notes = crate::chord::get(chord.as_str()).unwrap().notes;
                    let c = chroma(&refs(&chord_notes)[..]).unwrap();
                    let fits = c == scale_chroma || is_subset_of(scale_chroma.as_str())(c.as_str());
                    assert_eq!(outside(&scale, &chord).is_empty(), fits, "{scale} {chord}");
                }
            }
        }
    }

    // altered degrees and steps

    #[test]
    fn test_altered_degrees() {
        let c_major = altered_degrees("C major");
        let got: Vec<String> = ["7b", "4#", "3b", "7bb", "1##", "7"]
            .into_iter()
            .map(&c_major)
            .collect();
        assert_eq!(got, w("Bb F# Eb Bbb C## B"));
        let c4_major = altered_degrees("C4 major");
        assert_eq!(c4_major("7b"), "Bb4");
        assert_eq!(c4_major("11#"), "F#5");
        assert_eq!(c4_major("-2b"), "Ab3");
        assert_eq!(c4_major("-1"), "B3");
    }

    #[test]
    fn test_altered_degrees_keep_the_letter() {
        assert_eq!(altered_degrees("A major")("7b"), "G");
        assert_eq!(altered_degrees("Eb major")("4#"), "A");
        assert_eq!(altered_degrees("F# major")("3b"), "A");
        assert_eq!(altered_degrees("D dorian")("3#"), "F#");
    }

    #[test]
    fn test_altered_steps() {
        let s = altered_steps("C4 major");
        let got: Vec<String> = ["6b", "3#", "0", "-1b", "7b"].into_iter().map(&s).collect();
        assert_eq!(got, w("Bb4 F#4 C4 Bb3 Cb5"));
    }

    #[test]
    fn test_altered_invalid() {
        let d = altered_degrees("C major");
        let s = altered_steps("C major");
        for invalid in ["", "b", "b7", "#4", "-b2", "7x", "1.5", "2#b", "7 b", "-"] {
            assert_eq!(d(invalid), "", "{invalid}");
            assert_eq!(s(invalid), "", "{invalid}");
        }
        assert_eq!(d("0b"), "");
        assert_eq!(altered_degrees("major")("7b"), "");
        assert_eq!(steps("major")(1), "");
        assert_eq!(altered_steps("major")("1"), "");
        assert_eq!(d("99999999999"), "");
        assert_eq!(d(&"#".repeat(100)), "");
    }

    // transpose_by_steps

    #[test]
    fn test_transpose_by_steps() {
        assert_eq!(transpose_by_steps("C major", "E4", 2), "G4");
        assert_eq!(transpose_by_steps("C major", "E4", -3), "B3");
        assert_eq!(transpose_by_steps("C major", "E4", 0), "E4");
        assert_eq!(transpose_by_steps("C major", "B3", 1), "C4");
        assert_eq!(transpose_by_steps("C major", "C4", -1), "B3");
        assert_eq!(transpose_by_steps("C major", "E4", 14), "E6");
        assert_eq!(transpose_by_steps("C4 major", "E2", 2), "G2");
        assert_eq!(transpose_by_steps("D dorian", "C5", 3), "F5");
        assert_eq!(transpose_by_steps("C minor pentatonic", "Bb3", 2), "Eb4");
        assert_eq!(transpose_by_steps("C bebop", "A4", 2), "B4");
    }

    #[test]
    fn test_transpose_by_steps_pitch_classes() {
        assert_eq!(transpose_by_steps("C major", "E", 2), "G");
        assert_eq!(transpose_by_steps("C4 major", "B", 1), "C");
        assert_eq!(transpose_by_steps("Gb major", "Cb", -1), "Bb");
    }

    #[test]
    fn test_transpose_by_steps_spelling() {
        assert_eq!(transpose_by_steps("C major", "B#3", 1), "D4");
        assert_eq!(transpose_by_steps("C major", "Fb4", 0), "E4");
        assert_eq!(transpose_by_steps("Cb major", "B3", 1), "Db4");
        assert_eq!(transpose_by_steps("Cb major", "Bb4", 1), "Cb5");
        assert_eq!(transpose_by_steps("C# major", "B#3", 1), "C#4");
    }

    #[test]
    fn test_transpose_by_steps_invalid() {
        assert_eq!(transpose_by_steps("C major", "F#4", 1), "");
        assert_eq!(transpose_by_steps("C major", "F#", 1), "");
        assert_eq!(transpose_by_steps("major", "E4", 1), "");
        assert_eq!(transpose_by_steps("C nonsense", "E4", 1), "");
        assert_eq!(transpose_by_steps("C major", "blah", 1), "");
        assert_eq!(transpose_by_steps("C major", "E4", i32::MAX), "");
    }

    // nearest

    #[test]
    fn test_nearest() {
        assert_eq!(nearest("C major", "F#4"), "G4");
        assert_eq!(nearest("C major", "Gb4"), "G4");
        assert_eq!(nearest("C major", "C#4"), "D4");
        assert_eq!(nearest("C major", "E4"), "E4");
        assert_eq!(nearest("C major", "B#3"), "C4");
        assert_eq!(nearest("C major", "Cb4"), "B3");
        assert_eq!(nearest("C minor pentatonic", "D4"), "Eb4");
        assert_eq!(nearest("C minor pentatonic", "A4"), "Bb4");
        assert_eq!(nearest("C minor pentatonic", "Ab4"), "G4");
        assert_eq!(nearest("C major pentatonic", "B3"), "C4");
        assert_eq!(nearest("C4 major", "F#1"), "G1");
    }

    #[test]
    fn test_nearest_pitch_classes() {
        assert_eq!(nearest("C major", "Eb"), "E");
        assert_eq!(nearest("C major", "B"), "B");
        assert_eq!(nearest("Cb major", "C"), "Db");
        assert_eq!(nearest("C4 major", "F#"), "G");
    }

    #[test]
    fn test_nearest_invalid() {
        assert_eq!(nearest("major", "E4"), "");
        assert_eq!(nearest("C nonsense", "E4"), "");
        assert_eq!(nearest("C major", "blah"), "");
    }

    // chords

    fn symbols(scale: &str, options: ScaleChordsOptions) -> Vec<String> {
        chords(scale, options)
            .into_iter()
            .map(|c| c.symbol.unwrap())
            .collect()
    }

    fn maybe_symbols(scale: &str, options: ScaleChordsOptions) -> Vec<Option<String>> {
        chords(scale, options)
            .into_iter()
            .map(|c| c.symbol)
            .collect()
    }

    fn chord_notes(scale: &str, options: ScaleChordsOptions) -> Vec<String> {
        chords(scale, options)
            .into_iter()
            .map(|c| c.notes.join(" "))
            .collect()
    }

    fn stacked(size: u32, step: u32) -> ScaleChordsOptions {
        ScaleChordsOptions {
            size,
            step,
            ..Default::default()
        }
    }

    #[test]
    fn test_chords_triads_and_sevenths() {
        assert_eq!(
            symbols("C major", Default::default()),
            w("C Dm Em F G Am Bdim")
        );
        assert_eq!(
            symbols("C major", some(4)),
            w("Cmaj7 Dm7 Em7 Fmaj7 G7 Am7 Bm7b5")
        );
        assert_eq!(
            symbols("A minor", Default::default()),
            w("Am Bdim C Dm Em F G")
        );
        assert_eq!(
            symbols("C melodic minor", some(4)),
            w("CmMaj7 Dm7 Ebmaj7#5 F7 G7 Am7b5 Bm7b5")
        );
        assert_eq!(
            symbols("C harmonic minor", some(4)),
            w("CmMaj7 Dm7b5 Ebmaj7#5 Fm7 G7 Abmaj7 Bdim7")
        );
        assert_eq!(
            symbols("C harmonic major", some(4)),
            w("Cmaj7 Dm7b5 Em7 FmMaj7 G7 Abmaj7#5 Bdim7")
        );
        assert_eq!(
            symbols("F# major", Default::default()),
            w("F# G#m A#m B C# D#m E#dim")
        );
        assert_eq!(
            maybe_symbols("C major", some(5))[0].as_deref(),
            Some("Cmaj9")
        );
    }

    #[test]
    fn test_chords_objects() {
        assert_eq!(
            chords("C major", some(4))[6],
            ScaleChord {
                degree: 7,
                notes: w("B D F A"),
                symbol: Some("Bm7b5".into()),
            }
        );
    }

    #[test]
    fn test_chords_with_octaves() {
        assert_eq!(
            chord_notes("C4 major", Default::default()),
            [
                "C4 E4 G4", "D4 F4 A4", "E4 G4 B4", "F4 A4 C5", "G4 B4 D5", "A4 C5 E5", "B4 D5 F5"
            ]
        );
        assert_eq!(
            symbols("C4 major", Default::default()),
            symbols("C major", Default::default())
        );
    }

    #[test]
    fn test_chords_fourths_and_seconds() {
        assert_eq!(
            chord_notes("C major", stacked(3, 3)),
            [
                "C F B", "D G C", "E A D", "F B E", "G C F", "A D G", "B E A"
            ]
        );
        assert_eq!(maybe_symbols("C major", stacked(3, 3)), vec![None; 7]);
        assert_eq!(
            maybe_symbols("C major", stacked(4, 3))[1].as_deref(),
            Some("Dquartal")
        );
        assert_eq!(chord_notes("C major", stacked(3, 1))[0], "C D E");
    }

    #[test]
    fn test_chords_names() {
        // B, not Cb: maj7#5, not M7b6
        assert_eq!(
            chords("C melodic minor", some(4))[2],
            ScaleChord {
                degree: 3,
                notes: w("Eb G B D"),
                symbol: Some("Ebmaj7#5".into()),
            }
        );
        // no chord type spells Eb Gb A (Bbb): a type with the same notes
        assert_eq!(
            symbols("C diminished", Default::default()),
            w("Cdim Ddim Ebdim Fdim Gbdim Abdim Adim Bdim")
        );
        // no chord type has these notes
        assert_eq!(
            maybe_symbols("C major pentatonic", Default::default()),
            vec![None; 5]
        );
    }

    #[test]
    fn test_chords_invalid() {
        assert!(chords("major", Default::default()).is_empty());
        assert!(chords("C nonsense", Default::default()).is_empty());
        assert!(chords("C major", stacked(0, 2)).is_empty());
        assert!(chords("C major", stacked(3, 0)).is_empty());
        assert!(chords("C major", stacked(3, u32::MAX)).is_empty());
    }

    fn chroma_set(notes: &[String]) -> Vec<i32> {
        let mut set: Vec<i32> = notes
            .iter()
            .filter_map(|n| n.as_str().into_note().map(|n| n.chroma))
            .collect();
        set.sort();
        set.dedup();
        set
    }

    const ALL_TONICS: &str = "Cb C C# Db D D# Eb E E# Fb F F# Gb G G# Ab A A# Bb B B#";

    #[test]
    fn test_chords_every_scale_type_and_tonic() {
        for kind in scale_types() {
            for tonic in ALL_TONICS.split(' ') {
                for size in [3, 4] {
                    let scale = format!("{tonic} {}", kind.name);
                    let step_name = steps(scale.as_str());
                    let list = chords(&scale, some(size));
                    assert_eq!(list.len(), kind.intervals.len());
                    for (i, chord) in list.iter().enumerate() {
                        assert_eq!(chord.degree as usize, i + 1);
                        let expected: Vec<String> = (0..size as i32)
                            .map(|k| step_name(i as i32 + 2 * k))
                            .collect();
                        assert_eq!(chord.notes, expected);
                        let Some(symbol) = &chord.symbol else {
                            continue;
                        };
                        // the symbol is the root and a type with the same notes
                        let root = chord.notes[0].as_str().into_note().unwrap().pc;
                        let kind = symbol.strip_prefix(root.as_str()).unwrap();
                        let ivls = &get_chord_type(kind).unwrap().intervals;
                        let spelled: Vec<String> = ivls
                            .iter()
                            .map(|ivl| transpose(root.as_str(), ivl.as_str()))
                            .collect();
                        assert_eq!(chroma_set(&spelled), chroma_set(&chord.notes));
                    }
                }
            }
        }
    }

    // nearest and transpose_by_steps laws

    // Every spelling of a midi number, up to double accidentals.
    fn enharmonics(midi: i32) -> Vec<String> {
        let mut result = Vec::new();
        for l in ["C", "D", "E", "F", "G", "A", "B"] {
            for acc in ["bb", "b", "", "#", "##"] {
                for oct in 2..=6 {
                    let name = format!("{l}{acc}{oct}");
                    if name.as_str().into_note().unwrap().height == midi {
                        result.push(name);
                    }
                }
            }
        }
        result
    }

    // The laws of nearest and transpose_by_steps for every scale type on
    // these tonics.
    fn check_laws(tonics: &str) {
        let height = |n: &str| n.into_note().unwrap().height;
        let midis: Vec<i32> = (59..74).collect();
        let spellings: Vec<Vec<String>> = midis.iter().map(|&m| enharmonics(m)).collect();
        for kind in scale_types() {
            for tonic in tonics.split(' ') {
                let scale = format!("{tonic} {}", kind.name);
                let scale4 = format!("{tonic}4 {}", kind.name);
                let step_name = steps(scale4.as_str());
                let len = kind.intervals.len() as i32;
                for i in -len..len {
                    let n = step_name(i);
                    assert_eq!(nearest(&scale, &n), n);
                    assert_eq!(transpose_by_steps(&scale, &n, len), step_name(i + len));
                    assert_eq!(height(&step_name(i + len)), height(&n) + 12);
                    for by in [-len - 1, -1, 2] {
                        let moved = transpose_by_steps(&scale, &n, by);
                        assert_eq!(moved, step_name(i + by));
                        assert_eq!(transpose_by_steps(&scale, &moved, -by), n);
                    }
                }
                // every note goes to a scale note at the smallest distance, and
                // enharmonic spellings go to the same scale note
                let candidates: Vec<i32> = (0..5 * len)
                    .map(|k| height(&step_name(k - 2 * len)))
                    .collect();
                for (m, &midi) in midis.iter().enumerate() {
                    let best = candidates.iter().map(|h| (h - midi).abs()).min().unwrap();
                    let near: Vec<String> =
                        spellings[m].iter().map(|n| nearest(&scale, n)).collect();
                    assert_eq!((height(&near[0]) - midi).abs(), best, "{scale} {midi}");
                    assert!(near.iter().all(|n| *n == near[0]), "{scale} {near:?}");
                }
            }
        }
    }

    #[test]
    fn test_laws_for_every_scale_type() {
        check_laws("C F# Bb");
    }

    #[test]
    #[ignore = "every scale type on 21 tonics: about 25 s in a debug build"]
    fn test_laws_for_every_scale_type_and_tonic() {
        check_laws(ALL_TONICS);
    }

    // approaches

    fn midi_of(name: &str) -> i32 {
        name.into_note().unwrap().midi.unwrap()
    }

    #[test]
    fn test_approaches_every_kind() {
        assert_eq!(
            approaches("G mixolydian", "G2"),
            Some(ApproachNotes {
                below: "F#2".into(),
                above: "Ab2".into(),
                scale_below: Some("F2".into()),
                scale_above: Some("A2".into()),
                dominant_below: "D2".into(),
                dominant_above: "D3".into(),
                enclosure: Some(w("A2 F#2")),
                chromatic_enclosure: w("Ab2 F#2"),
                double_below: w("F2 F#2"),
                double_above: w("A2 Ab2"),
            })
        );
    }

    #[test]
    fn test_approaches_target_not_in_scale() {
        let a = approaches("C major", "F#2").unwrap();
        assert_eq!(
            (a.scale_below.as_deref(), a.scale_above.as_deref()),
            (Some("F2"), Some("G2"))
        );
        assert_eq!(
            approaches("C major pentatonic", "F2")
                .unwrap()
                .scale_below
                .as_deref(),
            Some("E2")
        );
        assert_eq!(
            approaches("C major pentatonic", "F2")
                .unwrap()
                .scale_above
                .as_deref(),
            Some("G2")
        );
    }

    #[test]
    fn test_approaches_spelling() {
        assert_eq!(approaches("", "F#2").unwrap().below, "E#2");
        assert_eq!(approaches("", "Eb2").unwrap().above, "E2");
        assert_eq!(approaches("", "Bb1").unwrap().above, "B1");
        assert_eq!(approaches("", "B1").unwrap().above, "C2");
        assert_eq!(approaches("", "Ab2").unwrap().double_above, w("Bb2 A2"));
        assert_eq!(approaches("", "Bb2").unwrap().double_above, w("C3 B2"));
        assert_eq!(approaches("", "Cb3").unwrap().below, "Bb2");
        assert_eq!(approaches("", "B2").unwrap().double_above, w("C#3 C3"));
        assert_eq!(approaches("", "Fb2").unwrap().below, "Eb2");
        assert_eq!(approaches("", "E#2").unwrap().above, "F#2");
        // the scale notes are spelled as in the scale
        assert_eq!(
            approaches("Db major", "C3").unwrap().scale_above.as_deref(),
            Some("Db3")
        );
    }

    #[test]
    fn test_approaches_next_to_the_target() {
        for scale in ["C major", "Eb melodic minor", "F# altered", "Bb diminished"] {
            for target in ["C2", "F#2", "Bb2", "E3", "Ab3", "B1"] {
                let a = approaches(scale, target).unwrap();
                let t = midi_of(target);
                let at = |name: &str| midi_of(name) - t;
                assert_eq!(at(&a.below), -1);
                assert_eq!(at(&a.above), 1);
                assert_eq!(at(&a.dominant_below), -5);
                assert_eq!(at(&a.dominant_above), 7);
                assert_eq!(
                    a.double_below.iter().map(|n| at(n)).collect::<Vec<_>>(),
                    [-2, -1]
                );
                assert_eq!(
                    a.double_above.iter().map(|n| at(n)).collect::<Vec<_>>(),
                    [2, 1]
                );
                assert!(at(a.scale_below.as_ref().unwrap()) < 0);
                assert!(at(a.scale_above.as_ref().unwrap()) > 0);
                assert!(at(a.scale_below.as_ref().unwrap()) >= -4);
                assert!(at(a.scale_above.as_ref().unwrap()) <= 4);
            }
        }
    }

    #[test]
    fn test_approaches_with_chord_scale() {
        use crate::chord::{ChordScaleOptions, chord_scale};
        let in_c = || ChordScaleOptions {
            key: Some("C major".into()),
            ..Default::default()
        };
        let scale = chord_scale("G7", in_c());
        assert_eq!(
            approaches(&scale, "G2").unwrap().scale_below.as_deref(),
            Some("F2")
        );
        let to_e = chord_scale("E7", in_c());
        assert_eq!(
            approaches(&to_e, "E2").unwrap().scale_below.as_deref(),
            Some("D2")
        );
        assert_eq!(
            approaches(&to_e, "E2").unwrap().scale_above.as_deref(),
            Some("F2")
        );
    }

    #[test]
    fn test_approaches_invalid() {
        assert_eq!(approaches("C major", "G"), None);
        assert_eq!(approaches("C major", "nonsense"), None);
        let no_scale = approaches("nonsense", "G2").unwrap();
        assert_eq!(no_scale.scale_below, None);
        assert_eq!(no_scale.scale_above, None);
        assert_eq!(no_scale.enclosure, None);
        assert_eq!(no_scale.below, "F#2");
        assert_eq!(approaches("major", "G2").unwrap().scale_below, None);
    }

    // chords with `all`

    fn all_of(types: &[&str]) -> ScaleChordsOptions {
        ScaleChordsOptions {
            all: true,
            types: Some(types.iter().map(|t| t.to_string()).collect()),
            ..Default::default()
        }
    }

    fn all_types() -> ScaleChordsOptions {
        ScaleChordsOptions {
            all: true,
            ..Default::default()
        }
    }

    #[test]
    fn test_all_chords_key() {
        assert_eq!(
            symbols("B minor", all_of(&["M", "m", "7", "m7", "maj7"])),
            w("Bm Bm7 D Dmaj7 Em Em7 F#m F#m7 G Gmaj7 A A7")
        );
    }

    #[test]
    fn test_all_chords_common_first() {
        let list = chords("C major", all_types());
        let degrees: Vec<u32> = list.iter().map(|c| c.degree).collect();
        let mut sorted = degrees.clone();
        sorted.sort();
        assert_eq!(degrees, sorted);
        let seventh: Vec<&str> = list
            .iter()
            .filter(|c| c.degree == 7)
            .map(|c| c.symbol.as_deref().unwrap())
            .collect();
        assert_eq!(seventh[0], "Bdim");
        assert!(seventh.contains(&"Bm7b5"));
        assert_eq!(
            seventh,
            [
                "Bdim", "Bm7b5", "Bm7#5", "Bmb6b9", "Bquartal", "Bm#5", "B7#5sus4"
            ]
        );
        let complexity = |symbol: &str| crate::chord::get(symbol).unwrap().complexity();
        for d in 1..=7 {
            let c: Vec<u32> = list
                .iter()
                .filter(|x| x.degree == d)
                .map(|x| complexity(x.symbol.as_deref().unwrap()))
                .collect();
            let mut sorted = c.clone();
            sorted.sort();
            assert_eq!(c, sorted);
        }
        // the dictionary's order
        let dictionary = chords(
            "C major",
            ScaleChordsOptions {
                all: true,
                order: ScaleChordOrder::Dictionary,
                ..Default::default()
            },
        );
        assert_eq!(dictionary.len(), list.len());
        let order: Vec<&str> = chord_types()
            .iter()
            .map(|t| t.aliases[0].as_str())
            .collect();
        let major = get_chord_type("M").unwrap().aliases[0].as_str();
        let at: Vec<usize> = dictionary
            .iter()
            .filter(|c| c.degree == 1)
            .map(|c| {
                let t = &c.symbol.as_ref().unwrap()[1..];
                let t = if t.is_empty() { major } else { t };
                order.iter().position(|o| *o == t).unwrap()
            })
            .collect();
        let mut sorted = at.clone();
        sorted.sort();
        assert_eq!(at, sorted);
    }

    #[test]
    fn test_all_chords_in_the_scale_spelled_as_the_chord() {
        for name in [
            "C major",
            "A harmonic minor",
            "Eb dorian",
            "F# lydian",
            "C diminished",
            "C altered",
            "D major pentatonic",
            "C chromatic",
            "E persian",
        ] {
            let scale = get(name).unwrap();
            let pcs = chroma_set(&scale.notes);
            for c in chords(name, all_types()) {
                assert!(chroma_set(&c.notes).iter().all(|p| pcs.contains(p)));
                // the notes of the symbol, on a scale note
                let symbol = c.symbol.as_deref().unwrap();
                let parsed = crate::chord::get(symbol).unwrap();
                assert_eq!(c.notes, parsed.notes, "{name} {symbol}");
                assert_eq!(scale.notes[c.degree as usize - 1], c.notes[0]);
            }
        }
        let pick = |scale: &str, symbol: &str| {
            chords(scale, all_types())
                .into_iter()
                .find(|c| c.symbol.as_deref() == Some(symbol))
                .map(|c| c.notes)
        };
        assert_eq!(pick("C diminished", "D"), Some(w("D F# A")));
        assert_eq!(pick("C diminished", "Cdim7"), Some(w("C Eb Gb Bbb")));
        assert_eq!(pick("C altered", "Cm7b5"), Some(w("C Eb Gb Bb")));
    }

    #[test]
    fn test_all_chords_triads_first() {
        let first = |scale: &str, degree: u32| {
            chords(scale, all_types())
                .into_iter()
                .find(|c| c.degree == degree)
                .and_then(|c| c.symbol)
                .unwrap()
        };
        assert_eq!(first("C major", 1), "C");
        assert_eq!(first("C major", 5), "G");
        assert_eq!(first("C major", 2), "Dm");
        assert_eq!(first("C major", 7), "Bdim");
    }

    #[test]
    fn test_all_chords_contain_the_stacked_chords() {
        for tonic in ["C", "Bb", "F#"] {
            for kind in [
                "major",
                "minor",
                "harmonic minor",
                "melodic minor",
                "dorian",
            ] {
                let name = format!("{tonic} {kind}");
                let all = chords(&name, all_types());
                for size in [3, 4] {
                    for s in chords(&name, some(size)) {
                        if s.symbol.is_none() {
                            continue;
                        }
                        assert!(
                            all.iter()
                                .any(|c| c.degree == s.degree && c.notes == s.notes),
                            "{name} {:?}",
                            s.symbol
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_all_chords_degree_one_has_the_scale_chords() {
        let major = get_chord_type("M").unwrap().aliases[0].clone();
        for kind in names() {
            let name = format!("C {kind}");
            let on_tonic: Vec<String> = chords(&name, all_types())
                .into_iter()
                .filter(|c| c.degree == 1)
                .map(|c| {
                    let t = c.symbol.unwrap()[1..].to_string();
                    if t.is_empty() { major.clone() } else { t }
                })
                .collect();
            let types = scale_chords(&name);
            for t in &types {
                assert!(on_tonic.contains(t), "{name} {t}");
            }
            // and the types with all the scale's notes, which scale_chords leaves out
            for extra in on_tonic.iter().filter(|t| !types.contains(t)) {
                assert_eq!(
                    get_chord_type(extra).unwrap().chroma,
                    get(name.as_str()).unwrap().chroma,
                    "{name} {extra}"
                );
            }
        }
    }

    #[test]
    fn test_all_chords_with_octaves() {
        assert_eq!(
            chords("C4 major", all_of(&["maj7"])),
            [
                ScaleChord {
                    degree: 1,
                    notes: w("C4 E4 G4 B4"),
                    symbol: Some("Cmaj7".into()),
                },
                ScaleChord {
                    degree: 4,
                    notes: w("F4 A4 C5 E5"),
                    symbol: Some("Fmaj7".into()),
                },
            ]
        );
    }

    #[test]
    fn test_all_chords_invalid() {
        assert!(chords("major", all_types()).is_empty());
        assert!(chords("C nonsense", all_types()).is_empty());
        assert!(chords("C major", all_of(&["nonsense"])).is_empty());
        // no types at all, not every type
        assert!(chords("C major", all_of(&[])).is_empty());
    }
}
