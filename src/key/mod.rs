//! Major and minor keys, their scales and their chords.
//!
//! Build a [`MajorKey`] or [`MinorKey`] from a tonic with [`major_key`] /
//! [`minor_key`] to get its scale, diatonic triads and sevenths, harmonic
//! functions, secondary dominants and more. Minor keys carry the natural,
//! harmonic and melodic forms. [`major_tonic_from_key_signature`] resolves a
//! key signature to its tonic.
//!
//! A key is also named, as in `"C major"`, `"A minor"` or `"C"` (major), to
//! analyse a chord in it ([`analyze_chord`]), list the chords it borrows from
//! its parallel scales ([`borrowed_chords`]), find the substitutes of a chord
//! in it ([`substitutes`]) or the chords it shares with another key
//! ([`pivot_chords`]).

mod analyze;
mod pivot;
mod substitutes;

use std::borrow::Cow;

pub use self::analyze::{
    AnalyzeChordOptions, ChordReading, ChordSource, HarmonicFunction, Resolution,
};
pub use self::pivot::{PivotChord, PivotChordsOptions};
pub use self::substitutes::{
    BorrowedChord, KeySubstitute, KeySubstituteKind, KeySubstitutesOptions,
};
pub use crate::chord::SupertonicQuality;
use crate::chord::tritone_substitute;
use crate::note::{transpose, transpose_fifths};
use crate::pitch::Named;
use crate::pitch_note::{IntoNote, acc_to_alt, alt_to_acc};
use crate::roman_numeral::IntoRomanNumeral;

/// The harmonic content of one key scale: its notes, chords and related
/// harmony.
///
/// Fields are private; read them through [`KeyScale::parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyScale {
    pub(crate) tonic: String,
    pub(crate) grades: Vec<String>,
    pub(crate) intervals: Vec<String>,
    pub(crate) scale: Vec<String>,
    pub(crate) triads: Vec<String>,
    pub(crate) chords: Vec<String>,
    pub(crate) chords_harmonic_function: Vec<Option<HarmonicFunction>>,
    pub(crate) chord_scales: Vec<String>,
    pub(crate) secondary_dominants: Vec<Option<String>>,
    pub(crate) secondary_dominant_supertonics: Vec<Option<String>>,
    pub(crate) substitute_dominants: Vec<Option<String>>,
    pub(crate) substitute_dominant_supertonics: Vec<Option<String>>,
}

/// A major key: its scale plus tonic, relative minor and key signature.
///
/// Fields are private; read them through [`MajorKey::parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MajorKey {
    pub(crate) scale: KeyScale,
    pub(crate) minor_relative: String,
    pub(crate) tonic: String,
    pub(crate) alteration: i32,
    pub(crate) key_signature: String,
}

/// A minor key, carrying the natural, harmonic and melodic scales.
///
/// Fields are private; read them through [`MinorKey::parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinorKey {
    pub(crate) major_relative: String,
    pub(crate) tonic: String,
    pub(crate) alteration: i32,
    pub(crate) key_signature: String,
    pub(crate) natural: KeyScale,
    pub(crate) harmonic: KeyScale,
    pub(crate) melodic: KeyScale,
}

/// A chord within a key, with the harmonic roles it plays.
///
/// Fields are private; read them through [`KeyChord::parts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    pub(crate) name: String,
    pub(crate) roles: Vec<String>,
}

impl Named for KeyChord {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for KeyChord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// A borrowing, fully public view of a [`KeyScale`], returned by
/// [`KeyScale::parts`].
#[derive(Debug, Clone, Copy)]
pub struct KeyScaleParts<'a> {
    /// The tonic note.
    pub tonic: &'a str,
    /// The roman-numeral grades, e.g. `["I", "II", …]`.
    pub grades: &'a [String],
    /// The intervals from the tonic.
    pub intervals: &'a [String],
    /// The scale notes.
    pub scale: &'a [String],
    /// The diatonic triads.
    pub triads: &'a [String],
    /// The diatonic seventh chords.
    pub chords: &'a [String],
    /// The harmonic function of each chord, or `None` for a degree without one
    /// (the sixth and seventh of the melodic minor scale).
    pub chords_harmonic_function: &'a [Option<HarmonicFunction>],
    /// The scale to use over each chord.
    pub chord_scales: &'a [String],
    /// The secondary dominant of each degree, or `None` for a degree without
    /// one.
    pub secondary_dominants: &'a [Option<String>],
    /// The related ii chord of each secondary dominant: an m7, or an m7b5
    /// when the degree's triad is minor or diminished. `None` where the degree
    /// has no secondary dominant.
    pub secondary_dominant_supertonics: &'a [Option<String>],
    /// The tritone-substitute dominant of each degree, as
    /// [`chord::tritone_substitute`](crate::chord::tritone_substitute) spells
    /// it: a diminished 5th above the secondary dominant (`Gb7` for `C7`),
    /// unless that needs a double flat or sharp (`A7`, not `Bbb7`, for `Eb7`).
    /// `None` where the degree has no secondary dominant.
    pub substitute_dominants: &'a [Option<String>],
    /// The related ii chord of each substitute dominant, always an m7, or
    /// `None` where the degree has no substitute dominant.
    pub substitute_dominant_supertonics: &'a [Option<String>],
}

/// A borrowing, fully public view of a [`MajorKey`], returned by
/// [`MajorKey::parts`].
#[derive(Debug, Clone, Copy)]
pub struct MajorKeyParts<'a> {
    /// The key scale and its harmony.
    pub scale: &'a KeyScale,
    /// The relative minor tonic.
    pub minor_relative: &'a str,
    /// The tonic note.
    pub tonic: &'a str,
    /// The number of sharps (positive) or flats (negative).
    pub alteration: i32,
    /// The key signature as accidentals.
    pub key_signature: &'a str,
}

/// A borrowing, fully public view of a [`MinorKey`], returned by
/// [`MinorKey::parts`].
#[derive(Debug, Clone, Copy)]
pub struct MinorKeyParts<'a> {
    /// The relative major tonic.
    pub major_relative: &'a str,
    /// The tonic note.
    pub tonic: &'a str,
    /// The number of sharps (positive) or flats (negative).
    pub alteration: i32,
    /// The key signature as accidentals.
    pub key_signature: &'a str,
    /// The natural minor scale.
    pub natural: &'a KeyScale,
    /// The harmonic minor scale.
    pub harmonic: &'a KeyScale,
    /// The melodic minor scale.
    pub melodic: &'a KeyScale,
}

/// A borrowing, fully public view of a [`KeyChord`], returned by
/// [`KeyChord::parts`].
#[derive(Debug, Clone, Copy)]
pub struct KeyChordParts<'a> {
    /// The chord name.
    pub name: &'a str,
    /// The harmonic roles the chord plays in the key.
    pub roles: &'a [String],
}

impl KeyScale {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> KeyScaleParts<'_> {
        KeyScaleParts {
            tonic: &self.tonic,
            grades: &self.grades,
            intervals: &self.intervals,
            scale: &self.scale,
            triads: &self.triads,
            chords: &self.chords,
            chords_harmonic_function: &self.chords_harmonic_function,
            chord_scales: &self.chord_scales,
            secondary_dominants: &self.secondary_dominants,
            secondary_dominant_supertonics: &self.secondary_dominant_supertonics,
            substitute_dominants: &self.substitute_dominants,
            substitute_dominant_supertonics: &self.substitute_dominant_supertonics,
        }
    }
}

impl MajorKey {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> MajorKeyParts<'_> {
        MajorKeyParts {
            scale: &self.scale,
            minor_relative: &self.minor_relative,
            tonic: &self.tonic,
            alteration: self.alteration,
            key_signature: &self.key_signature,
        }
    }
}

impl MinorKey {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> MinorKeyParts<'_> {
        MinorKeyParts {
            major_relative: &self.major_relative,
            tonic: &self.tonic,
            alteration: self.alteration,
            key_signature: &self.key_signature,
            natural: &self.natural,
            harmonic: &self.harmonic,
            melodic: &self.melodic,
        }
    }
}

impl KeyChord {
    /// A borrowing view of all fields.
    pub fn parts(&self) -> KeyChordParts<'_> {
        KeyChordParts {
            name: &self.name,
            roles: &self.roles,
        }
    }
}

fn map_scale_to_type(scale: &[String], list: &[&str], sep: &str) -> Vec<String> {
    list.iter()
        .enumerate()
        .map(|(i, kind)| format!("{}{sep}{kind}", scale[i]))
        .collect()
}

// The root of the ii that goes before a dominant 7 chord: a perfect 5th above
// the dominant's root.
fn supertonic_root(dominant: &str) -> String {
    transpose(dominant.strip_suffix('7').unwrap_or(dominant), "5P")
}

// The related ii of each secondary dominant: m7b5 when the dominant resolves to
// a minor or diminished triad, m7 otherwise.
fn supertonics(dominants: &[Option<String>], target_triads: &[&str]) -> Vec<Option<String>> {
    dominants
        .iter()
        .zip(target_triads)
        .map(|(chord, target)| {
            let chord = chord.as_ref()?;
            let is_minor = matches!(*target, "m" | "dim");
            let quality = if is_minor { "m7b5" } else { "m7" };
            Some(format!("{}{quality}", supertonic_root(chord)))
        })
        .collect()
}

// The related ii of each substitute dominant, always m7.
fn substitute_supertonics(dominants: &[Option<String>]) -> Vec<Option<String>> {
    dominants
        .iter()
        .map(|chord| {
            chord
                .as_ref()
                .map(|chord| format!("{}m7", supertonic_root(chord)))
        })
        .collect()
}

fn key_scale(
    grades: &[&str],
    triads: &[&str],
    chord_types: &[&str],
    harmonic_functions: &[&str],
    chord_scales: &[&str],
) -> impl Fn(&str) -> KeyScale {
    move |tonic| {
        let intervals: Vec<_> = grades
            .iter()
            .map(|gr| {
                gr.into_roman_numeral()
                    .map(|r| r.interval)
                    .unwrap_or(String::new())
            })
            .collect();
        let scale: Vec<_> = intervals
            .iter()
            .map(|ivl| transpose(tonic, ivl.as_str()))
            .collect();

        let chords = map_scale_to_type(&scale, chord_types, "");

        let secondary_dominants: Vec<Option<String>> = scale
            .iter()
            .map(|note| {
                let note = transpose(note.as_str(), "5P");
                let seventh = format!("{}7", note);

                if scale.contains(&note) && !chords.contains(&seventh) {
                    Some(seventh)
                } else {
                    None
                }
            })
            .collect();

        let secondary_dominant_supertonics = supertonics(&secondary_dominants, triads);

        let substitute_dominants: Vec<Option<String>> = secondary_dominants
            .iter()
            .map(|chord| chord.as_ref().map(|chord| tritone_substitute(chord)))
            .collect();

        let substitute_dominant_supertonics = substitute_supertonics(&substitute_dominants);

        let grades: Vec<String> = grades.iter().map(|g| g.to_string()).collect();
        let triads: Vec<String> = map_scale_to_type(&scale, triads, "");

        let chords_harmonic_function: Vec<Option<HarmonicFunction>> = harmonic_functions
            .iter()
            .map(|h| HarmonicFunction::from_name(h))
            .collect();

        let chord_scales = map_scale_to_type(&scale, chord_scales, " ");

        KeyScale {
            tonic: tonic.to_string(),
            grades,
            intervals,
            scale,
            triads,
            chords,
            chords_harmonic_function,
            chord_scales,
            secondary_dominants,
            secondary_dominant_supertonics,
            substitute_dominants,
            substitute_dominant_supertonics,
        }
    }
}

fn dist_in_fifths(from: &str, to: &str) -> i32 {
    let (Some(f), Some(t)) = (from.into_note(), to.into_note()) else {
        return 0;
    };

    let from_coords: (i32, _, _) = (&f.coord).into();
    let to_coords: (i32, _, _) = (&t.coord).into();

    to_coords.0 - from_coords.0
}

fn major_scale(tonic: &str) -> KeyScale {
    key_scale(
        &["I", "II", "III", "IV", "V", "VI", "VII"],
        &["", "m", "m", "", "", "m", "dim"],
        &["maj7", "m7", "m7", "maj7", "7", "m7", "m7b5"],
        &["T", "SD", "T", "SD", "D", "T", "D"],
        &[
            "major",
            "dorian",
            "phrygian",
            "lydian",
            "mixolydian",
            "minor",
            "locrian",
        ],
    )(tonic)
}

fn natural_scale(tonic: &str) -> KeyScale {
    key_scale(
        &["I", "II", "bIII", "IV", "V", "bVI", "bVII"],
        &["m", "dim", "", "m", "m", "", ""],
        &["m7", "m7b5", "maj7", "m7", "m7", "maj7", "7"],
        &["T", "SD", "T", "SD", "D", "SD", "SD"],
        &[
            "minor",
            "locrian",
            "major",
            "dorian",
            "phrygian",
            "lydian",
            "mixolydian",
        ],
    )(tonic)
}

fn harmonic_scale(tonic: &str) -> KeyScale {
    key_scale(
        &["I", "II", "bIII", "IV", "V", "bVI", "VII"],
        &["m", "dim", "aug", "m", "", "", "dim"],
        &["mMaj7", "m7b5", "+maj7", "m7", "7", "maj7", "o7"],
        &["T", "SD", "T", "SD", "D", "SD", "D"],
        &[
            "harmonic minor",
            "locrian 6",
            "major augmented",
            "dorian #4",
            "phrygian dominant",
            "lydian #9",
            "ultralocrian",
        ],
    )(tonic)
}

fn melodic_scale(tonic: &str) -> KeyScale {
    key_scale(
        &["I", "II", "bIII", "IV", "V", "VI", "VII"],
        &["m", "m", "aug", "", "", "dim", "dim"],
        &["m6", "m7", "+maj7", "7", "7", "m7b5", "m7b5"],
        &["T", "SD", "T", "SD", "D", "", ""],
        &[
            "melodic minor",
            "dorian b2",
            "lydian augmented",
            "lydian dominant",
            "mixolydian b6",
            "locrian #2",
            "altered",
        ],
    )(tonic)
}

/// Build a [`MajorKey`] from a tonic note.
///
/// Returns `None` for an invalid tonic.
///
/// ```rust
/// use tonal_rs::key;
/// let c = key::major_key("C").unwrap();
/// assert_eq!(c.parts().minor_relative, "A");
/// assert_eq!(c.parts().key_signature, "");
/// let scale = c.parts().scale.parts();
/// assert_eq!(scale.secondary_dominants[0], None);
/// assert_eq!(scale.secondary_dominants[1].as_deref(), Some("A7"));
/// assert_eq!(scale.secondary_dominant_supertonics[1].as_deref(), Some("Em7b5"));
/// assert_eq!(scale.substitute_dominants[1].as_deref(), Some("Eb7"));
/// ```
pub fn major_key(tonic: &str) -> Option<MajorKey> {
    let pc = tonic.into_note().map(|n| n.pc)?;

    let pc_str = pc.as_str();

    let key_scale = major_scale(pc_str);
    let alteration = dist_in_fifths("C", pc_str);

    let major_key = MajorKey {
        scale: key_scale,
        minor_relative: transpose(pc_str, "-3m"),
        alteration,
        key_signature: alt_to_acc(alteration),
        tonic: pc,
    };

    Some(major_key)
}

/// Build a [`MinorKey`] from a tonic note.
///
/// Carries the natural, harmonic and melodic scales. Returns `None` for an
/// invalid tonic.
///
/// ```rust
/// use tonal_rs::key;
/// let a = key::minor_key("A").unwrap();
/// assert_eq!(a.parts().major_relative, "C");
/// assert_eq!(a.parts().key_signature, "");
/// ```
pub fn minor_key(tonic: &str) -> Option<MinorKey> {
    let pc = tonic.into_note().map(|n| n.pc)?;

    let pc_str = pc.as_str();

    let major_relative = transpose(pc_str, "3m");
    let alteration = dist_in_fifths("C", pc_str) - 3;
    let key_signature = alt_to_acc(alteration);
    let natural = natural_scale(pc_str);
    let harmonic = harmonic_scale(pc_str);
    let melodic = melodic_scale(pc_str);

    let key = MinorKey {
        tonic: pc,
        major_relative,
        alteration,
        key_signature,
        natural,
        harmonic,
        melodic,
    };

    Some(key)
}

fn update_chord(chords: &mut Vec<KeyChord>, name: &str, new_role: Option<String>) {
    match chords.iter_mut().find(|chord| chord.name == name) {
        Some(kc) => {
            if let Some(role) = new_role
                && !kc.roles.contains(&role)
            {
                kc.roles.push(role);
            }
        }
        None => chords.push(KeyChord {
            name: name.to_string(),
            roles: new_role.into_iter().collect(),
        }),
    }
}

fn key_chords_of(key: &KeyScale, chords: &mut Vec<KeyChord>) {
    for (i, name) in key.chords.iter().enumerate() {
        let function = key.chords_harmonic_function[i].map(|f| f.to_string());
        update_chord(chords, name, function);
    }
    let applied: [(&[Option<String>], &str); 4] = [
        (&key.secondary_dominants, "V"),
        (&key.secondary_dominant_supertonics, "ii"),
        (&key.substitute_dominants, "subV"),
        (&key.substitute_dominant_supertonics, "subii"),
    ];
    for (names, role) in applied {
        for (i, name) in names.iter().enumerate() {
            if let Some(name) = name {
                update_chord(chords, name, Some(format!("{role}/{}", key.grades[i])));
            }
        }
    }
}

/// Get all the chords of a major key, each with its harmonic roles.
///
/// Includes diatonic chords plus secondary and substitute dominants. Returns an
/// empty vector for an invalid tonic.
pub fn major_key_chords(tonic: &str) -> Vec<KeyChord> {
    let mut chords: Vec<KeyChord> = vec![];
    if let Some(key) = major_key(tonic) {
        key_chords_of(&key.scale, &mut chords);
    }
    chords
}

/// Get all the chords of a minor key (natural, harmonic and melodic), each with
/// its harmonic roles.
///
/// Returns an empty vector for an invalid tonic.
pub fn minor_key_chords(tonic: &str) -> Vec<KeyChord> {
    let mut chords: Vec<KeyChord> = vec![];
    if let Some(key) = minor_key(tonic) {
        key_chords_of(&key.natural, &mut chords);
        key_chords_of(&key.harmonic, &mut chords);
        key_chords_of(&key.melodic, &mut chords);
    }
    chords
}

/// Conversion of a key signature into a major tonic, implemented for an
/// accidental string (`"###"`, `"bb"`, or `""` for none) and a fifths count
/// (`i32`).
pub trait IntoMajorTonic {
    /// The major tonic for this key signature.
    fn into_major_tonic(self) -> Option<String>;
}

impl IntoMajorTonic for &str {
    fn into_major_tonic(self) -> Option<String> {
        // all flats or all sharps, or none
        if self.chars().all(|c| c == 'b') || self.chars().all(|c| c == '#') {
            Some(transpose_fifths("C", acc_to_alt(self)))
        } else {
            None
        }
    }
}

impl IntoMajorTonic for i32 {
    fn into_major_tonic(self) -> Option<String> {
        Some(transpose_fifths("C", self))
    }
}

/// Get the major tonic corresponding to a key signature: a string of flats
/// or sharps (`""` is C), or a number of fifths (positive for sharps,
/// negative for flats).
///
/// Returns `None` for an invalid key signature, such as one with mixed
/// accidentals.
///
/// ```rust
/// use tonal_rs::key;
/// assert_eq!(key::major_tonic_from_key_signature("###").as_deref(), Some("A"));
/// assert_eq!(key::major_tonic_from_key_signature(-1).as_deref(), Some("F"));
/// assert_eq!(key::major_tonic_from_key_signature("").as_deref(), Some("C"));
/// assert_eq!(key::major_tonic_from_key_signature("other"), None);
/// assert_eq!(key::major_tonic_from_key_signature("b#"), None);
/// ```
pub fn major_tonic_from_key_signature<T: IntoMajorTonic>(sig: T) -> Option<String> {
    sig.into_major_tonic()
}

/// Analyse a chord in a key: every reading of what the chord does there,
/// ranked, the first being the default.
///
/// Each [`ChordReading`] has its numeral as the books write it (`"V7/ii"`,
/// `"subV7/I"`, `"ii7/V"`, `"bVIImaj7"`), the chord's plain numeral on the
/// tonic (`degree`), its [`ChordSource`], its harmonic function, the scale it
/// comes from, the numeral it leads to (`target`), whether the next chord
/// goes there (`resolution`) and a chord scale chosen by function. A valid
/// chord always has at least one reading.
///
/// The key is `"C major"`, `"A minor"` or a tonic alone (`"C"`, major). A
/// minor key has the chords of its natural, harmonic and melodic forms. A
/// slash chord is read without its bass. The readings, by source:
///
/// - [`Diatonic`](ChordSource::Diatonic): every note in a scale of the key,
///   root on a degree.
/// - [`SecondaryDominant`](ChordSource::SecondaryDominant): a dominant or
///   major triad a 5th above a degree whose chord is major or minor, not the
///   tonic (`"A7"` in C is `"V7/ii"`).
/// - [`TritoneSubstitute`](ChordSource::TritoneSubstitute): a dominant a half
///   step above one of those degrees or the tonic (`"Db7"` in C is
///   `"subV7/I"`); chord scale lydian dominant.
/// - [`RelatedTwo`](ChordSource::RelatedTwo): an m7 or m7b5 a 5th above a
///   next chord that is a secondary dominant (`"Am7"` before `"D7"` in C is
///   `"ii7/V"`).
/// - [`Borrowed`](ChordSource::Borrowed): in the parallel key (major or the
///   minor forms), or in a parallel mode when nothing else reads the chord
///   (`"Fm7"` in C is `"iv7"`).
/// - [`Backdoor`](ChordSource::Backdoor): a dominant a whole step below the
///   tonic, before the tonic.
/// - [`PassingDiminished`](ChordSource::PassingDiminished): a dim7 a half
///   step below a next chord on a degree (`"C#o7"` before `"Dm7"` is
///   `"viio7/ii"`), or between two chords a whole step apart going down
///   (`"Em7 Ebo7 Dm7"`).
/// - [`CommonToneDiminished`](ChordSource::CommonToneDiminished): a dim7 on
///   the root of the chord before or after.
/// - [`Chromatic`](ChordSource::Chromatic): when nothing else matches.
///
/// Ranking: readings the neighbours confirm first (the next chord on the
/// target, a related ii, a backdoor or diminished chord, a secondary dominant
/// after its related ii), then by source: diatonic, secondary dominant,
/// related ii, borrowed, tritone substitute, backdoor, passing diminished,
/// common-tone diminished, chromatic. The vi of a major key before the V is
/// `SD` instead of `T`.
///
/// Returns `[]` for an invalid key or chord. An invalid neighbour is ignored.
///
/// ```rust
/// use tonal_rs::key::{self, AnalyzeChordOptions, ChordSource};
/// let next = |chord: &str| AnalyzeChordOptions { next: Some(chord.into()), ..Default::default() };
/// assert_eq!(key::analyze_chord("C major", "A7", next("Dm7"))[0].numeral, "V7/ii");
/// let sources: Vec<ChordSource> = key::analyze_chord("C major", "Bb7", next("C"))
///     .into_iter()
///     .map(|r| r.source)
///     .collect();
/// assert_eq!(
///     sources,
///     [ChordSource::Backdoor, ChordSource::Borrowed, ChordSource::TritoneSubstitute]
/// );
/// // the related ii of the D7 after it, then its diatonic reading
/// let am7 = key::analyze_chord("C major", "Am7", next("D7"));
/// assert_eq!(am7[0].numeral, "ii7/V");
/// assert_eq!(am7[0].source, ChordSource::RelatedTwo);
/// assert_eq!(am7[0].target.as_deref(), Some("V"));
/// assert_eq!(am7[1].numeral, "vi7");
/// assert_eq!(am7[1].source, ChordSource::Diatonic);
/// // a minor chord has a lowercase numeral and its type without the "m"
/// let numeral = |key_name: &str, chord: &str| {
///     key::analyze_chord(key_name, chord, Default::default()).remove(0).numeral
/// };
/// assert_eq!(numeral("C major", "Dm7"), "ii7");
/// assert_eq!(numeral("C major", "Fm7"), "iv7");
/// assert_eq!(numeral("A minor", "Bm7b5"), "ii7b5");
/// assert_eq!(numeral("A minor", "AmMaj7"), "iMaj7");
/// assert_eq!(key::analyze_chord("A minor", "E7", Default::default())[0].scale.as_deref(), Some("A harmonic minor"));
/// ```
pub fn analyze_chord(key: &str, chord: &str, options: AnalyzeChordOptions) -> Vec<ChordReading> {
    analyze::key_forms(key).map_or(vec![], |forms| analyze::analyze(&forms, chord, &options))
}

/// Get the chords a key borrows from its parallel scales (modal
/// interchange), as Pease lists them, with their numeral, the scale they
/// come from and the numerals of the key's chords they replace.
///
/// In a major key (C):
///
/// - from C minor: `Dm7b5` (ii7b5) for ii7; `Ebmaj7` (bIIImaj7) for IV or
///   V7; `Fm7` and `Fm6` (iv7, iv6) for IV; `Gm7` (v7) for V7; `Abmaj7`
///   (bVImaj7) and `Bb7` (bVII7) for iv;
/// - from C phrygian: `Dbmaj7` (bIImaj7) for iv;
/// - from C mixolydian: `Bbmaj7` (bVIImaj7) for IV;
/// - from C lydian: `Cmaj7#11` (Imaj7#11), a tonic alias.
///
/// In a minor key, from the parallel major (Jazzology, and Pease's Ionian
/// into Dorian): Imaj7 for i (the Picardy 3rd, the most common), ii7 for
/// ii7b5, and IVmaj7 for IV7.
///
/// The key is `"C major"` (or `"C"`) or `"A minor"`. Returns `[]` for an
/// invalid key.
///
/// ```rust
/// use tonal_rs::key;
/// let chords: Vec<String> = key::borrowed_chords("C major").into_iter().map(|b| b.chord).collect();
/// assert_eq!(
///     chords,
///     ["Dm7b5", "Ebmaj7", "Fm7", "Fm6", "Gm7", "Abmaj7", "Bb7", "Dbmaj7", "Bbmaj7", "Cmaj7#11"]
/// );
/// let numerals: Vec<String> =
///     key::borrowed_chords("C major").into_iter().map(|b| b.numeral).collect();
/// assert_eq!(numerals[..5], ["ii7b5", "bIIImaj7", "iv7", "iv6", "v7"]);
/// let minor: Vec<String> = key::borrowed_chords("A minor").into_iter().map(|b| b.chord).collect();
/// assert_eq!(minor, ["Amaj7", "Bm7", "Dmaj7"]);
/// assert_eq!(key::borrowed_chords("A minor")[1].numeral, "ii7");
/// assert!(key::borrowed_chords("C dorian").is_empty());
/// ```
pub fn borrowed_chords(key: &str) -> Vec<BorrowedChord> {
    substitutes::borrowed_chords_of(key)
}

/// Get the substitutes of a chord in a key: [`chord::substitutes`], then the
/// key's own, each with its [`KeySubstituteKind`]:
///
/// - [`Diatonic`](KeySubstituteKind::Diatonic): the key's chords with the
///   same harmonic function (`chords_harmonic_function`), triads for a triad
///   and 7th chords otherwise: `Em7` and `Am7` for `Cmaj7` in C, `Dm7` for
///   `Fmaj7`, `Bm7b5` for `G7`. Only for a chord of the key: its root a
///   degree and its notes in the scale (the natural minor's, in a minor key);
/// - [`Borrowed`](KeySubstituteKind::Borrowed): the chords of
///   [`borrowed_chords`] that replace the chord's numeral (by root, 3rd, and
///   a dominant for `V7`).
///
/// The related ii of a dominant is an m7b5 when its target (a 4th up) is a
/// minor chord of the key, unless `supertonic` says otherwise: `Bm7b5` for
/// `E7` in C. `kinds` keeps only those kinds. Returns `[]` for an invalid key or a
/// chord without root.
///
/// [`chord::substitutes`]: crate::chord::substitutes
///
/// ```rust
/// use tonal_rs::chord::SubstituteKind;
/// use tonal_rs::key::{self, KeySubstitutesOptions};
/// let fmaj7: Vec<String> = key::substitutes("C major", "Fmaj7", Default::default())
///     .into_iter()
///     .map(|s| format!("{}: {}", s.kind, s.chords.join(" ")))
///     .collect();
/// assert_eq!(fmaj7, [
///     "contained: Am",
///     "diatonic: Dm7",
///     "borrowed: Ebmaj7",
///     "borrowed: Fm7",
///     "borrowed: Fm6",
///     "borrowed: Bbmaj7",
/// ]);
/// let options = KeySubstitutesOptions {
///     kinds: Some(vec![SubstituteKind::RelatedTwo.into()]),
///     ..Default::default()
/// };
/// assert_eq!(key::substitutes("C major", "E7", options)[0].chords, ["Bm7b5", "E7"]);
/// ```
pub fn substitutes(key: &str, chord: &str, options: KeySubstitutesOptions) -> Vec<KeySubstitute> {
    substitutes::key_substitutes(key, chord, options)
}

/// Get the chords two keys share (pivot chords, to modulate from one to the
/// other), with the numeral of each in both keys (as [`analyze_chord`]
/// writes it).
///
/// Triads by default, 7th chords with `sevenths`. A minor key has the chords
/// of its natural, harmonic and melodic forms. Chords match by root and type,
/// whatever their spelling, and are spelled as in the second key, in the
/// order of the first key's chords.
///
/// With `chromatic`, then the chords of one key that have a functional
/// reading in the other: the first reading of [`analyze_chord`] that isn't
/// [`Chromatic`](ChordSource::Chromatic) or borrowed from a mode (borrowed
/// from the parallel major or minor counts). `D7` is `V7/V` in C and `V7` in
/// G. The chords of the first key come first, then the second's.
/// `from_source` and `to_source` say where each reading comes from.
///
/// The keys are `"C major"` (or `"C"`) or `"A minor"`. Returns `[]` for an
/// invalid key.
///
/// ```rust
/// use tonal_rs::key::{self, PivotChordsOptions};
/// let show = |options: PivotChordsOptions| -> Vec<String> {
///     key::pivot_chords("C major", "G major", options)
///         .into_iter()
///         .map(|p| format!("{}: {} {}", p.chord, p.from, p.to))
///         .collect()
/// };
/// assert_eq!(show(Default::default()), ["C: I IV", "Em: iii vi", "G: V I", "Am: vi ii"]);
/// let chromatic = PivotChordsOptions { chromatic: true, ..Default::default() };
/// assert_eq!(show(chromatic)[6], "D: V/V V");
/// ```
pub fn pivot_chords(from: &str, to: &str, options: PivotChordsOptions) -> Vec<PivotChord> {
    pivot::pivot_chords_of(from, to, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(|s| s.as_str()).collect()
    }

    fn opt_strs(v: &[Option<String>]) -> Vec<Option<&str>> {
        v.iter().map(|s| s.as_deref()).collect()
    }

    #[test]
    fn test_from_alter() {
        assert_eq!(major_tonic_from_key_signature("###"), Some("A".to_string()));
        assert_eq!(major_tonic_from_key_signature(3), Some("A".to_string()));
        assert_eq!(major_tonic_from_key_signature("b"), Some("F".to_string()));
        assert_eq!(major_tonic_from_key_signature("bb"), Some("Bb".to_string()));
        assert_eq!(major_tonic_from_key_signature("other"), None);
        assert_eq!(major_tonic_from_key_signature(""), Some("C".to_string()));
        assert_eq!(major_tonic_from_key_signature(0), Some("C".to_string()));
    }

    #[test]
    fn test_key_signature_must_be_all_flats_or_all_sharps() {
        for valid in ["", "b", "bbb", "#", "####"] {
            assert!(major_tonic_from_key_signature(valid).is_some(), "{valid}");
        }
        for invalid in [
            "b#", "#b", "#b#", "b3", "3b", "#x", " #", "#\n", "x", "F#", "Bb", "bb#", "bx", "x#",
        ] {
            assert_eq!(major_tonic_from_key_signature(invalid), None, "{invalid:?}");
        }
    }

    #[test]
    fn test_key_signature_reads_back_major_key_signature() {
        let tonics = [
            "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
        ];
        let read: Vec<String> = tonics
            .iter()
            .map(|t| {
                let sig = major_key(t).unwrap().key_signature;
                major_tonic_from_key_signature(sig.as_str()).unwrap()
            })
            .collect();
        assert_eq!(read, tonics);
    }

    #[test]
    fn test_major_key_signature() {
        let signatures: Vec<String> = "C D E F G A B"
            .split(' ')
            .map(|t| major_key(t).unwrap().key_signature)
            .collect();
        assert_eq!(signatures.join(" "), " ## #### b # ### #####");
    }

    #[test]
    fn test_minor_key_signature() {
        let signatures: Vec<String> = "C D E F G A B"
            .split(' ')
            .map(|t| minor_key(t).unwrap().key_signature)
            .collect();
        assert_eq!(signatures.join(" "), "bbb b # bbbb bb  ##");
    }

    #[test]
    fn test_natural_scale_names() {
        let natural = minor_key("C").unwrap().natural;
        assert_eq!(
            strs(&natural.chord_scales),
            [
                "C minor",
                "D locrian",
                "Eb major",
                "F dorian",
                "G phrygian",
                "Ab lydian",
                "Bb mixolydian",
            ]
        );
    }

    #[test]
    fn test_harmonic_scale_names() {
        let harmonic = minor_key("C").unwrap().harmonic;
        assert_eq!(
            strs(&harmonic.chord_scales),
            [
                "C harmonic minor",
                "D locrian 6",
                "Eb major augmented",
                "F dorian #4",
                "G phrygian dominant",
                "Ab lydian #9",
                "B ultralocrian",
            ]
        );
    }

    #[test]
    fn test_melodic_scale_names() {
        let melodic = minor_key("C").unwrap().melodic;
        assert_eq!(
            strs(&melodic.chord_scales),
            [
                "C melodic minor",
                "D dorian b2",
                "Eb lydian augmented",
                "F lydian dominant",
                "G mixolydian b6",
                "A locrian #2",
                "B altered",
            ]
        );
    }

    #[test]
    fn test_secondary_dominants() {
        let major = major_key("C").unwrap();
        assert_eq!(
            opt_strs(&major.scale.secondary_dominants),
            list("- A7 B7 C7 D7 E7 -")
        );
    }

    #[test]
    fn test_minor_key_chords_stack_thirds() {
        // but the melodic tonic is m6
        for letter in ["C", "D", "E", "F", "G", "A", "B"] {
            for acc in ["b", "", "#"] {
                let tonic = format!("{letter}{acc}");
                let key = minor_key(&tonic).unwrap();
                for (form, scale) in [(0, &key.natural), (1, &key.harmonic), (2, &key.melodic)] {
                    for (i, name) in scale.chords.iter().enumerate() {
                        if form == 2 && i == 0 {
                            assert_eq!(*name, format!("{tonic}m6"));
                            continue;
                        }
                        let stacked: Vec<&str> = [0, 2, 4, 6]
                            .iter()
                            .map(|step| scale.scale[(i + step) % 7].as_str())
                            .collect();
                        let notes = crate::chord::get(name.as_str()).unwrap().notes;
                        assert_eq!(notes, stacked, "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_octaves_are_discarded() {
        assert_eq!(
            major_key("b4").unwrap().scale.scale.join(" "),
            "B C# D# E F# G# A#"
        );
        assert_eq!(
            major_key("g4").unwrap().scale.chords.join(" "),
            "Gmaj7 Am7 Bm7 Cmaj7 D7 Em7 F#m7b5"
        );
        assert_eq!(
            minor_key("C4").unwrap().melodic.scale.join(" "),
            "C D Eb F G A B"
        );
        assert_eq!(
            minor_key("C4").unwrap().melodic.chords.join(" "),
            "Cm6 Dm7 Eb+maj7 F7 G7 Am7b5 Bm7b5"
        );
    }

    #[test]
    fn test_valid_chord_names() {
        let major = major_key("C").unwrap();
        let minor = minor_key("C").unwrap();

        let mut groups: Vec<Vec<&str>> = vec![];
        for scale in [
            &major.scale,
            &minor.natural,
            &minor.harmonic,
            &minor.melodic,
        ] {
            groups.push(strs(&scale.chords));
            for group in [
                &scale.secondary_dominants,
                &scale.secondary_dominant_supertonics,
                &scale.substitute_dominants,
                &scale.substitute_dominant_supertonics,
            ] {
                groups.push(group.iter().flatten().map(|n| n.as_str()).collect());
            }
        }

        for group in groups {
            for name in group {
                let parsed = crate::chord::get(name);
                assert!(
                    parsed.is_some_and(|c| !c.name.is_empty()),
                    "invalid chord: {name}"
                );
            }
        }
    }

    #[test]
    fn test_c_major() {
        let key = major_key("C").unwrap();
        let p = key.parts();

        assert_eq!(p.tonic, "C");
        assert_eq!(p.alteration, 0);
        assert_eq!(p.key_signature, "");
        assert_eq!(p.minor_relative, "A");

        let s = p.scale.parts();
        assert_eq!(s.grades.join(" "), "I II III IV V VI VII");
        assert_eq!(s.intervals.join(" "), "1P 2M 3M 4P 5P 6M 7M");
        assert_eq!(s.scale.join(" "), "C D E F G A B");
        assert_eq!(s.triads.join(" "), "C Dm Em F G Am Bdim");
        assert_eq!(s.chords.join(" "), "Cmaj7 Dm7 Em7 Fmaj7 G7 Am7 Bm7b5");
        assert_eq!(
            s.chords_harmonic_function,
            [
                HarmonicFunction::T,
                HarmonicFunction::SD,
                HarmonicFunction::T,
                HarmonicFunction::SD,
                HarmonicFunction::D,
                HarmonicFunction::T,
                HarmonicFunction::D
            ]
            .map(Some)
        );
        assert_eq!(
            strs(s.chord_scales),
            [
                "C major",
                "D dorian",
                "E phrygian",
                "F lydian",
                "G mixolydian",
                "A minor",
                "B locrian",
            ]
        );
    }

    // Split a space separated list, "-" standing for an empty string
    fn list(s: &str) -> Vec<Option<&str>> {
        s.split(' ')
            .map(|x| if x == "-" { None } else { Some(x) })
            .collect()
    }

    #[test]
    fn test_secondary_dominant_supertonics() {
        // m7b5 before a minor target, m7 before a major one
        let major = major_key("C").unwrap().scale;
        let MinorKey {
            natural,
            harmonic,
            melodic,
            ..
        } = minor_key("C").unwrap();
        // A7 → Dm, B7 → Em, C7 → F, D7 → G, E7 → Am
        assert_eq!(
            opt_strs(&major.secondary_dominant_supertonics),
            list("- Em7b5 F#m7b5 Gm7 Am7 Bm7b5 -")
        );
        // G7 → Cm, C7 → Fm, D7 → Gm, Eb7 → Ab, F7 → Bb
        assert_eq!(
            opt_strs(&natural.secondary_dominant_supertonics),
            list("Dm7b5 - - Gm7b5 Am7b5 Bbm7 Cm7")
        );
        // C7 → Fm, D7 → G, Eb7 → Ab
        assert_eq!(
            opt_strs(&harmonic.secondary_dominant_supertonics),
            list("- - - Gm7b5 Am7 Bbm7 -")
        );
        // A7 → Dm, C7 → F, D7 → G
        assert_eq!(
            opt_strs(&melodic.secondary_dominant_supertonics),
            list("- Em7b5 - Gm7 Am7 - -")
        );
    }

    #[test]
    fn test_substitute_dominant_supertonics() {
        // always m7
        let major = major_key("C").unwrap().scale;
        let MinorKey {
            natural,
            harmonic,
            melodic,
            ..
        } = minor_key("C").unwrap();
        // Eb7 → Dm, F7 → Em, Gb7 → F, Ab7 → G, Bb7 → Am
        assert_eq!(
            opt_strs(&major.substitute_dominant_supertonics),
            list("- Bbm7 Cm7 Dbm7 Ebm7 Fm7 -")
        );
        assert_eq!(
            opt_strs(&natural.substitute_dominant_supertonics),
            list("Abm7 - - Dbm7 Ebm7 Em7 F#m7")
        );
        assert_eq!(
            opt_strs(&harmonic.substitute_dominant_supertonics),
            list("- - - Dbm7 Ebm7 Em7 -")
        );
        assert_eq!(
            opt_strs(&melodic.substitute_dominant_supertonics),
            list("- Bbm7 - Dbm7 Ebm7 - -")
        );
    }

    #[test]
    fn test_c_major_chords() {
        let chords = major_key_chords("C");
        let roles = |name: &str| {
            let chord = chords.iter().find(|c| c.name == name).unwrap();
            chord.roles.clone()
        };
        assert_eq!(roles("Em7"), ["T"]);
        assert_eq!(roles("Am7"), ["T", "ii/V"]);
        assert_eq!(roles("Em7b5"), ["ii/II"]);
        let all: Vec<String> = chords
            .iter()
            .map(|c| format!("{}:{}", c.name, c.roles.join(",")))
            .collect();
        assert_eq!(
            all,
            [
                "Cmaj7:T",
                "Dm7:SD",
                "Em7:T",
                "Fmaj7:SD",
                "G7:D",
                "Am7:T,ii/V",
                "Bm7b5:D,ii/VI",
                "A7:V/II",
                "B7:V/III",
                "C7:V/IV",
                "D7:V/V",
                "E7:V/VI",
                "Em7b5:ii/II",
                "F#m7b5:ii/III",
                "Gm7:ii/IV",
                "Eb7:subV/II",
                "F7:subV/III",
                "Gb7:subV/IV",
                "Ab7:subV/V",
                "Bb7:subV/VI",
                "Bbm7:subii/II",
                "Cm7:subii/III",
                "Dbm7:subii/IV",
                "Ebm7:subii/V",
                "Fm7:subii/VI",
            ]
        );
    }

    #[test]
    fn test_major_keys() {
        let a = major_key("A").unwrap();
        assert_eq!(a.tonic, "A");
        assert_eq!(a.alteration, 3);
        assert_eq!(a.key_signature, "###");
        assert_eq!(a.minor_relative, "F#");

        let bb = major_key("Bb").unwrap();
        assert_eq!(bb.tonic, "Bb");
        assert_eq!(bb.alteration, -2);
        assert_eq!(bb.key_signature, "bb");
        assert_eq!(bb.minor_relative, "G");

        let e = major_key("E").unwrap();
        assert_eq!(e.tonic, "E");
        assert_eq!(e.alteration, 4);
        assert_eq!(e.key_signature, "####");
        assert_eq!(e.minor_relative, "C#");
    }

    #[test]
    fn test_empty_major_key() {
        assert!(major_key("").is_none());
    }

    #[test]
    fn test_minor_key() {
        let c = minor_key("C").unwrap();
        assert_eq!(c.tonic, "C");
        assert_eq!(c.alteration, -3);
        assert_eq!(c.key_signature, "bbb");
        assert_eq!(c.major_relative, "Eb");

        let bb = minor_key("Bb").unwrap();
        assert_eq!(bb.tonic, "Bb");
        assert_eq!(bb.alteration, -5);
        assert_eq!(bb.key_signature, "bbbbb");
        assert_eq!(bb.major_relative, "Db");

        let b = minor_key("B").unwrap();
        assert_eq!(b.tonic, "B");
        assert_eq!(b.alteration, 2);
        assert_eq!(b.key_signature, "##");
        assert_eq!(b.major_relative, "D");
    }

    #[test]
    fn test_empty_minor_key() {
        assert!(minor_key("nothing").is_none());
    }

    // Every key from 7 flats to 7 sharps, major and the three minor scales,
    // each with its name
    fn all_key_scales() -> Vec<(String, KeyScale)> {
        (-7..=7)
            .flat_map(|sig| {
                let major = major_key(&major_tonic_from_key_signature(sig).unwrap()).unwrap();
                let minor = minor_key(&major.minor_relative).unwrap();
                [
                    (format!("{} major", major.tonic), major.scale),
                    (format!("{} minor", minor.tonic), minor.natural),
                    (format!("{} harmonic minor", minor.tonic), minor.harmonic),
                    (format!("{} melodic minor", minor.tonic), minor.melodic),
                ]
            })
            .collect()
    }

    #[test]
    fn test_substitute_dominants_are_spelled_with_fewer_accidentals() {
        // as chord::tritone_substitute: B7, not Cb7, for F7
        let eb = major_key("Eb").unwrap().scale;
        assert_eq!(
            opt_strs(&eb.substitute_dominants),
            list("- Gb7 Ab7 A7 B7 Db7 -")
        );
        assert_eq!(
            opt_strs(&eb.substitute_dominant_supertonics),
            list("- Dbm7 Ebm7 Em7 F#m7 Abm7 -")
        );
        let gb = major_key("Gb").unwrap().scale;
        assert_eq!(
            opt_strs(&gb.substitute_dominants),
            list("- A7 B7 C7 D7 E7 -")
        );
        let c = minor_key("C").unwrap().natural;
        assert_eq!(
            opt_strs(&c.substitute_dominants),
            list("Db7 - - Gb7 Ab7 A7 B7")
        );
        let is_awkward = |name: &str| {
            let mut chars = name.chars();
            let letter = chars.next();
            let acc: String = chars.take(2).collect();
            letter.is_some_and(|l| ('A'..='G').contains(&l))
                && (acc == "bb"
                    || acc == "##"
                    || ["Cb", "Fb", "E#", "B#"].iter().any(|p| name.starts_with(p)))
        };
        let awkward: Vec<String> = all_key_scales()
            .into_iter()
            .flat_map(|(_, s)| {
                s.substitute_dominants
                    .into_iter()
                    .chain(s.substitute_dominant_supertonics)
                    .flatten()
            })
            .filter(|name| is_awkward(name))
            .collect();
        assert!(awkward.is_empty(), "{awkward:?}");
    }

    #[test]
    fn test_every_chord_scale_has_only_the_notes_of_its_key() {
        // compared as pitch classes: some scales are spelled their own way
        // (G altered is G Ab A# B C# Eb F, the key has Bb Cb Db)
        let chromas = |notes: &[String]| -> Vec<i32> {
            let mut c: Vec<i32> = notes
                .iter()
                .map(|n| crate::note::chroma(n.as_str()).unwrap())
                .collect();
            c.sort_unstable();
            c
        };
        for (_, scale) in all_key_scales() {
            for (i, name) in scale.chord_scales.iter().enumerate() {
                let notes = crate::scale::get(name.as_str()).unwrap().notes;
                assert_eq!(chromas(&notes), chromas(&scale.scale), "{name}");
                assert_eq!(notes[0], scale.scale[i], "{name}");
            }
        }
    }

    #[test]
    fn test_chord_scale_in_a_key_agrees_with_the_key_chord_scales() {
        use crate::chord::{ChordScaleOptions, chord_scale};
        let mut keys = vec![];
        for tonic in ["C", "F", "Bb", "Db", "E", "F#"] {
            let major = major_key(tonic).unwrap();
            let minor = minor_key(&major.minor_relative).unwrap();
            keys.extend([
                (format!("{tonic} major"), major.scale),
                (format!("{} minor", minor.tonic), minor.natural),
                (format!("{} harmonic minor", minor.tonic), minor.harmonic),
                (format!("{} melodic minor", minor.tonic), minor.melodic),
            ]);
        }
        for (key, scale) in keys {
            let in_key = || ChordScaleOptions {
                key: Some(key.clone()),
                ..Default::default()
            };
            for i in 0..7 {
                let expected = crate::scale::get(scale.chord_scales[i].as_str())
                    .unwrap()
                    .name;
                let seventh = &scale.chords[i];
                assert_eq!(
                    chord_scale(seventh, in_key()),
                    expected,
                    "{seventh} in {key}"
                );
                let triad = &scale.triads[i];
                assert_eq!(chord_scale(triad, in_key()), expected, "{triad} in {key}");
            }
        }
    }

    #[test]
    fn test_per_degree_arrays_are_the_chord_substitutes() {
        use crate::chord::{SubstituteKind, SubstitutesOptions, SupertonicQuality};
        use crate::chord_type::ChordQuality;
        // The V7 a chord resolves to by the substitutes catalogue
        let dominant_of = |chord: &str| {
            let options = SubstitutesOptions {
                next: Some(chord.into()),
                kinds: Some(vec![SubstituteKind::SecondaryDominant]),
                ..Default::default()
            };
            crate::chord::substitutes("C", options)
                .first()
                .map_or("G7".to_string(), |s| s.chords[1].clone())
        };
        // The related ii of a dominant by the substitutes catalogue
        let related_two = |dominant: &str, minor: bool| {
            let options = SubstitutesOptions {
                kinds: Some(vec![SubstituteKind::RelatedTwo]),
                supertonic: if minor {
                    SupertonicQuality::HalfDiminished
                } else {
                    SupertonicQuality::Minor7
                },
                ..Default::default()
            };
            crate::chord::substitutes(dominant, options)
                .first()
                .map_or(String::new(), |s| s.chords[0].clone())
        };
        let tonics = [
            "C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb",
        ];
        for tonic in tonics {
            let major = major_key(tonic).unwrap();
            let minor = minor_key(tonic).unwrap();
            for scale in [
                &major.scale,
                &minor.natural,
                &minor.harmonic,
                &minor.melodic,
            ] {
                for (i, chord) in scale.chords.iter().enumerate() {
                    let Some(dominant) = &scale.secondary_dominants[i] else {
                        continue;
                    };
                    assert_eq!(dominant_of(chord), *dominant, "{chord} in {tonic}");
                    let sub = scale.substitute_dominants[i].as_ref().unwrap();
                    assert_eq!(tritone_substitute(dominant), *sub, "{chord} in {tonic}");
                    let minor = crate::chord::get(chord.as_str())
                        .is_some_and(|c| c.quality == ChordQuality::Minor);
                    assert_eq!(
                        related_two(dominant, minor),
                        *scale.secondary_dominant_supertonics[i].as_ref().unwrap(),
                        "{chord} in {tonic}"
                    );
                    assert_eq!(
                        related_two(sub, false),
                        *scale.substitute_dominant_supertonics[i].as_ref().unwrap(),
                        "{chord} in {tonic}"
                    );
                }
            }
        }
    }
}
