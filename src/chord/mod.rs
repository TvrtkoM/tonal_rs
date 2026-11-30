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
//!
//! The degrees of a chord are named as in chord symbols, from the root:
//! [`formula`] gives them (`"Cm7"` is `1 b3 5 b7`), [`degree_of`] and
//! [`note_of`] map notes to degrees and back, and [`degrees_by_importance`]
//! sorts them as jazz voicings keep them. [`tensions`] and [`classify`] tell
//! which notes fit over a chord, [`chord_scale`] and [`chord_scales`]
//! choose its scales in a key, [`fit_degree`] and [`fit_note`] move a note to
//! another chord, and [`substitutes`], [`tritone_substitute`] and
//! [`containing`] find chords that can take a chord's place or harmonise a
//! note.

mod compose;
mod degrees;
mod fit;
mod substitutes;
mod tensions;

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashSet;

use crate::chord_type::{
    ChordFamily, ChordQuality, ChordType, all as chord_types, complexity, family,
    get as get_chord_type,
};
use crate::interval::{semitones, subtract};
use crate::note::distance;
use crate::pcset::{is_subset_of, is_superset_of};
use crate::pitch::Named;
use crate::pitch_distance::{tonic_intervals_transposer, transpose as transpose_note};
use crate::pitch_note::{IntoNote, Note, note, tokenize_note};
use crate::scale_type::{ScaleType, all as scale_types, get as get_scale_type};

use self::degrees::{degree_to_interval, interval_to_degree, probable_degree, sort_by_importance};
use self::fit::fit_degree_in;
pub use self::substitutes::{
    ContainingChord, Substitute, SubstituteKind, SubstitutesOptions, containing, substitutes,
    tritone_substitute,
};
use self::tensions::{COMMON_CHORD_SCALES, chroma_pcs, clashes, degree_pc, slot_pcs, tensions_of};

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

/// Options of [`chord_scales`], [`chord_scale`] and, through
/// [`ClassifyOptions`], [`classify`].
///
/// ```rust
/// use tonal_rs::chord::{self, ChordScaleOptions};
/// let options = ChordScaleOptions { key: Some("C major".into()), ..Default::default() };
/// assert_eq!(chord::chord_scale("A7", options), "A mixolydian b6");
/// ```
#[derive(Debug, Clone, Default)]
pub struct ChordScaleOptions {
    /// A key or scale name, like `"C major"`: the scales are ranked by how
    /// many notes they share with it.
    pub key: Option<String>,
    /// The chord's tensions, as degree names (`["9", "13"]`), instead of
    /// [`tensions`]. They decide which scales agree with the chord.
    pub tensions: Option<Vec<String>>,
}

/// Get the names of the scales that contain all the notes of the chord,
/// ranked in `key` when one is given.
///
/// Without `key`, they come in the order of the scale dictionary. With `key`,
/// the same scales come in this order:
///
/// 1. the key's own scale (its mode on the chord's root), if it contains the
///    chord;
/// 2. the common chord scales (the modes of major, melodic minor and harmonic
///    minor, the two diminished scales and whole tone) whose notes agree
///    with the chord: none is another form of the chord's 3rd, 5th or 7th
///    that isn't a tension;
/// 3. the other common chord scales;
/// 4. the other scales.
///
/// Within each group, the fewest notes outside the key come first, then
/// seven-note scales, then the most notes shared with the key, then the order
/// of the common chord scales.
///
/// Returns an empty vector for an invalid chord, and, with `key`, for a chord
/// without tonic or an invalid key.
///
/// ```rust
/// use tonal_rs::chord::{self, ChordScaleOptions};
/// assert_eq!(
///     chord::chord_scales("C7b9", Default::default()),
///     [
///         "phrygian dominant",
///         "flamenco",
///         "phrygian b4",
///         "mixolydian b2",
///         "spanish heptatonic",
///         "half-whole diminished",
///         "chromatic",
///     ]
/// );
/// let options = ChordScaleOptions { key: Some("C major".into()), ..Default::default() };
/// let ranked = chord::chord_scales("D7", options);
/// assert_eq!(ranked[..3], ["mixolydian", "lydian dominant", "mixolydian b6"]);
/// assert!(chord::chord_scales("nonsense", Default::default()).is_empty());
/// ```
pub fn chord_scales(chord: &str, options: ChordScaleOptions) -> Vec<String> {
    let Some(c) = chord.into_chord() else {
        return vec![];
    };
    let scales = including_scales(&c);
    if options.key.as_deref().is_none_or(str::is_empty) {
        return scales.iter().map(|s| s.name.clone()).collect();
    }
    rank_scales(&c, &scales, &options)
}

/// Get the names of the scales that contain all the notes of the chord,
/// ranked in `key` when one is given. It is [`chord_scales`].
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::chord;
/// assert_eq!(
///     chord::chord_scales_with("C7b9", Default::default()),
///     chord::chord_scales("C7b9", Default::default())
/// );
/// ```
#[deprecated(note = "use `chord::chord_scales`, which takes the same options")]
pub fn chord_scales_with(chord: &str, options: ChordScaleOptions) -> Vec<String> {
    chord_scales(chord, options)
}

// The scale types that contain all the notes of a chord
fn including_scales(chord: &Chord) -> Vec<&'static ScaleType> {
    let is_chord_included = is_superset_of(chord.chroma.as_str());
    scale_types()
        .iter()
        .filter(|s| is_chord_included(s.chroma.as_str()))
        .collect()
}

/// Get the best scale for a chord: the first of
/// [`chord_scales`]' ranking, on the chord's tonic. Without `key`, the
/// common chord scales that agree with the chord come first.
///
/// Returns `""` for an invalid chord, a chord without tonic or an invalid key.
///
/// ```rust
/// use tonal_rs::chord::{self, ChordScaleOptions};
/// assert_eq!(chord::chord_scale("C7", Default::default()), "C mixolydian");
/// assert_eq!(chord::chord_scale("Cm7b5", Default::default()), "C locrian");
/// let in_c = |name: &str| {
///     chord::chord_scale(name, ChordScaleOptions { key: Some("C major".into()), ..Default::default() })
/// };
/// assert_eq!(in_c("E7"), "E phrygian dominant");
/// assert_eq!(in_c("Dm7b5"), "D locrian #2");
/// ```
pub fn chord_scale(chord: &str, options: ChordScaleOptions) -> String {
    let Some(c) = chord.into_chord().filter(|c| !c.tonic.is_empty()) else {
        return String::new();
    };
    let scales = including_scales(&c);
    match rank_scales(&c, &scales, &options).first() {
        Some(first) => format!("{} {first}", c.tonic),
        None => String::new(),
    }
}

// The pitch classes (from the root) of a chord's tones, its tensions and slots
struct ChordPcs {
    root: i32,
    tones: HashSet<i32>,
    slots: HashSet<i32>,
    tensions: HashSet<i32>,
}

fn chord_pcs(chord: &Chord, tensions: Option<&[String]>) -> Option<ChordPcs> {
    let root = note(&chord.tonic)?;
    let f = formula_of(chord);
    let mut tones: HashSet<i32> = f.iter().map(|d| degree_pc(d)).collect();
    if let Some(bass) = note(&chord.bass) {
        let _ = tones.insert((bass.chroma - root.chroma).rem_euclid(12));
    }
    let own;
    let list = match tensions {
        Some(list) => list,
        None => {
            own = tensions_of(&f);
            &own
        }
    };
    Some(ChordPcs {
        root: root.chroma,
        tones,
        slots: slot_pcs(&f),
        tensions: list
            .iter()
            .map(|d| degree_pc(d))
            .filter(|&pc| pc >= 0)
            .collect(),
    })
}

// The pitch classes of a key or scale name ("C major"), from `from`
fn key_pcs(key: &str, from: i32) -> Option<Vec<i32>> {
    let (tonic, kind) = key.split_once(' ')?;
    let tonic = note(tonic)?;
    let kind = get_scale_type(kind)?;
    Some(chroma_pcs(
        &kind.chroma,
        (from - tonic.chroma).rem_euclid(12),
    ))
}

fn rank_scales(chord: &Chord, scales: &[&ScaleType], options: &ChordScaleOptions) -> Vec<String> {
    let Some(pcs) = chord_pcs(chord, options.tensions.as_deref()) else {
        return vec![];
    };
    let key = match options.key.as_deref().filter(|k| !k.is_empty()) {
        Some(key) => match key_pcs(key, pcs.root) {
            Some(key) => Some(key),
            None => return vec![],
        },
        None => None,
    };
    let in_key: HashSet<i32> = key.iter().flatten().copied().collect();
    let common: Vec<&str> = COMMON_CHORD_SCALES
        .iter()
        .map(|n| get_scale_type(n).map_or("", |t| t.name.as_str()))
        .collect();
    let mut ranked: Vec<_> = scales
        .iter()
        .enumerate()
        .map(|(i, scale_type)| {
            let scale = chroma_pcs(&scale_type.chroma, 0);
            let out = if key.is_some() {
                scale.iter().filter(|pc| !in_key.contains(pc)).count()
            } else {
                0
            };
            let order = common.iter().position(|n| *n == scale_type.name);
            // another form of the chord's 3rd, 5th or 7th that isn't a tension
            let agrees = !scale.iter().any(|pc| {
                pcs.slots.contains(pc) && !pcs.tones.contains(pc) && !pcs.tensions.contains(pc)
            });
            let own = key.is_some() && out == 0 && scale.len() == in_key.len();
            let group = match (own, order, agrees) {
                (true, _, _) => 0,
                (_, None, _) => 3,
                (_, _, true) => 1,
                _ => 2,
            };
            let not_seven = usize::from(scale.len() != 7);
            let shared = if key.is_some() { scale.len() - out } else { 0 };
            let order = order.unwrap_or(common.len() + i);
            let rank = (group, out, not_seven, Reverse(shared), order);
            (rank, scale_type.name.clone())
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, name)| name).collect()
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

/// Get the tensions of a chord, as degree names: the notes that can be added
/// to it, by its 3rd, 5th and 7th, without the ones the chord already has.
///
/// The tensions are those of Ted Pease's and John Novello's tension tables,
/// without the rare ones: a dominant 7th takes `b9 9 #9 #11 b13 13`, a maj7
/// `9 #11 13`, an m7 `9 11`, an m7b5 `9 11 b13`. A tension on the pitch class
/// of a chord tone is left out, and so are the 9 and its alterations over a
/// major 3rd that has one of them, and the 13 and the b13 when the chord has
/// the other.
///
/// Returns an empty vector for an invalid chord.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::tensions("C7"), ["b9", "9", "#9", "#11", "b13", "13"]);
/// assert_eq!(chord::tensions("C9"), ["#11", "b13", "13"]);
/// assert_eq!(chord::tensions("Cm7"), ["9", "11"]);
/// assert!(chord::tensions("nonsense").is_empty());
/// ```
pub fn tensions<C: IntoChord>(chord: C) -> Vec<String> {
    tensions_of(&formula(chord))
}

/// The class of a note over a chord, as returned by [`classify`].
///
/// Its `Display` prints tonal's name: `"chord tone"`, `"tension"`, `"avoid"`
/// and `"outside"`.
///
/// ```rust
/// use tonal_rs::chord::NoteClass;
/// assert_eq!(NoteClass::ChordTone.to_string(), "chord tone");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteClass {
    /// A note of the chord, its bass included.
    ChordTone,
    /// A tension of the chord, or with a key or scale, a note of the scale
    /// that doesn't clash with the chord.
    Tension,
    /// A note that clashes with the chord: a half step above a chord tone, or
    /// another form of its 3rd, 5th or 7th, and not a tension.
    Avoid,
    /// Any other note.
    Outside,
}

impl std::fmt::Display for NoteClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NoteClass::ChordTone => "chord tone",
            NoteClass::Tension => "tension",
            NoteClass::Avoid => "avoid",
            NoteClass::Outside => "outside",
        })
    }
}

/// Options of [`classify`]: those of [`ChordScaleOptions`], and a scale.
///
/// ```rust
/// use tonal_rs::chord::{self, ClassifyOptions, NoteClass};
/// let options = ClassifyOptions { scale: Some("G phrygian dominant".into()), ..Default::default() };
/// assert_eq!(chord::classify("G7", "Ab", options), Some(NoteClass::Tension));
/// ```
#[derive(Debug, Clone, Default)]
pub struct ClassifyOptions {
    /// A key or scale name, like `"C major"`: the scale is the one
    /// [`chord_scale`] chooses in it.
    pub key: Option<String>,
    /// The chord's tensions, as degree names, instead of [`tensions`].
    pub tensions: Option<Vec<String>>,
    /// The scale over the chord, like `"G altered"`. It wins over `key`.
    pub scale: Option<String>,
}

/// Classify a note over a chord: a chord tone, a tension, a note to avoid or
/// a note outside.
///
/// Without a scale, the tensions are the chord's (see [`tensions`]) and
/// every other note that doesn't clash is outside. With `scale`, or with
/// `key` (the scale [`chord_scale`] chooses in it), the tensions are the
/// scale's notes that don't clash. The octave and spelling of the note don't
/// matter.
///
/// Returns `None` for an invalid chord or note, a chord without tonic, or an
/// invalid key or scale.
///
/// ```rust
/// use tonal_rs::chord::{self, ClassifyOptions, NoteClass};
/// assert_eq!(chord::classify("C7", "F", Default::default()), Some(NoteClass::Avoid));
/// assert_eq!(chord::classify("C7", "Db", Default::default()), Some(NoteClass::Tension));
/// assert_eq!(chord::classify("Dm7", "B", Default::default()), Some(NoteClass::Outside));
/// let in_c = ClassifyOptions { key: Some("C major".into()), ..Default::default() };
/// assert_eq!(chord::classify("Dm7", "B", in_c), Some(NoteClass::Tension));
/// assert_eq!(chord::classify("maj7", "C", Default::default()), None);
/// ```
pub fn classify(chord: &str, note_name: &str, options: ClassifyOptions) -> Option<NoteClass> {
    let c = chord.into_chord()?;
    let pcs = chord_pcs(&c, options.tensions.as_deref())?;
    let n = note(note_name)?;
    let scale_name = options.scale.clone().or_else(|| {
        let key = options.key.clone().filter(|k| !k.is_empty())?;
        let key_options = ChordScaleOptions {
            key: Some(key),
            tensions: options.tensions.clone(),
        };
        Some(chord_scale(chord, key_options))
    });
    let scale = match scale_name {
        Some(name) => Some(key_pcs(&name, pcs.root)?),
        None => None,
    };
    let pc = (n.chroma - pcs.root).rem_euclid(12);
    if pcs.tones.contains(&pc) {
        return Some(NoteClass::ChordTone);
    }
    if clashes(pc, &pcs.tones, &pcs.slots, &pcs.tensions) {
        return Some(NoteClass::Avoid);
    }
    let available = match scale {
        Some(scale) => scale.contains(&pc),
        None => pcs.tensions.contains(&pc),
    };
    Some(if available {
        NoteClass::Tension
    } else {
        NoteClass::Outside
    })
}

/// Get the bass note of a chord: the slash bass, or else the tonic, as a
/// pitch class, or with `octave`, as a note in that octave.
///
/// Returns `""` for an invalid chord or a chord without tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::bass("C7/E", None), "E");
/// assert_eq!(chord::bass("C7", None), "C");
/// assert_eq!(chord::bass("C7/E", Some(2)), "E2");
/// assert_eq!(chord::bass(("C4", "7"), None), "C");
/// assert_eq!(chord::bass("maj7", None), "");
/// ```
pub fn bass<C: IntoChord>(chord: C, octave: Option<i32>) -> String {
    let Some(c) = chord.into_chord() else {
        return String::new();
    };
    let name = if c.bass.is_empty() { &c.tonic } else { &c.bass };
    let Some(pc) = note(name).map(|n| n.pc) else {
        return String::new();
    };
    match octave {
        Some(octave) => format!("{pc}{octave}"),
        None => pc,
    }
}

// An interval an octave lower ("10M" is "3M")
fn down_octave(ivl: &str) -> String {
    let digits = ivl.len() - ivl.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    match ivl[..digits].parse::<i32>() {
        Ok(num) => format!("{}{}", num - 7, &ivl[digits..]),
        Err(_) => ivl.to_string(),
    }
}

// The intervals of the chord type, before the bass rotates or extends them
fn type_intervals(chord: &Chord) -> Vec<String> {
    let ivls = &chord.intervals;
    match chord.root_degree {
        Some(root_degree) if root_degree > 1 => {
            let moved = ivls.len().saturating_sub(root_degree as usize - 1);
            let lowered = ivls[moved..].iter().map(|ivl| down_octave(ivl));
            lowered.chain(ivls[..moved].iter().cloned()).collect()
        }
        _ if !chord.bass.is_empty() => ivls.iter().skip(1).cloned().collect(),
        _ => ivls.clone(),
    }
}

fn formula_of(chord: &Chord) -> Vec<String> {
    type_intervals(chord)
        .iter()
        .map(|ivl| interval_to_degree(ivl))
        .collect()
}

/// Get the formula of a chord: the degree names of its chord type, from the
/// root, as in chord symbols. A slash bass doesn't change it.
///
/// A degree is an optional accidental and a number: `"1"`, `"b3"`, `"#5"`,
/// `"bb7"`, `"b9"`, `"#11"`, `"13"`. The 9th, 11th and 13th keep their number
/// and the other intervals are reduced to the first octave, so the 6 of `C6`
/// is `"6"` and the 13 of `C13` is `"13"`.
///
/// Returns an empty vector for an invalid chord.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::formula("Cm7"), ["1", "b3", "5", "b7"]);
/// assert_eq!(chord::formula("C13/E"), ["1", "3", "5", "b7", "9", "13"]);
/// assert_eq!(chord::formula("dim7"), ["1", "b3", "b5", "bb7"]);
/// assert!(chord::formula("Cnonsense").is_empty());
/// ```
pub fn formula<C: IntoChord>(chord: C) -> Vec<String> {
    chord.into_chord().map_or(vec![], |c| formula_of(&c))
}

/// Get the degree of a note in a chord, by name (see [`formula`]), measured
/// from the root. The octave and spelling of the note don't matter.
///
/// A note that isn't a chord tone gets its most probable degree: `b9 9 #9 3
/// 11 #11 5 b13 13 b7 7` by its distance from the root, but a minor 3rd is
/// `"b3"` unless the chord has a major 3rd, a 4th is `"4"` in a chord without
/// 3rd and a major 6th is `"6"` in a chord without 7th.
///
/// Returns `""` for an invalid chord or note, or a chord without tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::degree_of("C7b9", "Db"), "b9");
/// assert_eq!(chord::degree_of("C7", "F"), "11");
/// assert_eq!(chord::degree_of("C", "A"), "6");
/// assert_eq!(chord::degree_of("C7/E", "E"), "3");
/// assert_eq!(chord::degree_of("maj7", "B"), "");
/// ```
pub fn degree_of<C: IntoChord>(chord: C, note_name: &str) -> String {
    let Some(c) = chord.into_chord() else {
        return String::new();
    };
    let (Some(tonic), Some(n)) = (note(&c.tonic), note(note_name)) else {
        return String::new();
    };
    let dist = (n.chroma - tonic.chroma).rem_euclid(12);
    let ivls = type_intervals(&c);
    let degrees: Vec<String> = ivls.iter().map(|ivl| interval_to_degree(ivl)).collect();
    match ivls
        .iter()
        .position(|ivl| semitones(ivl).map(|s| s % 12) == Some(dist))
    {
        Some(index) => degrees[index].clone(),
        None => probable_degree(dist, &degrees),
    }
}

/// Get the note of a chord at a degree name (see [`formula`]), counted from
/// the major scale of the root: `"b3"` of `Cm7` is `Eb` and `"3"` is `E`.
///
/// Returns `""` for an invalid chord or degree name, or a chord without tonic.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::note_of("C7b9", "b9"), "Db");
/// assert_eq!(chord::note_of("Cdim7", "bb7"), "Bbb");
/// assert_eq!(chord::note_of("Cm7", "3"), "E");
/// assert_eq!(chord::note_of("C", "x"), "");
/// ```
pub fn note_of<C: IntoChord>(chord: C, degree: &str) -> String {
    let ivl = degree_to_interval(degree);
    match chord.into_chord() {
        Some(c) if !c.tonic.is_empty() && !ivl.is_empty() => {
            transpose_note(c.tonic.as_str(), ivl.as_str())
        }
        _ => String::new(),
    }
}

/// Get the degrees of a chord (see [`formula`]) sorted by how much they
/// define it, as jazz voicings keep them:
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
///
/// The sources are Dobbins, *The Contemporary Jazz Pianist* vol. 2; Richards,
/// *Exploring Jazz Piano*; Levine, *The Jazz Piano Book*; DeGreg, *Jazz
/// Keyboard Harmony*; Haerle, *Jazz Piano Voicing Skills*.
///
/// Returns an empty vector for an invalid chord.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::degrees_by_importance("C13"), ["3", "b7", "13", "1", "9", "5"]);
/// assert_eq!(chord::degrees_by_importance("Cm7b5"), ["b3", "b7", "b5", "1"]);
/// ```
pub fn degrees_by_importance<C: IntoChord>(chord: C) -> Vec<String> {
    sort_by_importance(&formula(chord))
}

/// What [`fit_note`] keeps.
///
/// Its `Display` prints tonal's name, `"non-chord"`.
///
/// ```rust
/// use tonal_rs::chord::FitKeep;
/// assert_eq!(FitKeep::NonChord.to_string(), "non-chord");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FitKeep {
    /// A note that isn't a chord tone of the source chord keeps its degree.
    NonChord,
}

impl std::fmt::Display for FitKeep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FitKeep::NonChord => "non-chord",
        })
    }
}

/// Options of [`fit_note`].
///
/// ```rust
/// use tonal_rs::chord::{self, FitOptions};
/// let options = FitOptions { scale: Some("F locrian".into()), ..Default::default() };
/// assert_eq!(chord::fit_note("D4", "C7", "Fm7b5", options), "Gb4");
/// ```
#[derive(Debug, Clone, Default)]
pub struct FitOptions {
    /// The scale over the target chord, like `"F locrian"`: it decides before
    /// the chord's tensions (see [`fit_degree`]).
    pub scale: Option<String>,
    /// The root of the source chord goes to the slash bass of the target
    /// chord, when it has one.
    pub bass: bool,
    /// With [`FitKeep::NonChord`], a note that isn't a chord tone of the
    /// source chord keeps its degree.
    pub keep: Option<FitKeep>,
}

// The degrees of a scale name ("F locrian"), counted from a root
fn scale_degrees(scale_name: &str, root: &str) -> Option<Vec<String>> {
    let (tonic, kind) = scale_name.split_once(' ')?;
    let tonic = note(tonic)?;
    let kind = get_scale_type(kind)?;
    let degrees = kind
        .intervals
        .iter()
        .map(|ivl| {
            interval_to_degree(&distance(
                root,
                transpose_note(tonic.pc.as_str(), ivl.as_str()),
            ))
        })
        .collect();
    Some(degrees)
}

/// Fit a degree to a chord: the degree of the chord that plays the role of
/// `degree`, as when a melody or voicing moves to another chord. In order:
///
/// 1. a chord tone, or a tension (see [`tensions`]) that `scale` (if any)
///    has, stays;
/// 2. a chord tone with the same number (9 is 2, 11 is 4, 13 is 6), the
///    nearest in semitones, ties up: the 3 of `Cm7` is `"b3"`;
/// 3. a chord tone with the same pitch class: the #9 of `Cm7` is `"b3"`;
/// 4. with `scale`, the scale's note with the same number, keeping the
///    degree's number: the 9 of `Fm7b5` in `F locrian` is `"b9"`;
/// 5. a tension with the same number, the nearest: the 11 of `C7` is
///    `"#11"`;
/// 6. a 3rd on a chord without 3rd: its sus tone (the 3 of `C7sus4` is `"4"`);
/// 7. the degree stays.
///
/// `scale` is a scale name like `"F locrian"`, counted from the chord's root.
/// Returns `""` for an invalid degree, chord or scale.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::fit_degree("3", "Cm7", None), "b3");
/// assert_eq!(chord::fit_degree("11", "C7", None), "#11");
/// assert_eq!(chord::fit_degree("9", "Fm7b5", Some("F locrian")), "b9");
/// assert_eq!(chord::fit_degree("3", "C7sus4", None), "4");
/// assert_eq!(chord::fit_degree("x", "C7", None), "");
/// ```
pub fn fit_degree<C: IntoChord>(degree: &str, to: C, scale: Option<&str>) -> String {
    let Some(c) = to.into_chord() else {
        return String::new();
    };
    let f = formula_of(&c);
    if f.is_empty() {
        return String::new();
    }
    let scale = match scale.filter(|s| !s.is_empty()) {
        Some(name) => {
            let root = if c.tonic.is_empty() { "C" } else { &c.tonic };
            match scale_degrees(name, root) {
                Some(degrees) => Some(degrees),
                None => return String::new(),
            }
        }
        None => None,
    };
    fit_degree_in(degree, &f, &tensions_of(&f), scale.as_deref())
}

/// Fit a note from one chord to another: the note that plays its role (see
/// [`degree_of`] and [`fit_degree`]) in the target chord, near where the
/// root motion takes it.
///
/// A note with octave moves with the root, the nearest way (down a whole step
/// or up a tritone, not down a tritone), and lands on the octave of the
/// fitted note nearest that place, ties up. A pitch class gives a pitch
/// class. Mapping a phrase note by note keeps its shape.
///
/// Returns `""` for an invalid note or chord, a chord without tonic, or an
/// invalid scale.
///
/// ```rust
/// use tonal_rs::chord::{self, FitKeep, FitOptions};
/// assert_eq!(chord::fit_note("E4", "C7", "Fm7b5", Default::default()), "Ab4");
/// assert_eq!(chord::fit_note("F4", "C7", "Fmaj7", Default::default()), "B4");
/// assert_eq!(chord::fit_note("E", "C7", "Am7", Default::default()), "C");
/// let bass = FitOptions { bass: true, ..Default::default() };
/// assert_eq!(chord::fit_note("C3", "C7", "F7/Eb", bass), "Eb3");
/// let keep = FitOptions { keep: Some(FitKeep::NonChord), ..Default::default() };
/// assert_eq!(chord::fit_note("Db3", "C7", "Fmaj7", keep), "Gb3");
/// ```
pub fn fit_note(note_name: &str, from: &str, to: &str, options: FitOptions) -> String {
    let Some(n) = note(note_name) else {
        return String::new();
    };
    let (Some(source), Some(target)) = (from.into_chord(), to.into_chord()) else {
        return String::new();
    };
    let (Some(from_root), Some(to_root)) = (note(&source.tonic), note(&target.tonic)) else {
        return String::new();
    };
    let role = degree_of(from, &n.name);
    let kept = options.keep == Some(FitKeep::NonChord) && !formula_of(&source).contains(&role);
    let degree = if kept {
        role
    } else {
        fit_degree(&role, to, options.scale.as_deref())
    };
    if degree.is_empty() {
        return String::new();
    }
    let pc = if options.bass && degree == "1" && !target.bass.is_empty() {
        target.bass.clone()
    } else {
        note_of(to, &degree)
    };
    if pc.is_empty() || n.oct.is_none() {
        return pc;
    }
    let Some(base) = note(&format!("{pc}0")).map(|b| b.height) else {
        return pc;
    };

    // the root motion, the nearest way: -5 to +6 semitones
    let mut motion = (to_root.chroma - from_root.chroma).rem_euclid(12);
    if motion > 6 {
        motion -= 12;
    }
    let moved = n.height + motion;
    // the octave of `pc` nearest `moved`, ties up
    let below = (moved - base).div_euclid(12);
    let lower = base + 12 * below;
    let octave = if lower + 12 - moved <= moved - lower {
        below + 1
    } else {
        below
    };
    format!("{pc}{octave}")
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
            chord_scales("C7b9", ChordScaleOptions::default()),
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
        assert!(
            chord_scales("Cm7b5b9", ChordScaleOptions::default()).contains(&"locrian".to_string())
        );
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
        assert!(chord_scales("N.C.", ChordScaleOptions::default()).is_empty());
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

    #[test]
    fn test_bass() {
        assert_eq!(bass("C7/E", None), "E");
        assert_eq!(bass("C7", None), "C");
        assert_eq!(bass("Bb7/Ab", None), "Ab");
        assert_eq!(bass("C7/E", Some(2)), "E2");
        assert_eq!(bass("Cmaj7", Some(-1)), "C-1");
        // tokens with the tonic octave give the pitch class
        assert_eq!(bass(("C4", "7"), None), "C");
        assert_eq!(bass(("C", "7", "G"), Some(2)), "G2");
        // no tonic, not a chord
        assert_eq!(bass("maj7", None), "");
        assert_eq!(bass("nonsense", None), "");
        assert_eq!(bass("N.C.", None), "");
    }

    const TONICS: &str = "C C# Db D Eb E F F# Gb G Ab A Bb B";
    const NOTES: &str = "C C# D Eb E F F# G Ab A Bb B";

    #[test]
    fn test_degree_of_chord_tones() {
        assert_eq!(degree_of("C7b9", "Db"), "b9");
        assert_eq!(degree_of("C7b9", "C#4"), "b9");
        assert_eq!(degree_of("Cm7", "Eb"), "b3");
        assert_eq!(degree_of("Cdim7", "A"), "bb7");
        assert_eq!(degree_of("C7#5", "G#"), "#5");
        assert_eq!(degree_of("C6", "A"), "6");
        assert_eq!(degree_of("C13", "A"), "13");
        assert_eq!(degree_of("Csus4", "F"), "4");
        assert_eq!(degree_of("C11", "F"), "11");
        assert_eq!(degree_of("Csus2", "D"), "2");
        assert_eq!(degree_of("Cadd9", "D"), "9");
        assert_eq!(degree_of("C4", "Eb"), "b3");
        assert_eq!(degree_of("C7b9#9", "Eb"), "#9");
    }

    #[test]
    fn test_degree_of_other_notes() {
        let degrees = |chord: &str| -> String {
            w(NOTES)
                .iter()
                .map(|n| degree_of(chord, n))
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(degrees("C"), "1 b9 9 #9 3 11 #11 5 b13 6 b7 7");
        assert_eq!(degrees("C7"), "1 b9 9 #9 3 11 #11 5 b13 13 b7 7");
        assert_eq!(degrees("Cm"), "1 b9 9 b3 3 11 #11 5 b13 6 b7 7");
        assert_eq!(degrees("Cm7"), "1 b9 9 b3 3 11 #11 5 b13 13 b7 7");
        assert_eq!(degrees("Csus4"), "1 b9 9 b3 3 4 #11 5 b13 6 b7 7");
        assert_eq!(degrees("C5"), "1 b9 9 b3 3 4 #11 5 b13 6 b7 7");
        assert_eq!(degrees("Cdim7"), "1 b9 9 b3 3 11 b5 5 b13 bb7 b7 7");
        assert_eq!(degree_of("C7(no3)", "F"), "4");
        assert_eq!(degree_of("Cdim", "A"), "6");
    }

    #[test]
    fn test_degree_of_from_the_root() {
        assert_eq!(degree_of("C7/E", "E"), "3");
        assert_eq!(degree_of("C7/E", "C"), "1");
        assert_eq!(degree_of("Csus2/G", "D"), "2");
        assert_eq!(degree_of("C/D", "D"), "9");
        assert_eq!(degree_of(("C4", "maj7"), "B"), "7");
    }

    #[test]
    fn test_degree_of_invalid() {
        assert_eq!(degree_of("maj7", "B"), "");
        assert_eq!(degree_of("C", "x"), "");
        assert_eq!(degree_of("Cnonsense", "C"), "");
        assert_eq!(degree_of("N.C.", "C"), "");
    }

    #[test]
    fn test_note_of() {
        assert_eq!(note_of("C7b9", "b9"), "Db");
        assert_eq!(note_of("C#7", "b9"), "D");
        assert_eq!(note_of("Cdim7", "bb7"), "Bbb");
        assert_eq!(note_of("C", "13"), "A");
        assert_eq!(note_of("C", "#11"), "F#");
        assert_eq!(note_of("C", "b5"), "Gb");
        assert_eq!(note_of(("C4", "7"), "b7"), "Bb");
        assert_eq!(note_of("C7/E", "1"), "C");
        assert_eq!(note_of("C", "8"), "C");
        // counted from the major scale of the root
        assert_eq!(note_of("Cm7", "b3"), "Eb");
        assert_eq!(note_of("Cm7", "3"), "E");
        assert_eq!(note_of("Cm7", "7"), "B");
        assert_eq!(note_of("C7#5", "5"), "G");
        assert_eq!(note_of("C7b9", "9"), "D");
    }

    #[test]
    fn test_note_of_invalid() {
        assert_eq!(note_of("maj7", "3"), "");
        for degree in ["x", "", "0", "b#3"] {
            assert_eq!(note_of("C", degree), "", "{degree}");
        }
        assert_eq!(note_of("Cnonsense", "3"), "");
        assert_eq!(note_of("N.C.", "1"), "");
    }

    #[test]
    fn test_formula() {
        assert_eq!(formula("Cm7"), w("1 b3 5 b7"));
        assert_eq!(formula("dim7"), w("1 b3 b5 bb7"));
        assert_eq!(formula("C6"), w("1 3 5 6"));
        assert_eq!(formula("C13"), w("1 3 5 b7 9 13"));
        assert_eq!(formula("Csus4"), w("1 4 5"));
        assert_eq!(formula("C11"), w("1 5 b7 9 11"));
        assert_eq!(formula("C4"), w("1 4 b7 b3"));
        assert_eq!(formula("C7b9#11"), w("1 3 5 b7 b9 #11"));
        assert_eq!(formula("C13/E"), w("1 3 5 b7 9 13"));
        assert_eq!(formula("Csus2/G"), w("1 2 5"));
        assert_eq!(formula("Cmaj7/B"), w("1 3 5 7"));
        assert_eq!(formula("C/D"), w("1 3 5"));
        assert!(formula("Cnonsense").is_empty());
        assert!(formula("N.C.").is_empty());
    }

    #[test]
    fn test_every_chord_tone_has_its_degree() {
        for t in chord_types() {
            for tonic in w(TONICS) {
                let chord = (tonic.as_str(), t.aliases[0].as_str());
                let ns = notes(chord, None);
                let degrees: Vec<String> = ns.iter().map(|n| degree_of(chord, n)).collect();
                assert_eq!(degrees, formula(chord), "{chord:?}");
                let unique: HashSet<&String> = degrees.iter().collect();
                assert_eq!(unique.len(), ns.len(), "{chord:?}");
                let back: Vec<String> = degrees.iter().map(|d| note_of(chord, d)).collect();
                assert_eq!(back, ns, "{chord:?}");
            }
        }
    }

    #[test]
    fn test_every_note_has_a_degree() {
        for t in chord_types() {
            for tonic in w(TONICS) {
                let chord = (tonic.as_str(), t.aliases[0].as_str());
                for n in w(NOTES) {
                    let name = if tonic == "C" {
                        n.clone()
                    } else {
                        format!("{n}4")
                    };
                    let degree = degree_of(chord, &name);
                    assert!(
                        !degree_to_interval(&degree).is_empty(),
                        "{chord:?} {n}: {degree}"
                    );
                    let back = note(&note_of(chord, &degree)).map(|n| n.chroma);
                    assert_eq!(back, note(&n).map(|n| n.chroma), "{chord:?} {n}: {degree}");
                }
            }
        }
    }

    #[test]
    fn test_degrees_by_importance() {
        let cases = [
            ("C", "3 1 5"),
            ("Cm", "b3 1 5"),
            ("Cdim", "b3 b5 1"),
            ("Caug", "3 #5 1"),
            ("C5", "1 5"),
            ("C6", "3 6 1 5"),
            ("m6", "b3 6 1 5"),
            ("C6/9", "3 6 9 1 5"),
            ("Csus4", "4 1 5"),
            ("Csus2", "2 1 5"),
            ("C7sus4", "4 b7 1 5"),
            ("C9sus4", "4 b7 9 1 5"),
            ("C11", "11 b7 9 1 5"),
            ("Cmaj7", "3 7 1 5"),
            ("C7", "3 b7 1 5"),
            ("Cm7b5", "b3 b7 b5 1"),
            ("Cdim7", "b3 bb7 b5 1"),
            ("C7#5", "3 b7 #5 1"),
            ("C7b9", "3 b7 b9 1 5"),
            ("C7#5#9", "3 b7 #5 #9 1"),
            ("Calt7", "3 b7 b9 1"),
            ("C7b9b13", "3 b7 b13 b9 1 5"),
            ("C13", "3 b7 13 1 9 5"),
            ("Cm11", "b3 b7 11 1 9 5"),
            ("C13#11", "3 b7 13 #11 1 9 5"),
            ("C7(no3)", "b7 1 5"),
            ("C7/E", "3 b7 1 5"),
            // the extension that names the chord comes before the root
            ("Cmaj9", "3 7 9 1 5"),
            ("Cm9", "b3 b7 9 1 5"),
        ];
        for (chord, expected) in cases {
            assert_eq!(degrees_by_importance(chord), w(expected), "{chord}");
        }
        assert_eq!(degrees_by_importance("Co7")[..2], w("b3 bb7"));
        assert!(degrees_by_importance("Cnonsense").is_empty());
    }

    #[test]
    fn test_degrees_by_importance_of_every_chord_type() {
        for t in chord_types() {
            let chord = ("C", t.aliases[0].as_str());
            let degrees = formula(chord);
            let sorted = degrees_by_importance(chord);
            let (mut a, mut b) = (sorted.clone(), degrees.clone());
            a.sort();
            b.sort();
            assert_eq!(a, b, "{chord:?}");
            let third = degrees
                .iter()
                .find(|d| d.trim_start_matches(['b', '#']) == "3");
            if let Some(third) = third {
                assert_eq!(&sorted[0], third, "{chord:?}");
            }
            // the natural fifth is always last
            if sorted.iter().any(|d| d == "5") {
                assert_eq!(sorted.last().unwrap(), "5", "{chord:?}");
            }
        }
    }

    #[test]
    fn test_chord_scales_without_key() {
        let unranked = chord_scales("C7b9", ChordScaleOptions::default());
        let tensions_only = ChordScaleOptions {
            tensions: Some(w("9")),
            ..Default::default()
        };
        assert_eq!(chord_scales("C7b9", tensions_only), unranked);
        let empty_key = ChordScaleOptions {
            key: Some(String::new()),
            ..Default::default()
        };
        assert_eq!(chord_scales("C7b9", empty_key), unranked);
    }

    #[test]
    #[allow(deprecated)]
    fn test_chord_scales_with_is_chord_scales() {
        let in_c = || ChordScaleOptions {
            key: Some("C major".into()),
            ..Default::default()
        };
        assert_eq!(
            chord_scales_with("C7b9", ChordScaleOptions::default()),
            chord_scales("C7b9", ChordScaleOptions::default())
        );
        assert_eq!(chord_scales_with("D7", in_c()), chord_scales("D7", in_c()));
    }

    #[test]
    fn test_note_class_and_fit_keep_display() {
        let classes: Vec<String> = [
            NoteClass::ChordTone,
            NoteClass::Tension,
            NoteClass::Avoid,
            NoteClass::Outside,
        ]
        .iter()
        .map(|c| c.to_string())
        .collect();
        assert_eq!(classes, ["chord tone", "tension", "avoid", "outside"]);
        assert_eq!(FitKeep::NonChord.to_string(), "non-chord");
    }
}
