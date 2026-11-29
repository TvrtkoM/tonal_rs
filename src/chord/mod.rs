//! Build and query chords.
//!
//! A chord pairs a chord type (see [`chord_type`](crate::chord_type)) with a
//! tonic, and optionally a bass note for slash/inverted chords. Use [`get`] to
//! build a [`Chord`] from a symbol like `"Cmaj7"` or `"Cmaj7/E"`, reading its
//! `notes`, `intervals`, `symbol` and related data. Other functions transpose
//! chords ([`transpose`]), map degrees to notes ([`degrees`], [`steps`]), and
//! find related chords and scales ([`extended`], [`reduced`], [`chord_scales`]).
//!
//! A symbol that isn't listed can be a listed type with alterations
//! (`"Cm7b5b9"`, `"C7(b9,#9)"`, `"C7(no3)"`, `"Co9"`), with or without spaces
//! between them (`"Cm7 b9"` is `"Cm7b9"`). `"N.C."` ("no chord") is a chord
//! without notes.

mod compose;

use std::borrow::Cow;

use crate::chord_type::{
    ChordFamily, ChordQuality, ChordType, all as chord_types, complexity, family,
    get as get_chord_type,
};
use crate::interval::subtract;
use crate::note::distance;
use crate::pcset::{is_subset_of, is_superset_of};
use crate::pitch::Named;
use crate::pitch_distance::{tonic_intervals_transposer, transpose as transpose_note};
use crate::pitch_note::{IntoNote, Note, tokenize_note};
use crate::scale_type::all as scale_types;

/// A tokenized chord name as `(tonic, type, bass)`.
pub type ChordNameTokens = (String, String, String); // tonic, type, bass

/// A chord: a chord type applied to a tonic (and optional bass), with its notes.
///
/// Fields are private; read them through [`Chord::parts`].
#[derive(Debug, Clone, PartialEq)]
pub struct Chord {
    pub(crate) name: String,
    pub(crate) quality: ChordQuality,
    pub(crate) set_num: i32,
    pub(crate) chroma: String,
    pub(crate) normalized: String,
    pub(crate) intervals: Vec<String>,
    pub(crate) aliases: Vec<String>,
    pub(crate) tonic: String,
    pub(crate) kind: String,
    pub(crate) root: String,
    pub(crate) bass: String,
    pub(crate) root_degree: Option<i32>,
    pub(crate) symbol: String,
    pub(crate) notes: Vec<String>,
    pub(crate) family: Option<ChordFamily>,
    pub(crate) complexity: u32,
}

/// A borrowing, fully public view of a [`Chord`]'s fields, returned by
/// [`Chord::parts`].
#[derive(Debug, Clone, Copy)]
pub struct ChordParts<'a> {
    /// Full name, e.g. `"C major seventh"`.
    pub name: &'a str,
    /// Broad quality.
    pub quality: ChordQuality,
    /// Set number of the chord type.
    pub set_num: i32,
    /// Chroma bitmap.
    pub chroma: &'a str,
    /// Rotation-invariant chroma.
    pub normalized: &'a str,
    /// Intervals from the tonic (reordered for inversions).
    pub intervals: &'a [String],
    /// Chord symbols/aliases of the type.
    pub aliases: &'a [String],
    /// The tonic pitch class, or empty if none.
    pub tonic: &'a str,
    /// The chord-type name, e.g. `"major seventh"`.
    pub kind: &'a str,
    /// The root pitch class, when a bass note is a chord tone.
    pub root: &'a str,
    /// The bass pitch class, for slash chords (empty otherwise).
    pub bass: &'a str,
    /// The degree of the root within the chord, when inverted.
    pub root_degree: Option<i32>,
    /// The chord symbol, e.g. `"Cmaj7"`.
    pub symbol: &'a str,
    /// The chord notes (empty when there is no tonic).
    pub notes: &'a [String],
}

impl Named for Chord {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl Chord {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> ChordParts<'_> {
        ChordParts {
            name: self.name.as_str(),
            intervals: &self.intervals,
            quality: self.quality,
            set_num: self.set_num,
            chroma: &self.chroma,
            normalized: &self.normalized,
            aliases: &self.aliases,
            tonic: self.tonic.as_str(),
            kind: &self.kind,
            root: self.root.as_str(),
            bass: self.bass.as_str(),
            root_degree: self.root_degree,
            symbol: self.symbol.as_str(),
            notes: &self.notes,
        }
    }

    /// The chord family, from the intervals of its chord type (not of the
    /// inversion). `None` only for "no chord" (`N.C.`).
    ///
    /// ```rust
    /// use tonal_rs::chord;
    /// use tonal_rs::chord_type::ChordFamily;
    /// assert_eq!(chord::get("Dm7b5").unwrap().family(), Some(ChordFamily::HalfDiminished));
    /// assert_eq!(chord::get("C7(no3)").unwrap().family(), Some(ChordFamily::Dominant));
    /// assert_eq!(chord::get("N.C.").unwrap().family(), None);
    /// ```
    pub fn family(&self) -> Option<ChordFamily> {
        self.family
    }

    /// How far the chord type is from a plain triad, as
    /// [`chord_type::complexity`](crate::chord_type::complexity) counts it.
    ///
    /// ```rust
    /// use tonal_rs::chord;
    /// assert_eq!(chord::get("Cmaj7").unwrap().complexity(), 1);
    /// assert_eq!(chord::get("Cm7b5b9").unwrap().complexity(), 2);
    /// ```
    pub fn complexity(&self) -> u32 {
        self.complexity
    }

    // "No chord", as `N.C.` is written in charts: a chord without notes
    fn no_chord() -> Chord {
        Chord {
            name: "no chord".to_string(),
            quality: ChordQuality::Unknown,
            set_num: 0,
            chroma: String::new(),
            normalized: String::new(),
            intervals: vec![],
            aliases: vec!["N.C.".to_string(), "NC".to_string()],
            tonic: String::new(),
            kind: "no chord".to_string(),
            root: String::new(),
            bass: String::new(),
            root_degree: None,
            symbol: "N.C.".to_string(),
            notes: vec![],
            family: None,
            complexity: 0,
        }
    }
}

// `N.C.`, `NC`, `n.c.`: the ways "no chord" is written
fn is_no_chord(name: &str) -> bool {
    let rest = name.strip_prefix(['N', 'n']).unwrap_or("x");
    let rest = rest.strip_prefix('.').unwrap_or(rest);
    let Some(rest) = rest.strip_prefix(['C', 'c']) else {
        return false;
    };
    rest.is_empty() || rest == "."
}

fn tokenize_bass(note: &str, chord: &str) -> ChordNameTokens {
    let split: Vec<_> = chord.split("/").collect();

    if split.len() == 1 {
        return (note.to_string(), split[0].to_string(), String::new());
    }

    let (letter, acc, oct, kind) = tokenize_note(split[1]);

    if !letter.is_empty() && oct.is_empty() && kind.is_empty() {
        (
            note.to_string(),
            split[0].to_string(),
            format!("{letter}{acc}"),
        )
    } else {
        (note.to_string(), chord.to_string(), String::new())
    }
}

/// Split a chord name into `(tonic, type, bass)`.
///
/// ```rust
/// use tonal_rs::chord;
/// let (tonic, kind, bass) = chord::tokenize("Cmaj7/E");
/// assert_eq!(tonic, "C");
/// assert_eq!(kind, "maj7");
/// assert_eq!(bass, "E");
/// ```
pub fn tokenize(name: &str) -> ChordNameTokens {
    let (letter, acc, oct, kind) = tokenize_note(name);
    if letter.is_empty() {
        tokenize_bass("", name)
    } else if letter == "A" && kind == "ug" {
        tokenize_bass("", "aug")
    } else {
        tokenize_bass(
            format!("{letter}{acc}").as_str(),
            format!("{oct}{kind}").as_str(),
        )
    }
}

fn up_octave(interval: &str) -> String {
    let mut chars = interval.chars();
    let (Some(d), Some(q)) = (chars.next(), chars.next()) else {
        return interval.to_string();
    };
    match d.to_digit(10) {
        Some(num) => format!("{}{q}", num + 7),
        None => interval.to_string(),
    }
}

// The chord name: the tonic and the type's long name, or, for a type without
// a long name, the tonic followed by the type as written in the symbol
fn chord_name(
    chord_type: &ChordType,
    symbol_type: &str,
    root: Option<&Note>,
    bass_pc: &str,
    tonic_pc: &str,
) -> String {
    let has_bass = !bass_pc.is_empty() && bass_pc != tonic_pc;
    let label = if chord_type.name.is_empty() {
        format!("{tonic_pc}{symbol_type}")
    } else if tonic_pc.is_empty() {
        chord_type.name.clone()
    } else {
        format!("{tonic_pc} {}", chord_type.name)
    };

    let over = root.filter(|r| r.pc != tonic_pc).map(|r| r.pc.as_str());
    let bass_name = match over {
        Some(pc) => format!(" over {pc}"),
        None if has_bass => format!(" over {bass_pc}"),
        None => String::new(),
    };

    format!("{label}{bass_name}")
}

// The type part of the symbol: as written when it is an alias of the type or
// a composed symbol, the type's first alias otherwise
fn symbol_type_name<'a>(chord_type: &'a ChordType, type_name: &'a str, composed: bool) -> &'a str {
    if composed || chord_type.aliases.iter().any(|a| a == type_name) {
        type_name
    } else {
        chord_type.aliases.first().map(|a| a.as_str()).unwrap_or("")
    }
}

fn chord_symbol(type_name: &str, root: Option<&Note>, bass_pc: &str, tonic_pc: &str) -> String {
    let has_bass = !bass_pc.is_empty() && bass_pc != tonic_pc;
    let over = root.filter(|r| r.pc != tonic_pc).map(|r| r.pc.as_str());
    let bass_symbol = match over {
        Some(pc) => format!("/{pc}"),
        None if has_bass => format!("/{bass_pc}"),
        None => String::new(),
    };
    format!("{}{}{}", tonic_pc, type_name, bass_symbol)
}

fn process_intervals(
    intervals: &[String],
    root_degree: Option<usize>,
    has_bass: bool,
    bass_interval: &str,
) -> Vec<String> {
    let mut intervals = intervals.to_owned();

    if let Some(root_degree) = root_degree {
        let k = (root_degree - 1).min(intervals.len());
        for ivl in &mut intervals[..k] {
            *ivl = up_octave(ivl);
        }
        intervals.rotate_left(k);
    } else if has_bass && let Some(ivl) = subtract(bass_interval, "8P") {
        intervals.insert(0, ivl);
    }

    intervals
}

// The chord type of a type name: a listed type, or one composed from a listed
// type and alteration tokens, retried without spaces ("m7 b9" is "m7b9").
// Returns the type, the type name it was found by, and whether it is composed.
fn resolve_type(type_name: &str) -> Option<(Cow<'static, ChordType>, Cow<'_, str>, bool)> {
    let find = |name: &str| match get_chord_type(name) {
        Some(listed) => Some((Cow::Borrowed(listed), false)),
        None => compose::compose_chord_type(name).map(|t| (Cow::Owned(t), true)),
    };
    if let Some((t, composed)) = find(type_name) {
        return Some((t, Cow::Borrowed(type_name), composed));
    }
    let compact: String = type_name.chars().filter(|c| !c.is_whitespace()).collect();
    if compact == type_name {
        return None;
    }
    let (t, composed) = find(&compact)?;
    Some((t, Cow::Owned(compact), composed))
}

/// Build a [`Chord`] from an explicit type name, tonic and bass.
///
/// The low-level constructor behind [`get`]. `type_name` is a chord type or
/// symbol; `optional_tonic` and `optional_bass` are note names (or `None`).
/// Returns `None` for an unknown type or invalid note.
///
/// A type name that isn't listed can be a listed type with alterations
/// (`"m7b5b9"`, `"7(b9,#9)"`), with or without spaces between them
/// (`"m7 b9"`). Without tonic and bass, `"N.C."` (or `"NC"`) is "no chord":
/// a chord without notes.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::get_chord("maj7", Some("C"), None).unwrap().parts().symbol, "Cmaj7");
/// assert_eq!(chord::get_chord("m7 b9", Some("D"), None).unwrap().parts().symbol, "Dm7b9");
/// assert_eq!(chord::get_chord("N.C.", None, None).unwrap().parts().kind, "no chord");
/// assert!(chord::get_chord("nope", Some("C"), None).is_none());
/// ```
pub fn get_chord(
    type_name: &str,
    optional_tonic: Option<&str>,
    optional_bass: Option<&str>,
) -> Option<Chord> {
    let has_tonic_arg = optional_tonic.is_some_and(|s| !s.is_empty());
    let has_bass_arg = optional_bass.is_some_and(|s| !s.is_empty());
    if !has_tonic_arg && !has_bass_arg && is_no_chord(type_name) {
        return Some(Chord::no_chord());
    }

    let (chord_type, found_name, composed) = resolve_type(type_name)?;

    let tonic = optional_tonic.and_then(|s| s.into_note());
    let bass = optional_bass.and_then(|s| s.into_note());

    if (has_tonic_arg && tonic.is_none()) || (has_bass_arg && bass.is_none()) {
        return None;
    }

    let tonic_ref = tonic.as_ref();
    let bass_ref = bass.as_ref();

    let tonic_pc = tonic_ref.map_or("", |t| &t.pc[..]);
    let bass_pc = bass_ref.map_or("", |b| &b.pc[..]);

    let bass_interval = distance(tonic_pc, bass_pc);
    let bass_index = chord_type
        .intervals
        .iter()
        .position(|i| *i == bass_interval);
    let root = if bass_index.is_some() { bass_ref } else { None };
    let root_degree = bass_index.map(|i| i + 1);
    let has_bass = !bass.is_none() && bass_pc != tonic_pc;

    let intervals = process_intervals(
        &chord_type.intervals,
        root_degree,
        has_bass,
        bass_interval.as_str(),
    );

    let notes = if !tonic_pc.is_empty() {
        intervals
            .iter()
            .map(|i| transpose_note(tonic_pc, i.as_str()))
            .collect()
    } else {
        vec![]
    };

    let type_ivls: Vec<&str> = chord_type.intervals.iter().map(String::as_str).collect();
    let symbol_type = symbol_type_name(&chord_type, &found_name, composed);

    Some(Chord {
        name: chord_name(&chord_type, symbol_type, root, bass_pc, tonic_pc),
        symbol: chord_symbol(symbol_type, root, bass_pc, tonic_pc),
        quality: chord_type.quality,
        set_num: chord_type.set_num,
        chroma: chord_type.chroma.clone(),
        normalized: chord_type.normalized.clone(),
        intervals,
        aliases: chord_type.aliases.clone(),
        tonic: tonic_pc.to_string(),
        kind: chord_type.name.clone(),
        root: root.map_or(String::new(), |r| r.pc.clone()),
        bass: if has_bass {
            bass_pc.to_string()
        } else {
            String::new()
        },
        root_degree: root_degree.map(|d| d as i32),
        notes,
        family: family(&type_ivls),
        complexity: complexity(&type_ivls),
    })
}

/// Conversion into a [`Chord`], implemented for a chord symbol (`&str`) and for
/// tuples: `(tonic,)`, `(tonic, type)` and `(tonic, type, bass)`.
pub trait IntoChord {
    /// Parse or build a [`Chord`], returning `None` if it is not valid.
    fn into_chord(self) -> Option<Chord>;

    /// The tonic as written, with its octave, when the chord is given as
    /// `(tonic, type)` or `(tonic, type, bass)`: [`steps`] and [`degrees`]
    /// start from it. `None` by default, and for a symbol.
    ///
    /// ```rust
    /// use tonal_rs::chord::IntoChord;
    /// assert_eq!(("C4", "aug").written_tonic(), Some("C4".to_string()));
    /// assert_eq!("C4aug".written_tonic(), None);
    /// ```
    fn written_tonic(&self) -> Option<String> {
        None
    }
}

impl IntoChord for &str {
    fn into_chord(self) -> Option<Chord> {
        if self.is_empty() {
            None
        } else {
            let (tonic, kind, bass) = tokenize(self);
            let chord = get_chord(kind.as_str(), Some(tonic.as_str()), Some(bass.as_str()));
            match chord {
                Some(chord) => Some(chord),
                None => get_chord(self, None, None),
            }
        }
    }
}

impl IntoChord for (&str,) {
    fn into_chord(self) -> Option<Chord> {
        get_chord("", Some(self.0), None)
    }
}

impl IntoChord for (&str, &str) {
    fn into_chord(self) -> Option<Chord> {
        get_chord(self.1, Some(self.0), None)
    }

    fn written_tonic(&self) -> Option<String> {
        Some(self.0.to_string())
    }
}

impl IntoChord for (&str, &str, &str) {
    fn into_chord(self) -> Option<Chord> {
        get_chord(self.1, Some(self.0), Some(self.2))
    }

    fn written_tonic(&self) -> Option<String> {
        Some(self.0.to_string())
    }
}

/// Get a [`Chord`] from a symbol or a `(tonic, type[, bass])` tuple.
///
/// Returns `None` if the chord is not valid.
///
/// A symbol that isn't listed can be a listed type with alterations
/// (`"Cm7b5b9"`, `"C7(b9,#9)"`, `"Co9"`), kept as written in the symbol, with
/// or without spaces between them (`"Cm7 b9"` is `"Cm7b9"`). `"N.C."` ("no
/// chord") is a chord without notes.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::get("Cmaj7").unwrap().parts().notes.to_vec(), ["C", "E", "G", "B"]);
/// assert_eq!(chord::get(("C", "maj7")).unwrap().parts().symbol, "Cmaj7");
/// assert_eq!(chord::get("Cm7 b9").unwrap().parts().symbol, "Cm7b9");
/// assert_eq!(chord::get("Co9").unwrap().parts().notes.to_vec(), ["C", "Eb", "Gb", "Bbb", "D"]);
/// assert!(chord::get("N.C.").unwrap().parts().notes.is_empty());
/// // a type without a long name is named by its symbol
/// assert_eq!(chord::get("Cadd9").unwrap().parts().name, "Cadd9");
/// ```
pub fn get<C: IntoChord>(src: C) -> Option<Chord> {
    src.into_chord()
}

/// Alias of [`get`].
pub use self::get as chord;

/// Transpose a chord name by an interval.
///
/// If the chord has no tonic, the input is returned unchanged (not an empty
/// string).
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::transpose("Cmaj7", "5P"), "Gmaj7");
/// assert_eq!(chord::transpose("maj7", "5P"), "maj7");
/// ```
pub fn transpose(chord_name: &str, interval: &str) -> String {
    let (tonic, kind, bass) = tokenize(chord_name);

    if tonic.is_empty() {
        return chord_name.to_string();
    }

    let tr = transpose_note(bass, interval);

    let slash = if tr.is_empty() {
        String::new()
    } else {
        format!("/{}", tr)
    };

    format!("{}{kind}{slash}", transpose_note(tonic, interval))
}

/// Get the names of scales that contain all the notes of the chord.
///
/// Returns an empty vector for an invalid chord.
pub fn chord_scales(name: &str) -> Vec<String> {
    let c = name.into_chord();
    let Some(chord) = c else {
        return vec![];
    };

    let is_chord_included = is_superset_of(chord.chroma.as_str());

    scale_types()
        .iter()
        .filter_map(|s| {
            if is_chord_included(s.chroma.as_str()) {
                Some(s.name.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Get the symbols of chords that are supersets of the given chord (contain all
/// its notes and at least one more).
///
/// Returns an empty vector for an invalid chord.
pub fn extended(name: &str) -> Vec<String> {
    let Some(chord) = name.into_chord() else {
        return vec![];
    };

    let is_superset = is_superset_of(chord.chroma.as_str());

    chord_types()
        .iter()
        .filter_map(|c| {
            if is_superset(c.chroma.as_str()) {
                Some(format!(
                    "{}{}",
                    chord.tonic,
                    c.aliases.first().map_or("", |a| a.as_str())
                ))
            } else {
                None
            }
        })
        .collect()
}

/// Get the symbols of chords that are subsets of the given chord (all their
/// notes are contained in it).
///
/// Returns an empty vector for an invalid chord.
pub fn reduced(name: &str) -> Vec<String> {
    let Some(chord) = name.into_chord() else {
        return vec![];
    };

    let is_subset = is_subset_of(chord.chroma.as_str());

    chord_types()
        .iter()
        .filter_map(|c| {
            if is_subset(c.chroma.as_str()) {
                Some(format!(
                    "{}{}",
                    chord.tonic,
                    c.aliases.first().map_or("", |a| a.as_str())
                ))
            } else {
                None
            }
        })
        .collect()
}

/// Get the notes of a chord, optionally overriding the tonic.
///
/// Returns an empty vector for an invalid chord or a chord with no tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::notes("Cmaj7", None), ["C", "E", "G", "B"]);
/// assert_eq!(chord::notes("maj7", Some("D")), ["D", "F#", "A", "C#"]);
/// ```
pub fn notes<C: IntoChord>(chord_name: C, tonic: Option<&str>) -> Vec<String> {
    let Some(chord) = chord_name.into_chord() else {
        return vec![];
    };

    let note = tonic.filter(|s| !s.is_empty()).unwrap_or(&chord.tonic);

    if note.is_empty() {
        return vec![];
    }

    chord
        .intervals
        .iter()
        .map(|i| transpose_note(note, i.as_str()))
        .collect()
}

/// Build a function mapping a 1-based chord degree to a note.
///
/// Degree `0` returns an empty string; negative degrees descend. The notes
/// start from `tonic` when given, else from the tonic as written in chord
/// tokens (with its octave, as in `("C4", "M")`), else from the chord's tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// let d = chord::degrees("Cm", None);
/// assert_eq!(d(1), "C");
/// assert_eq!(d(2), "Eb");
/// assert_eq!(d(0), "");
/// assert_eq!(chord::degrees(("C4", "M"), None)(4), "C5");
/// ```
pub fn degrees<C: IntoChord>(chord_name: C, tonic: Option<&str>) -> impl Fn(i32) -> String {
    let (note, intervals) = start_and_intervals(chord_name, tonic);
    let transpose = tonic_intervals_transposer(intervals, Some(note));

    move |degree| {
        if degree == 0 {
            String::new()
        } else {
            transpose(if degree > 0 { degree - 1 } else { degree })
        }
    }
}

/// Build a function mapping a 0-based chord step to a note.
///
/// Like [`degrees`] but 0-indexed: step `0` is the tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// let s = chord::steps("Cm", None);
/// assert_eq!(s(0), "C");
/// assert_eq!(s(1), "Eb");
/// assert_eq!(chord::steps(("C4", "aug"), None)(-1), "G#3");
/// ```
pub fn steps<C: IntoChord>(chord_name: C, tonic: Option<&str>) -> impl Fn(i32) -> String {
    let (note, intervals) = start_and_intervals(chord_name, tonic);
    tonic_intervals_transposer(intervals, Some(note))
}

// The note `steps` and `degrees` start from (the given tonic, the tonic as
// written in chord tokens, or the chord's tonic) and the chord's intervals
fn start_and_intervals<C: IntoChord>(chord_name: C, tonic: Option<&str>) -> (String, Vec<String>) {
    let written = chord_name.written_tonic().filter(|s| !s.is_empty());
    let (chord_tonic, intervals) = match chord_name.into_chord() {
        Some(c) => (c.tonic, c.intervals),
        _ => (String::new(), vec![]),
    };
    let note = match tonic.filter(|s| !s.is_empty()) {
        Some(t) => t.to_string(),
        None => written.unwrap_or(chord_tonic),
    };
    (note, intervals)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(a: &str, b: &str, c: &str) -> ChordNameTokens {
        (a.to_string(), b.to_string(), c.to_string())
    }

    fn w(s: &str) -> Vec<String> {
        s.split(' ').map(|x| x.to_string()).collect()
    }

    #[test]
    fn test_tokenize() {
        assert_eq!(tokenize("Cmaj7"), t("C", "maj7", ""));
        assert_eq!(tokenize("c7"), t("C", "7", ""));
        assert_eq!(tokenize("maj7"), t("", "maj7", ""));
        assert_eq!(tokenize("c#4 m7b5"), t("C#", "4m7b5", ""));
        assert_eq!(tokenize("c#4m7b5"), t("C#", "4m7b5", ""));
        assert_eq!(tokenize("Cb7b5"), t("Cb", "7b5", ""));
        assert_eq!(tokenize("Eb7add6"), t("Eb", "7add6", ""));
        assert_eq!(tokenize("Bb6b5"), t("Bb", "6b5", ""));
        assert_eq!(tokenize("aug"), t("", "aug", ""));
        assert_eq!(tokenize("C11"), t("C", "11", ""));
        assert_eq!(tokenize("C13no5"), t("C", "13no5", ""));
        assert_eq!(tokenize("C64"), t("C", "64", ""));
        assert_eq!(tokenize("C9"), t("C", "9", ""));
        assert_eq!(tokenize("C5"), t("C", "5", ""));
        assert_eq!(tokenize("C4"), t("C", "4", ""));
        assert_eq!(tokenize("C4|\n"), t("", "C4|\n", ""));
        assert_eq!(tokenize("Cmaj7/G"), t("C", "maj7", "G"));
        assert_eq!(tokenize("bb6/a##"), t("Bb", "6", "A##"));
        assert_eq!(tokenize("bb6/a##5"), t("Bb", "6/a##5", ""));
    }

    #[test]
    fn test_get_chord_properties() {
        let c = get_chord("maj7", Some("G4"), Some("G4")).unwrap();
        assert_eq!(c.name, "G major seventh");
        assert_eq!(c.symbol, "Gmaj7");
        assert_eq!(c.tonic, "G");
        assert_eq!(c.root, "G");
        assert_eq!(c.bass, "");
        assert_eq!(c.root_degree, Some(1));
        assert_eq!(c.set_num, 2193);
        assert_eq!(c.kind, "major seventh");
        assert_eq!(c.aliases, ["maj7", "Δ", "ma7", "M7", "Maj7", "^7"]);
        assert_eq!(c.chroma, "100010010001");
        assert_eq!(c.intervals, ["1P", "3M", "5P", "7M"]);
        assert_eq!(c.normalized, "100010010001");
        assert_eq!(c.notes, ["G", "B", "D", "F#"]);
        assert_eq!(c.quality, ChordQuality::Major);
    }

    #[test]
    fn test_first_inversion() {
        let c = get_chord("maj7", Some("G4"), Some("B4")).unwrap();
        assert_eq!(c.name, "G major seventh over B");
        assert_eq!(c.symbol, "Gmaj7/B");
        assert_eq!(c.tonic, "G");
        assert_eq!(c.root, "B");
        assert_eq!(c.bass, "B");
        assert_eq!(c.root_degree, Some(2));
        assert_eq!(c.intervals, ["3M", "5P", "7M", "8P"]);
        assert_eq!(c.notes, ["B", "D", "F#", "G"]);
    }

    #[test]
    fn test_first_inversion_without_octave() {
        let c = get_chord("maj7", Some("G"), Some("B")).unwrap();
        assert_eq!(c.name, "G major seventh over B");
        assert_eq!(c.symbol, "Gmaj7/B");
        assert_eq!(c.root, "B");
        assert_eq!(c.bass, "B");
        assert_eq!(c.root_degree, Some(2));
        assert_eq!(c.intervals, ["3M", "5P", "7M", "8P"]);
        assert_eq!(c.notes, ["B", "D", "F#", "G"]);
    }

    #[test]
    fn test_second_inversion() {
        let c = get_chord("maj7", Some("G4"), Some("D5")).unwrap();
        assert_eq!(c.name, "G major seventh over D");
        assert_eq!(c.symbol, "Gmaj7/D");
        assert_eq!(c.root, "D");
        assert_eq!(c.bass, "D");
        assert_eq!(c.root_degree, Some(3));
        assert_eq!(c.intervals, ["5P", "7M", "8P", "10M"]);
        assert_eq!(c.notes, ["D", "F#", "G", "B"]);
    }

    #[test]
    fn test_without_root() {
        let c = get_chord("M7", Some("G"), None).unwrap();
        assert_eq!(c.symbol, "GM7");
        assert_eq!(c.name, "G major seventh");
        assert_eq!(c.notes, ["G", "B", "D", "F#"]);
    }

    #[test]
    fn test_root_degrees() {
        assert_eq!(
            get_chord("maj7", Some("C"), Some("C")).unwrap().root_degree,
            Some(1)
        );
        assert_eq!(
            get_chord("maj7", Some("C"), Some("D")).unwrap().root_degree,
            None
        );
    }

    #[test]
    fn test_without_tonic_nor_root() {
        let c = get_chord("dim", None, None).unwrap();
        assert_eq!(c.symbol, "dim");
        assert_eq!(c.name, "diminished");
        assert_eq!(c.tonic, "");
        assert_eq!(c.root, "");
        assert_eq!(c.bass, "");
        assert_eq!(c.root_degree, None);
        assert_eq!(c.kind, "diminished");
        assert_eq!(c.aliases, ["dim", "°", "o"]);
        assert_eq!(c.chroma, "100100100000");
        assert_eq!(c.intervals, ["1P", "3m", "5d"]);
        assert_eq!(c.normalized, "100000100100");
        assert!(c.notes.is_empty());
        assert_eq!(c.quality, ChordQuality::Diminished);
        assert_eq!(c.set_num, 2336);
    }

    #[test]
    fn test_chord() {
        let c = get("Cmaj7").unwrap();
        assert_eq!(c.symbol, "Cmaj7");
        assert_eq!(c.name, "C major seventh");
        assert_eq!(c.tonic, "C");
        assert_eq!(c.root, "");
        assert_eq!(c.bass, "");
        assert_eq!(c.root_degree, None);
        assert_eq!(c.kind, "major seventh");
        assert_eq!(c.intervals, ["1P", "3M", "5P", "7M"]);
        assert_eq!(c.notes, ["C", "E", "G", "B"]);

        assert!(get("hello").is_none());
        assert!(get("").is_none());
        assert_eq!(get("C").unwrap().name, "C major");

        let cb = chord("C/Bb").unwrap();
        assert_eq!(cb.aliases, ["M", "^", "", "maj"]);
        assert_eq!(cb.bass, "Bb");
        assert_eq!(cb.chroma, "100010010000");
        assert_eq!(cb.intervals, ["-2M", "1P", "3M", "5P"]);
        assert_eq!(cb.name, "C major over Bb");
        assert_eq!(cb.notes, ["Bb", "C", "E", "G"]);
        assert_eq!(cb.root, "");
        assert_eq!(cb.root_degree, None);
        assert_eq!(cb.set_num, 2192);
        assert_eq!(cb.symbol, "C/Bb");
        assert_eq!(cb.tonic, "C");
        assert_eq!(cb.kind, "major");
    }

    #[test]
    fn test_chord_without_tonic() {
        assert_eq!(get("dim").unwrap().name, "diminished");
        assert_eq!(get("dim7").unwrap().name, "diminished seventh");
        assert_eq!(get("alt7").unwrap().name, "altered");
    }

    #[test]
    fn test_notes_property() {
        assert_eq!(get("Cmaj7").unwrap().notes, ["C", "E", "G", "B"]);
        assert_eq!(get("Eb7add6").unwrap().notes, ["Eb", "G", "Bb", "Db", "C"]);
        assert_eq!(get(("C4", "maj7")).unwrap().notes, ["C", "E", "G", "B"]);
        assert_eq!(get("C7").unwrap().notes, ["C", "E", "G", "Bb"]);
        assert_eq!(get("Cmaj7#5").unwrap().notes, ["C", "E", "G#", "B"]);
        assert!(get("blah").is_none());
    }

    #[test]
    fn test_notes_with_two_params() {
        assert_eq!(get(("C", "maj7")).unwrap().notes, ["C", "E", "G", "B"]);
        assert_eq!(get(("C6", "maj7")).unwrap().notes, ["C", "E", "G", "B"]);
    }

    #[test]
    fn test_augmented_chords() {
        assert_eq!(get("Caug").unwrap().notes, ["C", "E", "G#"]);
        assert_eq!(get(("C", "aug")).unwrap().notes, ["C", "E", "G#"]);
    }

    #[test]
    fn test_intervals() {
        assert_eq!(get("maj7").unwrap().intervals, ["1P", "3M", "5P", "7M"]);
        assert_eq!(get("Cmaj7").unwrap().intervals, ["1P", "3M", "5P", "7M"]);
        assert_eq!(get("aug").unwrap().intervals, ["1P", "3M", "5A"]);
        assert_eq!(
            get("C13no5").unwrap().intervals,
            ["1P", "3M", "7m", "9M", "13M"]
        );
        assert_eq!(get("major").unwrap().intervals, ["1P", "3M", "5P"]);
    }

    #[test]
    fn test_notes_fn() {
        assert_eq!(notes("Cmaj7", None), ["C", "E", "G", "B"]);
        assert!(notes("maj7", None).is_empty());
        assert_eq!(notes("maj7", Some("C4")), ["C4", "E4", "G4", "B4"]);
        assert_eq!(notes("Cmaj7", Some("C4")), ["C4", "E4", "G4", "B4"]);
        assert_eq!(notes("Cmaj7", Some("D4")), ["D4", "F#4", "A4", "C#5"]);
        assert_eq!(notes("C/Bb", Some("D4")), ["C4", "D4", "F#4", "A4"]);
    }

    #[test]
    fn test_existence() {
        assert_eq!(get("C6add9").unwrap().name, "C sixth added ninth");
        assert!(get("maj7").is_some());
        assert!(get("Cmaj7").is_some());
        assert!(get("mixolydian").is_none());
    }

    #[test]
    fn test_chord_scales() {
        assert_eq!(
            chord_scales("C7b9"),
            [
                "phrygian dominant",
                "flamenco",
                "phrygian b4",
                "mixolydian b2",
                "spanish heptatonic",
                "half-whole diminished",
                "chromatic"
            ]
        );
    }

    #[test]
    fn test_transpose_chord_names() {
        assert_eq!(transpose("Eb7b9", "5P"), "Bb7b9");
        assert_eq!(transpose("7b9", "5P"), "7b9");
        assert_eq!(transpose("Cmaj7/B", "P5"), "Gmaj7/F#");
    }

    #[test]
    fn test_extended() {
        let mut got = extended("CMaj7");
        got.sort();
        let mut want =
            w("Cmaj#4 Cmaj7#9 Cmaj7#9#11 Cmaj9 Cmaj11 CM7add13 Cmaj13 Cmaj9#11 CM13#11 CM7b9");
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn test_reduced() {
        assert_eq!(reduced("CMaj7"), ["C5", "CM"]);
    }

    #[test]
    fn test_degrees_ascending() {
        let f = degrees("C", None);
        assert_eq!([1, 2, 3, 4].map(&f), ["C", "E", "G", "C"]);
        let f = degrees("CM", Some("C4"));
        assert_eq!([1, 2, 3, 4].map(&f), ["C4", "E4", "G4", "C5"]);
        let f = degrees("Cm6", Some("C4"));
        let got: Vec<String> = (1..=10).map(&f).collect();
        assert_eq!(got, w("C4 Eb4 G4 A4 C5 Eb5 G5 A5 C6 Eb6"));
        let f = degrees("C/B", None);
        assert_eq!([1, 2, 3, 4].map(&f), ["B", "C", "E", "G"]);
    }

    #[test]
    fn test_degrees_descending() {
        let f = degrees("C", None);
        assert_eq!([-1, -2, -3].map(&f), ["G", "E", "C"]);
        let f = degrees("CM", Some("C4"));
        assert_eq!([-1, -2, -3].map(&f), ["G3", "E3", "C3"]);
    }

    #[test]
    fn test_steps() {
        let f = steps("aug", Some("C4"));
        let got: Vec<String> = [-3, -2, -1, 0, 1, 2, 3].map(&f).to_vec();
        assert_eq!(got, w("C3 E3 G#3 C4 E4 G#4 C5"));
        // tonic with octave in chord tokens
        let f = steps(("C4", "aug"), None);
        let got: Vec<String> = [-3, -2, -1, 0, 1, 2, 3].map(&f).to_vec();
        assert_eq!(got, w("C3 E3 G#3 C4 E4 G#4 C5"));
        let f = degrees(("C4", "M"), None);
        assert_eq!([1, 2, 3, 4].map(&f), ["C4", "E4", "G4", "C5"]);
        let f = degrees(("C4", "M", "E"), None);
        assert_eq!([1, 2, 3, 4].map(&f), ["E4", "G4", "C5", "E5"]);
        // a given tonic still wins, and a symbol has no octave
        assert_eq!(steps(("C4", "M"), Some("D2"))(0), "D2");
        assert_eq!(steps("C4", None)(0), "C");
    }

    #[test]
    fn test_seventh_augmented_fifth_and_major_eleventh() {
        assert_eq!(get("Caug7").unwrap().kind, "seventh augmented fifth");
        assert_eq!(n("Cmaj11"), "C E G B D F");
        assert_eq!(get("CM11").unwrap().kind, "major eleventh");
    }

    fn n(symbol: &str) -> String {
        get(symbol).map_or(String::from("<none>"), |c| c.notes.join(" "))
    }

    fn assert_none(symbols: &[&str]) {
        for symbol in symbols {
            assert!(get(*symbol).is_none(), "{symbol}");
        }
    }

    #[test]
    fn test_family_and_complexity() {
        let c = get_chord("maj7", Some("G4"), Some("B4")).unwrap();
        assert_eq!(c.family(), Some(ChordFamily::Major));
        assert_eq!(c.complexity(), 1);
        assert_eq!(get("dim").unwrap().family(), Some(ChordFamily::Diminished));
        assert_eq!(get("dim").unwrap().complexity(), 0);
        let cb = get("C/Bb").unwrap();
        assert_eq!(cb.family(), Some(ChordFamily::Major));
        assert_eq!(cb.complexity(), 0);
        let family = |s: &str| get(s).unwrap().family().unwrap().to_string();
        assert_eq!(family("Cmaj7/B"), "major");
        assert_eq!(family("C7b9/E"), "dominant");
        assert_eq!(family("Dm7b5"), "half-diminished");
        assert_eq!(family("Cm7b5b9"), "half-diminished");
        assert_eq!(family("C7(b9,#9)"), "dominant");
        assert_eq!(family("C7(no3)"), "dominant");
        assert_eq!(family("C(no3)"), "power");
        assert_eq!(family("Cdim(maj7)"), "diminished");
        assert_eq!(family("C7sus4b9"), "suspended");
    }

    #[test]
    fn test_alteration_tokens() {
        assert_eq!(n("Cm7b5b9"), "C Eb Gb Bb Db");
        assert_eq!(n("Cm11b5"), "C Eb Gb Bb D F");
        assert_eq!(n("C7b9#9#11b13"), "C E G Bb Db D# F# Ab");
        assert_eq!(n("Cmaj7b9"), "C E G B Db");
        assert_eq!(n("C7sus4b9"), "C F G Bb Db");
        assert_eq!(n("C7+5"), "C E G# Bb");
        assert_eq!(n("C9#4"), "C E G Bb D F#");
        assert_eq!(n("Cmb6"), "C Eb G Ab");
        assert_eq!(n("Cmaddb9"), "C Eb G Db");
        assert_eq!(n("C7add11"), "C E G Bb F");
    }

    #[test]
    fn test_sharp_11_keeps_the_fifth() {
        assert_eq!(n("C7b9#11"), "C E G Bb Db F#");
        assert_eq!(n("C7#9#11"), "C E G Bb D# F#");
        assert_eq!(n("C6#11"), "C E G A F#");
    }

    #[test]
    fn test_chart_qualities_are_chords() {
        let qualities = "+ - -11 -13 -6 -69 -7 -7b6 -9b6 -9 -add2 -add4 -^11 -^13 -^7 -^9 -b6 -#5 13 13#11 13#9 13b9 13sus sus2 5 6 69 7 7#11 7#5 7#9 7#9#11 7#9#5 7add13 7alt 7susb9b13 7b9 7b9#11 7b9#9 7b9b13 7susb9 7sus 7susadd3 9 9#11 9#5 9sus ^13 ^13#11 ^7 ^7#11 ^7#9 ^7b5 ^7#5 ^9 ^9#11 add2 add4 h7 h9 maj o o7 o^7 sus4";
        let unknown: Vec<&str> = qualities
            .split(' ')
            .filter(|q| get(format!("C{q}").as_str()).is_none())
            .collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }

    #[test]
    fn test_minor_major_seventh_and_half_diminished_qualities() {
        assert_eq!(n("C-^11"), "C Eb G B D F");
        assert_eq!(n("C-^13"), "C Eb G B D A");
        assert_eq!(n("C7susadd3"), "C E F G Bb");
        assert_eq!(n("Ch9"), "C Eb Gb Bb D");
    }

    #[test]
    fn test_b5_lowers_the_fifth() {
        assert_eq!(n("C7b5b9"), "C E Gb Bb Db");
        assert_eq!(n("C7b9b5"), "C E Gb Bb Db");
        assert_eq!(n("C7b5#9"), "C E Gb Bb D#");
        assert_eq!(n("C7#9b5"), "C E Gb Bb D#");
        assert_eq!(n("C7b5b13"), "C E Gb Bb Ab");
        assert_eq!(n("C9b5b13"), "C E Gb Bb D Ab");
        assert_eq!(n("C7b5b9b13"), "C E Gb Bb Db Ab");
        assert_eq!(n("C6b5"), "C E Gb A");
        assert_eq!(n("CM6b5"), "C E Gb A");
    }

    #[test]
    fn test_types_without_a_long_name_are_named_by_their_symbol() {
        assert_eq!(get("Cadd9").unwrap().name, "Cadd9");
        assert_eq!(get("C2").unwrap().name, "C2");
        assert_eq!(get("C4").unwrap().name, "C4");
        assert_eq!(get("Cadd9/E").unwrap().name, "Cadd9 over E");
        assert_eq!(get("C7b9#9").unwrap().name, "C7b9#9");
        assert_eq!(get("add9").unwrap().name, "add9");
        assert_eq!(get("Cmaj7").unwrap().name, "C major seventh");
        assert_eq!(get("C/E").unwrap().name, "C major over E");
        assert_eq!(get("maj7").unwrap().name, "major seventh");
    }

    #[test]
    fn test_no_name_has_a_leading_or_trailing_space() {
        let mut tonics = vec![String::new()];
        for l in "CDEFGAB".chars() {
            tonics.extend([format!("{l}b"), l.to_string(), format!("{l}#")]);
        }
        for t in chord_types() {
            for tonic in &tonics {
                for alias in &t.aliases {
                    let c = get((tonic.as_str(), alias.as_str())).unwrap();
                    assert_eq!(c.name, c.name.trim(), "{tonic} {alias}");
                    if t.name.is_empty() {
                        assert_eq!(c.name, format!("{tonic}{alias}"));
                    }
                }
            }
        }
    }

    #[test]
    fn test_chart_qualities() {
        assert_eq!(n("C-7b6"), "C Eb G Ab Bb");
        assert_eq!(n("C-9b6"), "C Eb G Ab Bb D");
        assert_eq!(n("C-add2"), "C Eb G D");
        assert_eq!(n("C-add4"), "C Eb F G");
        assert_eq!(n("C-b6"), "C Eb G Ab");
        assert_eq!(n("C7susb9"), "C F G Bb Db");
        assert_eq!(n("C7susb9b13"), "C F G Bb Db Ab");
        assert_eq!(n("C^13#11"), "C E G B D F# A");
        assert_eq!(n("C^7#9"), "C E G B D#");
        assert_eq!(n("C^7b5"), "C E Gb B");
        assert_eq!(n("Cadd4"), "C E F G");
        assert_eq!(n("Co^7"), "C Eb Gb B");
        assert_eq!(n("C7alt"), "C E G# Bb D#");
    }

    #[test]
    fn test_altered_tone_replaces_natural() {
        assert_eq!(n("C13b9"), "C E G Bb Db A");
        assert_eq!(n("C9b9"), "C E G Bb Db");
        assert_eq!(n("C9#9"), "C E G Bb D#");
        assert_eq!(n("Cm11#11"), "C Eb G Bb D F#");
        assert_eq!(n("C13b13"), "C E G Bb D Ab");
        assert_eq!(n("Cmb5"), "C Eb Gb");
        assert_eq!(n("C7#5b9"), "C E G# Bb Db");
        // b13 and b6 keep the fifth
        assert_eq!(n("Cm9b13"), "C Eb G Bb D Ab");
    }

    #[test]
    fn test_tokens_in_parentheses() {
        assert_eq!(n("C7(b9,#9)"), "C E G Bb Db D#");
        assert_eq!(n("C7(b9, #9)"), "C E G Bb Db D#");
        assert_eq!(n("C7(b9 #9)"), "C E G Bb Db D#");
        assert_eq!(n("C7(b9#9)"), "C E G Bb Db D#");
        assert_eq!(n("C7(b9)(#11)"), "C E G Bb Db F#");
        assert_eq!(n("Cmaj7 (#11)"), "C E G B F#");
        assert_eq!(n("C7(9,13)"), "C E G Bb D A");
        assert_eq!(n("Cm7(11)"), "C Eb G Bb F");
        assert_eq!(n("C7(13)"), "C E G Bb A");
        assert_eq!(n("C6(9)"), "C E G A D");
    }

    #[test]
    fn test_symbol_without_base_is_major_triad() {
        assert_eq!(n("C(add9)"), "C E G D");
        assert_eq!(n("C(b5)"), "C E Gb");
        assert_eq!(n("C(#5)"), "C E G#");
        assert_eq!(n("C(no3)"), "C G");
        assert_eq!(n("C(maj7)"), "C E G B");
    }

    #[test]
    fn test_omissions() {
        assert_eq!(n("C7(no3)"), "C G Bb");
        assert_eq!(n("Cmaj7(no3)"), "C G B");
        assert_eq!(n("C9(no5)"), "C E Bb D");
        assert_eq!(n("Cm7no5"), "C Eb Bb");
        assert_eq!(n("C7#5no3"), "C G# Bb");
    }

    #[test]
    fn test_suspensions_replace_the_third() {
        assert_eq!(n("Cmaj7sus4"), "C F G B");
        assert_eq!(n("Cmaj9sus4"), "C F G B D");
        assert_eq!(n("Cmaj7sus2"), "C D G B");
        assert_eq!(n("CM7sus2"), "C D G B");
        assert_eq!(n("C7sus2"), "C D G Bb");
        assert_eq!(n("C9sus2"), "C D G Bb D");
        assert_eq!(n("C6sus4"), "C F G A");
        assert_eq!(n("C6sus2"), "C D G A");
        assert_eq!(n("Cmaj7sus"), "C F G B");
        assert_eq!(n("C7(sus4)"), "C F G Bb");
        assert_eq!(n("C7sus2b9"), "C D G Bb Db");
        assert_eq!(n("Ebmaj7sus2/Bb"), "Bb D Eb F");
        // the minor third is replaced too: the same chord as C7sus4
        assert_eq!(n("Cm7sus4"), "C F G Bb");
        assert_eq!(
            get("Cm7sus4").unwrap().intervals,
            get("C7sus4").unwrap().intervals
        );
    }

    #[test]
    fn test_suspensions_name_listed_types() {
        let c = get("Cmaj7sus4").unwrap();
        assert_eq!(c.aliases, get_chord_type("M7sus4").unwrap().aliases);
        assert_eq!(c.symbol, "Cmaj7sus4");
        assert_eq!(c.name, "Cmaj7sus4");
        let c = get("C7sus2").unwrap();
        assert_eq!(c.kind, "");
        assert_eq!(c.quality, ChordQuality::Unknown);
        assert_none(&["C7addsus4", "C7sus3", "C7sus9", "Cmaj7sus5"]);
    }

    #[test]
    fn test_major_seventh_token() {
        assert_eq!(n("Cdim(maj7)"), "C Eb Gb B");
        assert_eq!(n("Cm(maj7)"), "C Eb G B");
        assert_eq!(n("Caug(maj7)"), "C E G# B");
        assert_eq!(n("Cm9(^7)"), "C Eb G B D");
        assert_eq!(n("Cdim7(maj7)"), "C Eb Gb B");
        assert_eq!(n("C7(maj7)"), "C E G B");
        assert_eq!(n("C6maj7"), "C E G A B");
        // a bare major seventh can't replace a seventh: "C4maj7" is an octave
        // written inside a chord name, not quartal plus maj7
        assert_none(&["C7maj7", "C4maj7", "Cm7maj7", "C7^7", "C7M7"]);
    }

    #[test]
    fn test_tokens_cant_double_an_interval() {
        assert_none(&[
            "Cmaj7maj7",
            "Cmaj7(maj7)",
            "Csus4sus4",
            "Csus2sus2",
            "C7sus4sus4",
        ]);
        assert_eq!(n("Csus2sus4"), "C D F G");
    }

    #[test]
    fn test_diminished_ninth_and_eleventh() {
        assert_eq!(n("Cdim9"), "C Eb Gb Bbb D");
        assert_eq!(n("Co9"), "C Eb Gb Bbb D");
        assert_eq!(n("C°9"), "C Eb Gb Bbb D");
        assert_eq!(n("Cdim11"), "C Eb Gb Bbb D F");
        assert_eq!(n("Co11"), "C Eb Gb Bbb D F");
        assert_eq!(
            get("Co9").unwrap().intervals,
            get("Co7(9)").unwrap().intervals
        );
        assert_eq!(
            get("Co11").unwrap().intervals,
            get("Co7(9,11)").unwrap().intervals
        );
        let c = get("Co9").unwrap();
        assert_eq!(c.symbol, "Co9");
        assert_eq!(c.name, "Co9");
        assert_eq!(c.kind, "");
        assert_eq!(c.quality, ChordQuality::Diminished);
        assert_eq!(c.family(), Some(ChordFamily::Diminished));
        // more tokens can follow, and a bass
        assert_eq!(n("Co9b13"), "C Eb Gb Bbb D Ab");
        assert_eq!(n("Co11/Eb"), "Eb Gb Bbb D F C");
        // without a number, or in parentheses, the 9 is added to the triad
        assert_eq!(n("Co(9)"), "C Eb Gb D");
        assert_eq!(n("Cdimadd9"), "C Eb Gb D");
        // its 13th would be the diminished seventh
        assert_none(&["Cdim13", "Co13", "C°13", "Co9(foo)", "Co91"]);
    }

    #[test]
    fn test_qualifiers_separated_by_spaces() {
        assert_eq!(get("Cm7 b9").unwrap().symbol, "Cm7b9");
        assert_eq!(n("Cm7 b9"), n("Cm7b9"));
        assert_eq!(n("Cmin maj7"), "C Eb G B");
        assert_eq!(get("Cmin maj7").unwrap().kind, "minor/major seventh");
        assert_eq!(n("Cmaj add 9"), "C E G D");
        assert_eq!(n("C7(#5) b9"), "C E G# Bb Db");
        assert_eq!(n("Co7 add11"), "C Eb Gb Bbb F");
        assert_eq!(get("Cm7 b9/G").unwrap().symbol, "Cm7b9/G");
        assert_eq!(get_chord("m7 b9", Some("D"), None).unwrap().symbol, "Dm7b9");
        // names with spaces still work
        assert_eq!(get("C major seventh").unwrap().symbol, "Cmaj7");
        // and removing spaces doesn't make a chord of what isn't one
        assert_none(&["C7 maj7", "C7 9", "Cm7 foo"]);
    }

    #[test]
    fn test_composed_chord_properties() {
        let c = get("Cm7b5b9").unwrap();
        assert_eq!(c.name, "Cm7b5b9");
        assert_eq!(c.symbol, "Cm7b5b9");
        assert_eq!(c.tonic, "C");
        assert_eq!(c.kind, "");
        assert_eq!(c.root, "");
        assert_eq!(c.bass, "");
        assert_eq!(c.root_degree, None);
        assert_eq!(c.set_num, 3362);
        assert_eq!(c.chroma, "110100100010");
        assert_eq!(c.normalized, "100010110100");
        assert_eq!(c.quality, ChordQuality::Diminished);
        assert_eq!(c.family(), Some(ChordFamily::HalfDiminished));
        assert_eq!(c.complexity(), 2);
        assert!(c.aliases.is_empty());
        assert_eq!(c.intervals, ["1P", "3m", "5d", "7m", "9m"]);
        assert_eq!(c.notes, ["C", "Eb", "Gb", "Bb", "Db"]);

        let c = get("m7b5b9").unwrap();
        assert_eq!(c.tonic, "");
        assert_eq!(c.symbol, "m7b5b9");
        assert_eq!(c.intervals, ["1P", "3m", "5d", "7m", "9m"]);
        assert!(c.notes.is_empty());
        assert_eq!(get("C7(no3)").unwrap().quality, ChordQuality::Unknown);
        assert_eq!(get("C7b9#9#11b13").unwrap().quality, ChordQuality::Major);
    }

    #[test]
    fn test_composed_listed_type_keeps_the_symbol_as_written() {
        let c = get("Cm(maj7)").unwrap();
        assert_eq!(c.symbol, "Cm(maj7)");
        assert_eq!(c.kind, "minor/major seventh");
        assert_eq!(c.aliases, get("CmMaj7").unwrap().aliases);
        assert_eq!(c.intervals, ["1P", "3m", "5P", "7M"]);
        let c = get("C7(9,13)").unwrap();
        assert_eq!(c.symbol, "C7(9,13)");
        assert_eq!(c.kind, "dominant thirteenth");
        assert_eq!(get("C7(b9,#9)").unwrap().symbol, "C7(b9,#9)");
    }

    #[test]
    fn test_composed_chords_with_bass() {
        let c = get("C7(b9,#9)/E").unwrap();
        assert_eq!(c.symbol, "C7(b9,#9)/E");
        assert_eq!(c.bass, "E");
        assert_eq!(c.root, "E");
        assert_eq!(c.root_degree, Some(2));
        assert_eq!(c.notes, ["E", "G", "Bb", "Db", "D#", "C"]);
        let c = get("Cm7b5b9/D").unwrap();
        assert_eq!(c.symbol, "Cm7b5b9/D");
        assert_eq!(c.bass, "D");
        assert_eq!(c.root, "");
        assert_eq!(c.notes, ["D", "C", "Eb", "Gb", "Bb", "Db"]);
    }

    #[test]
    fn test_composed_chords_work_with_the_rest_of_the_module() {
        assert_eq!(transpose("C7(b9,#9)", "P5"), "G7(b9,#9)");
        assert_eq!(notes("m7b5b9", Some("D4")), w("D4 F4 Ab4 C5 Eb5"));
        assert_eq!(
            get_chord("m7b5b9", Some("D"), None).unwrap().notes,
            w("D F Ab C Eb")
        );
        assert_eq!(get(("D", "7(no3)")).unwrap().notes, w("D A C"));
        assert_eq!(degrees("7(no3)", Some("C4"))(3), "Bb4");
        assert!(chord_scales("Cm7b5b9").contains(&"locrian".to_string()));
    }

    #[test]
    fn test_symbols_that_arent_a_base_plus_tokens() {
        assert_none(&[
            "C7(b9",
            "C7b9)",
            "C7()",
            "C7(foo)",
            "C79",
            "C7 9",
            "C7(b11)",
            "C7(#13)",
            "C7(b2)",
            "Cadd#5",
            "C7addmaj7",
            "C7(no4)",
            "C7(alt)",
            "Cmaj7alt",
            "C(5)",
            "Cnonsense",
            "C(b9,)x",
            "#11",
        ]);
    }

    #[test]
    fn test_no_chord() {
        for symbol in ["N.C.", "NC", "n.c."] {
            let c = get(symbol).unwrap();
            assert_eq!(c.name, "no chord");
            assert_eq!(c.symbol, "N.C.");
            assert_eq!(c.kind, "no chord");
            assert_eq!(c.tonic, "");
            assert_eq!(c.root, "");
            assert_eq!(c.bass, "");
            assert_eq!(c.root_degree, None);
            assert_eq!(c.chroma, "");
            assert_eq!(c.normalized, "");
            assert_eq!(c.quality, ChordQuality::Unknown);
            assert_eq!(c.family(), None);
            assert_eq!(c.complexity(), 0);
            assert_eq!(c.aliases, ["N.C.", "NC"]);
            assert!(c.intervals.is_empty());
            assert!(c.notes.is_empty());
        }
        assert_eq!(get(("", "N.C.")), get("N.C."));
        assert_eq!(get_chord("NC", None, None), get("N.C."));
        assert_none(&["CN.C.", "N.C./E"]);
        assert!(get_chord("NC", Some("C"), None).is_none());
        assert!(notes("N.C.", None).is_empty());
        assert_eq!(transpose("N.C.", "P5"), "N.C.");
        assert!(chord_scales("N.C.").is_empty());
        assert!(extended("N.C.").is_empty());
        assert!(reduced("N.C.").is_empty());
    }

    #[test]
    fn test_composed_and_compacted_names() {
        // a type without a long name is named by its symbol
        assert_eq!(get("C7sus2").unwrap().name, "C7sus2");
        assert_eq!(get("m7b5b9").unwrap().name, "m7b5b9");
        assert_eq!(get("Cm7 b9/G").unwrap().name, "Cm7b9 over G");
        assert_eq!(get("Cmaj add 9").unwrap().symbol, "Cmajadd9");
        assert_eq!(get("Cmaj add 9").unwrap().name, "Cmajadd9");
        assert_eq!(get("C7(9,13)").unwrap().name, "C dominant thirteenth");
    }
}
