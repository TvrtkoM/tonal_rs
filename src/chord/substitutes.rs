//! Chord substitutes: the chords that can take a chord's place, and the chords
//! that contain a note.

use std::cmp::Reverse;
use std::sync::LazyLock;

use super::degrees::degree_to_interval;
use super::tensions::tensions_of;
use super::{Chord, formula, get, get_chord, transpose};
use crate::chord_type::get as get_chord_type;
use crate::pitch_distance::transpose as transpose_note;
use crate::pitch_note::note;

/// The kind of a [`Substitute`], as returned by [`substitutes`].
///
/// Its `Display` prints tonal's name: `"tritone substitute"`, `"backdoor"`,
/// `"contained"`, `"related ii"`, `"secondary dominant"`,
/// `"substitute dominant"` and `"passing diminished"`.
///
/// ```rust
/// use tonal_rs::chord::SubstituteKind;
/// assert_eq!(SubstituteKind::RelatedTwo.to_string(), "related ii");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubstituteKind {
    /// The same dominant a tritone away: `Db7` for `G7`.
    TritoneSubstitute,
    /// The 7 chord a whole step below the dominant's target: `Bb7` for `G7`.
    Backdoor,
    /// A chord built on another tone of the chord with only its notes: `Em`
    /// for `Cmaj7`.
    Contained,
    /// The ii chord before a dominant: `Dm7 G7` for `G7`.
    RelatedTwo,
    /// The chord, then the dominant of the next chord: `C A7` before `Dm7`.
    SecondaryDominant,
    /// The chord, then the tritone substitute of the next chord's dominant:
    /// `C Eb7` before `Dm7`.
    SubstituteDominant,
    /// The chord, then the dim7 a half step below the next chord: `C C#dim7`
    /// before `Dm7`.
    PassingDiminished,
}

impl std::fmt::Display for SubstituteKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SubstituteKind::TritoneSubstitute => "tritone substitute",
            SubstituteKind::Backdoor => "backdoor",
            SubstituteKind::Contained => "contained",
            SubstituteKind::RelatedTwo => "related ii",
            SubstituteKind::SecondaryDominant => "secondary dominant",
            SubstituteKind::SubstituteDominant => "substitute dominant",
            SubstituteKind::PassingDiminished => "passing diminished",
        })
    }
}

/// A substitute: the chords that take a chord's place, and its kind.
///
/// ```rust
/// use tonal_rs::chord::{self, Substitute, SubstituteKind};
/// assert_eq!(
///     chord::substitutes("G7", Default::default())[0],
///     Substitute { chords: vec!["Db7".into()], kind: SubstituteKind::TritoneSubstitute }
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Substitute {
    /// One chord, or two when the substitute adds a chord: `["Dm7", "G7"]`.
    pub chords: Vec<String>,
    /// The kind of substitute.
    pub kind: SubstituteKind,
}

/// Options of [`substitutes`].
///
/// ```rust
/// use tonal_rs::chord::{self, SubstituteKind, SubstitutesOptions, SupertonicQuality};
/// let options = SubstitutesOptions {
///     kinds: Some(vec![SubstituteKind::RelatedTwo]),
///     supertonic: SupertonicQuality::HalfDiminished,
///     ..Default::default()
/// };
/// assert_eq!(chord::substitutes("G7", options)[0].chords, ["Dm7b5", "G7"]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct SubstitutesOptions {
    /// The chord after, like `"Dm7"`: adds the approach chords to it.
    pub next: Option<String>,
    /// Only these kinds, like `Some(vec![SubstituteKind::TritoneSubstitute])`.
    /// `None` (the default) means every kind; `Some(vec![])` means none.
    pub kinds: Option<Vec<SubstituteKind>>,
    /// The quality of the related ii. Default [`SupertonicQuality::Auto`].
    pub supertonic: SupertonicQuality,
}

/// The quality of the related ii of a dominant, in [`SubstitutesOptions`].
///
/// ```rust
/// use tonal_rs::chord::SupertonicQuality;
/// assert_eq!(SupertonicQuality::default(), SupertonicQuality::Auto);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SupertonicQuality {
    /// An m7b5 on a b9 dominant, an m7 otherwise. A key also makes it an
    /// m7b5 when the dominant's target (a 4th up) is a minor chord of the
    /// key.
    #[default]
    Auto,
    /// Always an m7, for a major target.
    Minor7,
    /// Always an m7b5, for a minor target.
    HalfDiminished,
}

/// A chord of [`containing`]: the chord and the note's degree in it.
///
/// ```rust
/// use tonal_rs::chord::{self, ContainingChord};
/// assert_eq!(
///     chord::containing("C", &[])[1],
///     ContainingChord { chord: "Abmaj7".into(), degree: "3".into() }
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainingChord {
    /// The chord symbol, like `"Abmaj7"`.
    pub chord: String,
    /// The note's degree in the chord, like `"3"`.
    pub degree: String,
}

// The types `contained` looks for: their symbol after the root, and intervals
static CONTAINED_TYPES: LazyLock<Vec<(&'static str, Vec<String>)>> = LazyLock::new(|| {
    [
        "M", "m", "dim", "aug", "maj7", "7", "m7", "m7b5", "dim7", "mMaj7", "6", "m6",
    ]
    .into_iter()
    .map(|name| {
        let symbol = if name == "M" { "" } else { name };
        let intervals = get_chord_type(name).map_or(vec![], |t| t.intervals.clone());
        (symbol, intervals)
    })
    .collect()
});

fn accidentals(pc: &str) -> usize {
    pc.chars().count().saturating_sub(1)
}

fn pitch_class(name: &str) -> String {
    note(name).map_or(String::new(), |n| n.pc)
}

// A chord with a root (a tonic)
fn rooted(chord_name: &str) -> Option<Chord> {
    get(chord_name).filter(|c| !c.tonic.is_empty())
}

fn has(chord_name: &str, degrees: &[&str]) -> bool {
    let f = formula(chord_name);
    degrees.iter().all(|d| f.iter().any(|x| x == d))
}

// A major 3rd and a minor 7th
fn is_dominant(chord_name: &str) -> bool {
    has(chord_name, &["3", "b7"])
}

// A perfect 5th: a chord that can be tonicised
fn is_target(chord_name: &str) -> bool {
    has(chord_name, &["5"])
}

// A 7 chord on a root, keeping it as written (no octave)
fn seventh(root: &str) -> String {
    format!("{}7", pitch_class(root))
}

/// Get the tritone substitute of a dominant chord: the same type a tritone
/// away, which keeps its 3rd and 7th (swapped) and resolves down a half step.
///
/// The root is spelled as a diminished 5th or an augmented 4th above,
/// whichever has fewer accidentals (the diminished 5th on a tie). The
/// substitute of the substitute is the chord, spelled as given when its root
/// is natural (`F#7` gives `C7`, which gives `Gb7`). A slash bass moves with
/// the root.
///
/// Returns `""` if the chord isn't a dominant (a major 3rd and a minor 7th) or
/// has no root.
///
/// ```rust
/// use tonal_rs::chord;
/// assert_eq!(chord::tritone_substitute("G7"), "Db7");
/// assert_eq!(chord::tritone_substitute("Db7"), "G7");
/// assert_eq!(chord::tritone_substitute("F#7"), "C7");
/// assert_eq!(chord::tritone_substitute("G7b9"), "Db7b9");
/// assert_eq!(chord::tritone_substitute("Gm7"), "");
/// ```
pub fn tritone_substitute(chord: &str) -> String {
    let Some(c) = rooted(chord) else {
        return String::new();
    };
    if !is_dominant(chord) {
        return String::new();
    }
    let flat = transpose_note(c.tonic.as_str(), "5d");
    let sharp = transpose_note(c.tonic.as_str(), "4A");
    let ivl = if accidentals(&sharp) < accidentals(&flat) {
        "4A"
    } else {
        "5d"
    };
    transpose(chord, ivl)
}

/// The secondary dominant of a chord: the 7 chord a perfect 5th above its
/// root, which resolves to it ("V7 of" the chord).
///
/// Returns `""` if the chord has no root or no perfect 5th (diminished and
/// augmented chords aren't tonicised).
pub(crate) fn secondary_dominant(chord: &str) -> String {
    match rooted(chord) {
        Some(c) if is_target(chord) => seventh(&transpose_note(c.tonic.as_str(), "5P")),
        _ => String::new(),
    }
}

/// The related ii of a dominant chord: the m7 a perfect 5th above its root,
/// which goes before it (`Dm7` before `G7`). It's an m7b5 with
/// [`HalfDiminished`](SupertonicQuality::HalfDiminished), for a dominant that
/// resolves to a minor chord; with [`Auto`](SupertonicQuality::Auto), it's an
/// m7b5 when the dominant has a b9.
///
/// Returns `""` if the chord isn't a dominant (a major 3rd and a minor 7th) or
/// has no root.
pub(crate) fn related_two(chord: &str, supertonic: SupertonicQuality) -> String {
    let Some(c) = rooted(chord) else {
        return String::new();
    };
    if !is_dominant(chord) {
        return String::new();
    }
    let minor = match supertonic {
        SupertonicQuality::Auto => has(chord, &["b9"]),
        SupertonicQuality::Minor7 => false,
        SupertonicQuality::HalfDiminished => true,
    };
    let root = pitch_class(&transpose_note(c.tonic.as_str(), "5P"));
    format!("{root}{}", if minor { "m7b5" } else { "m7" })
}

/// The backdoor dominant of a chord: the 7 chord a whole step below its root,
/// which resolves up to it (`Bb7` to `C`, often after `Fm7`).
///
/// Returns `""` if the chord has no root or no perfect 5th.
pub(crate) fn backdoor(chord: &str) -> String {
    match rooted(chord) {
        Some(c) if is_target(chord) => seventh(&transpose_note(c.tonic.as_str(), "-2M")),
        _ => String::new(),
    }
}

/// The passing diminished chord between two chords whose roots are a whole
/// step apart, going up: the dim7 a half step below the second chord (its
/// rootless V7b9), as in I-#I°7-ii, ii-#II°7-iii, IV-#IV°7-V or V-#V°7-vi.
///
/// Returns `""` if the second root isn't a major 2nd above the first, as
/// spelled, or a chord has no root.
pub(crate) fn passing_diminished(from: &str, to: &str) -> String {
    let (Some(a), Some(b)) = (rooted(from), rooted(to)) else {
        return String::new();
    };
    let step = transpose_note(a.tonic.as_str(), "2M");
    if pitch_class(&step) != pitch_class(&b.tonic) {
        return String::new();
    }
    format!(
        "{}dim7",
        pitch_class(&transpose_note(b.tonic.as_str(), "-2m"))
    )
}

// A candidate of `contained`: its root and symbol, and its notes
struct Fit {
    root: String,
    symbol: &'static str,
    notes: Vec<String>,
}

// Whether another candidate has more notes, and all of this one's
fn inside(c: &Fit, all: &[Fit]) -> bool {
    all.iter().any(|other| {
        other.notes.len() > c.notes.len() && c.notes.iter().all(|n| other.notes.contains(n))
    })
}

/// The chords built on another tone of a chord with only its notes: `Em` in
/// `Cmaj7`, `Bm7b5` and `Dm6` in `G9`. They can take the chord's place (a
/// chord on its 3rd is the chord without root). The types are the triads (M,
/// m, dim, aug), the 7th chords (maj7, 7, m7, m7b5, dim7, mMaj7) and 6 and m6:
///
/// - the notes must be the chord's notes as spelled, not only the same pitch
///   classes;
/// - on each root, only the largest types (`Em7`, not `Em`, when both fit);
/// - a result whose notes are all in another result is dropped (`Gm` in `Cm9`,
///   inside `Ebmaj7`).
///
/// In the order of the chord's notes, the largest first. Returns `[]` if the
/// chord has no root.
pub(crate) fn contained(chord: &str) -> Vec<String> {
    let Some(c) = rooted(chord) else {
        return vec![];
    };
    let pcs: Vec<String> = c.notes.iter().map(|n| pitch_class(n)).collect();
    let root = pitch_class(&c.tonic);
    let mut found: Vec<Fit> = vec![];
    for tone in &c.notes {
        let pc = pitch_class(tone);
        if pc == root || found.iter().any(|f| f.root == pc) {
            continue;
        }
        let fits: Vec<Fit> = CONTAINED_TYPES
            .iter()
            .map(|(symbol, intervals)| Fit {
                root: pc.clone(),
                symbol,
                notes: intervals
                    .iter()
                    .map(|ivl| pitch_class(&transpose_note(pc.as_str(), ivl.as_str())))
                    .collect(),
            })
            .filter(|f| f.notes.iter().all(|n| pcs.contains(n)))
            .collect();
        let keep: Vec<bool> = fits.iter().map(|f| !inside(f, &fits)).collect();
        let mut largest: Vec<Fit> = fits
            .into_iter()
            .zip(keep)
            .filter_map(|(f, keep)| keep.then_some(f))
            .collect();
        largest.sort_by_key(|f| Reverse(f.notes.len()));
        found.extend(largest);
    }
    found
        .iter()
        .filter(|c| !inside(c, &found))
        .map(|c| format!("{}{}", c.root, c.symbol))
        .collect()
}

const PLAIN: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

// A root with a double accidental, spelled plainly (Abb is G)
fn simple_root(pc: &str) -> String {
    match note(pc) {
        Some(n) if accidentals(pc) >= 2 => PLAIN[n.chroma.rem_euclid(12) as usize].to_string(),
        _ => pc.to_string(),
    }
}

/// Get the chords that have a note as a chord tone or a tension (see
/// [`tensions`](super::tensions)), with the note's degree in each: the chords
/// that can harmonise a melody note.
///
/// The types are `maj7`, `7` and `m7` when `types` is empty (as Pease
/// harmonises a melody note), or `types`. The result is ordered by type, then
/// by degree: the chord tones in the formula's order, then the tensions. A
/// root is spelled by interval from the note, and one with a double
/// accidental is simplified. Returns `[]` for an invalid note or type.
///
/// ```rust
/// use tonal_rs::chord::{self, ContainingChord};
/// let first: Vec<String> = chord::containing("C", &[])
///     .into_iter()
///     .take(4)
///     .map(|c| format!("{} {}", c.chord, c.degree))
///     .collect();
/// assert_eq!(first, ["Cmaj7 1", "Abmaj7 3", "Fmaj7 5", "Dbmaj7 7"]);
/// let half_diminished: Vec<String> = chord::containing("C", &["m7b5"])
///     .into_iter()
///     .map(|c| c.chord)
///     .collect();
/// assert_eq!(half_diminished, ["Cm7b5", "Am7b5", "F#m7b5", "Dm7b5", "Bbm7b5", "Gm7b5", "Em7b5"]);
/// assert!(chord::containing("C", &["nonsense"]).is_empty());
/// ```
pub fn containing(note_name: &str, types: &[&str]) -> Vec<ContainingChord> {
    let Some(n) = note(note_name) else {
        return vec![];
    };
    let types = if types.is_empty() {
        &["maj7", "7", "m7"][..]
    } else {
        types
    };
    let mut result = vec![];
    for &kind in types {
        let Some(chord_type) = get_chord_type(kind) else {
            return vec![];
        };
        let symbol = if chord_type.aliases.iter().any(|a| a == kind) {
            kind
        } else {
            chord_type.aliases.first().map_or("", |a| a.as_str())
        };
        let f = formula(symbol);
        let tensions = tensions_of(&f);
        for degree in f.into_iter().chain(tensions) {
            let ivl = degree_to_interval(&degree);
            let root = simple_root(&pitch_class(&transpose_note(
                n.pc.as_str(),
                format!("-{ivl}").as_str(),
            )));
            if root.is_empty() || get_chord(symbol, Some(&root), None).is_none() {
                continue;
            }
            let chord = format!("{root}{}", if symbol == "M" { "" } else { symbol });
            result.push(ContainingChord { chord, degree });
        }
    }
    result
}

/// Get the substitutes of a chord: the chords that can take its place, each
/// with its kind.
///
/// A substitute is one chord, or two when it adds a chord (the related ii
/// before a dominant, or an approach chord before `next`). Roots are spelled
/// by interval from the chord's root. A dominant has a major 3rd and a minor
/// 7th; a target has a perfect 5th (not diminished or augmented). In this
/// order, skipping what doesn't apply:
///
/// 1. [`TritoneSubstitute`](SubstituteKind::TritoneSubstitute): for a
///    dominant, [`tritone_substitute`]: `Db7` for `G7`;
/// 2. [`Backdoor`](SubstituteKind::Backdoor): for a dominant, the 7 chord a
///    whole step below its target (a 4th up): `Bb7` for `G7`;
/// 3. [`Contained`](SubstituteKind::Contained): the triads (M, m, dim, aug),
///    7th chords (maj7, 7, m7, m7b5, dim7, mMaj7), 6 and m6 built on another
///    chord tone with only the chord's notes, as spelled; the largest on each
///    root, and none whose notes are all in another one: `Em` for `Cmaj7`,
///    `Bm7b5` and `Dm6` for `G9`;
/// 4. [`RelatedTwo`](SubstituteKind::RelatedTwo): for a dominant, the m7 a
///    5th above its root, then the chord: `Dm7 G7`; an m7b5 on a b9 dominant,
///    or with `supertonic: SupertonicQuality::HalfDiminished`;
/// 5. [`SecondaryDominant`](SubstituteKind::SecondaryDominant): with a target
///    as `next`, the chord, then the 7 chord a 5th above `next`: `C A7`
///    before `Dm7`;
/// 6. [`SubstituteDominant`](SubstituteKind::SubstituteDominant): with
///    `next`, the chord, then the tritone substitute of that dominant: `C Eb7`
///    before `Dm7`;
/// 7. [`PassingDiminished`](SubstituteKind::PassingDiminished): with `next` a
///    whole step up (a major 2nd as spelled), the chord, then the dim7 a half
///    step below `next` (its rootless V7b9): `C C#dim7` before `Dm7`.
///
/// An approach chord that is the chord itself is skipped (`G7` is already the
/// secondary dominant of `C`). `kinds`, when `Some`, keeps only those kinds,
/// in the same order. Returns `[]` if the chord has no root.
///
/// ```rust
/// use tonal_rs::chord::{self, SubstituteKind, SubstitutesOptions};
/// let g7: Vec<(SubstituteKind, Vec<String>)> = chord::substitutes("G7", Default::default())
///     .into_iter()
///     .map(|s| (s.kind, s.chords))
///     .collect();
/// assert_eq!(g7, [
///     (SubstituteKind::TritoneSubstitute, vec!["Db7".to_string()]),
///     (SubstituteKind::Backdoor, vec!["Bb7".to_string()]),
///     (SubstituteKind::Contained, vec!["Bdim".to_string()]),
///     (SubstituteKind::RelatedTwo, vec!["Dm7".to_string(), "G7".to_string()]),
/// ]);
///
/// let options = SubstitutesOptions { next: Some("Dm7".into()), ..Default::default() };
/// let chords: Vec<Vec<String>> =
///     chord::substitutes("C", options).into_iter().map(|s| s.chords).collect();
/// assert_eq!(chords, [["C", "A7"], ["C", "Eb7"], ["C", "C#dim7"]]);
/// ```
pub fn substitutes(chord: &str, options: SubstitutesOptions) -> Vec<Substitute> {
    let Some(c) = rooted(chord) else {
        return vec![];
    };
    let mut result = vec![];
    let mut add = |kind: SubstituteKind, chords: Vec<String>| {
        if options
            .kinds
            .as_ref()
            .is_none_or(|kinds| kinds.contains(&kind))
            && chords.iter().all(|c| !c.is_empty())
        {
            result.push(Substitute { chords, kind });
        }
    };
    let name = chord.to_string();
    let dominant = is_dominant(chord);
    if dominant {
        add(
            SubstituteKind::TritoneSubstitute,
            vec![tritone_substitute(chord)],
        );
        let target = transpose_note(c.tonic.as_str(), "4P");
        add(SubstituteKind::Backdoor, vec![backdoor(&target)]);
    }
    for sub in contained(chord) {
        add(SubstituteKind::Contained, vec![sub]);
    }
    if dominant {
        let two = related_two(chord, options.supertonic);
        add(SubstituteKind::RelatedTwo, vec![two, name.clone()]);
    }
    if let Some(next) = options.next.as_deref().filter(|n| rooted(n).is_some()) {
        let same = |approach: String| match rooted(&approach) {
            Some(a) if a.symbol == c.symbol => String::new(),
            _ => approach,
        };
        let secondary = secondary_dominant(next);
        let substitute = tritone_substitute(&secondary);
        add(
            SubstituteKind::SecondaryDominant,
            vec![name.clone(), same(secondary)],
        );
        add(
            SubstituteKind::SubstituteDominant,
            vec![name.clone(), same(substitute)],
        );
        add(
            SubstituteKind::PassingDiminished,
            vec![name.clone(), passing_diminished(chord, next)],
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord::note_of;
    use crate::chord_type::all as chord_types;

    const ROOTS: &[&str] = &[
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B", "C#", "Gb", "Cb",
    ];
    const DOMINANTS: &[&str] = &["7", "9", "13", "7b9", "7#9", "7#11", "7b13", "7#5", "9#11"];

    fn chroma(n: &str) -> i32 {
        note(n).map_or(-1, |n| n.chroma)
    }

    fn sub(kind: SubstituteKind, chords: &[&str]) -> Substitute {
        Substitute {
            chords: chords.iter().map(|c| c.to_string()).collect(),
            kind,
        }
    }

    fn only(kinds: &[SubstituteKind]) -> SubstitutesOptions {
        SubstitutesOptions {
            kinds: Some(kinds.to_vec()),
            ..Default::default()
        }
    }

    fn next(chord: &str) -> SubstitutesOptions {
        SubstitutesOptions {
            next: Some(chord.into()),
            ..Default::default()
        }
    }

    #[test]
    fn test_tritone_substitute() {
        assert_eq!(tritone_substitute("G7"), "Db7");
        assert_eq!(tritone_substitute("Db7"), "G7");
        assert_eq!(tritone_substitute("C7"), "Gb7");
        assert_eq!(tritone_substitute("F#7"), "C7");
        assert_eq!(tritone_substitute("E7"), "Bb7");
        assert_eq!(tritone_substitute("B7"), "F7");
        assert_eq!(tritone_substitute("G7b9"), "Db7b9");
        assert_eq!(tritone_substitute("G7/B"), "Db7/F");
    }

    #[test]
    fn test_tritone_substitute_of_the_substitute() {
        for root in ROOTS {
            for kind in DOMINANTS {
                let chord = format!("{root}{kind}");
                let s = tritone_substitute(&chord);
                let back = tritone_substitute(&s);
                let (s_chord, c_chord) = (get(s.as_str()).unwrap(), get(chord.as_str()).unwrap());
                // a root with at most one accidental
                assert!(s_chord.tonic.len() <= 2, "{chord}: {s}");
                assert_eq!(s_chord.kind, c_chord.kind, "{chord}: {s}");
                // the same chord, spelled the same from a natural root
                assert_eq!(chroma(&get(back.as_str()).unwrap().tonic), chroma(root));
                if root.len() == 1 {
                    assert_eq!(back, chord);
                }
            }
        }
    }

    #[test]
    fn test_tritone_substitute_swaps_third_and_seventh() {
        for root in ROOTS {
            let chord = format!("{root}7");
            let s = tritone_substitute(&chord);
            assert_eq!(
                [
                    chroma(&note_of(s.as_str(), "b7")),
                    chroma(&note_of(s.as_str(), "3"))
                ],
                [
                    chroma(&note_of(chord.as_str(), "3")),
                    chroma(&note_of(chord.as_str(), "b7"))
                ]
            );
        }
    }

    #[test]
    fn test_tritone_substitute_not_a_dominant() {
        for chord in ["Gm7", "Cmaj7", "G7sus4", "7", "nonsense"] {
            assert_eq!(tritone_substitute(chord), "", "{chord}");
        }
    }

    #[test]
    fn test_secondary_dominant() {
        assert_eq!(secondary_dominant("Dm7"), "A7");
        assert_eq!(secondary_dominant("C#m"), "G#7");
        assert_eq!(secondary_dominant("C"), "G7");
        assert_eq!(secondary_dominant("Ebmaj7"), "Bb7");
        assert_eq!(secondary_dominant("Bm7b5"), "");
        assert_eq!(secondary_dominant("Caug"), "");
        assert_eq!(secondary_dominant("m7"), "");
    }

    #[test]
    fn test_related_two() {
        use SupertonicQuality::*;
        assert_eq!(related_two("G7", Auto), "Dm7");
        assert_eq!(related_two("G7", HalfDiminished), "Dm7b5");
        assert_eq!(related_two("G7b9", Auto), "Dm7b5");
        assert_eq!(related_two("G7b9", Minor7), "Dm7");
        assert_eq!(related_two("E7", Auto), "Bm7");
        assert_eq!(related_two("Cmaj7", Auto), "");
    }

    #[test]
    fn test_backdoor() {
        assert_eq!(backdoor("C"), "Bb7");
        assert_eq!(backdoor("Cmaj7"), "Bb7");
        assert_eq!(backdoor("Ebmaj7"), "Db7");
        assert_eq!(backdoor("Am"), "G7");
        assert_eq!(backdoor("Bdim"), "");
    }

    #[test]
    fn test_passing_diminished_in_every_major_key() {
        for root in ROOTS {
            let degree = |ivl: &str| transpose_note(*root, ivl);
            for (from, to) in [("1P", "2M"), ("2M", "3M"), ("4P", "5P"), ("5P", "6M")] {
                let target = format!("{}m7", degree(to));
                let dim = passing_diminished(&degree(from), &target);
                // the dim7 a half step below the target, spelled from it
                assert_eq!(
                    dim,
                    format!("{}dim7", transpose_note(degree(to).as_str(), "-2m"))
                );
                // its notes are a 7b9 on the target's dominant, without root
                let dominant = get(format!("{}b9", secondary_dominant(&target)).as_str()).unwrap();
                assert_eq!(get(dim.as_str()).unwrap().notes, dominant.notes[1..]);
            }
        }
        assert_eq!(passing_diminished("C", "Dm7"), "C#dim7");
        assert_eq!(passing_diminished("Fmaj7", "G7"), "F#dim7");
        assert_eq!(passing_diminished("C", "Em7"), "");
        assert_eq!(passing_diminished("C", "Ebb"), "");
        assert_eq!(passing_diminished("C", ""), "");
    }

    #[test]
    fn test_contained() {
        assert_eq!(contained("Cmaj7"), ["Em"]);
        assert_eq!(contained("G9"), ["Bm7b5", "Dm6"]);
        assert_eq!(contained("C6"), ["Am7"]);
        assert_eq!(contained("Cmaj9"), ["Em7", "G6"]);
        assert_eq!(contained("Cm9"), ["Ebmaj7", "Eb6"]);
        assert_eq!(contained("G7"), ["Bdim"]);
        assert_eq!(contained("G7b9"), ["Bdim7"]);
        assert_eq!(contained("G13"), ["Bm7b5", "Dm6", "Em7"]);
        assert_eq!(contained("Bm7b5"), ["Dm6"]);
        assert_eq!(contained("Cdim7"), ["Ebdim"]);
        assert!(contained("C").is_empty());
        assert!(contained("Cm").is_empty());
        assert!(contained("maj7").is_empty());
    }

    #[test]
    fn test_contained_is_made_of_the_chord_notes() {
        for t in chord_types() {
            let chord = format!("C{}", t.aliases[0]);
            let notes = get(chord.as_str()).unwrap().notes;
            for c in contained(&chord) {
                let c = get(c.as_str()).unwrap();
                assert!(c.notes.iter().all(|n| notes.contains(n)), "{chord}");
                assert_ne!(c.tonic, "C");
            }
        }
    }

    #[test]
    fn test_containing() {
        let first: Vec<ContainingChord> = containing("C", &[]).into_iter().take(4).collect();
        let expected = [
            ("Cmaj7", "1"),
            ("Abmaj7", "3"),
            ("Fmaj7", "5"),
            ("Dbmaj7", "7"),
        ];
        let expected: Vec<ContainingChord> = expected
            .iter()
            .map(|(chord, degree)| ContainingChord {
                chord: chord.to_string(),
                degree: degree.to_string(),
            })
            .collect();
        assert_eq!(first, expected);
        let chords =
            |n: &str| -> Vec<String> { containing(n, &[]).into_iter().map(|c| c.chord).collect() };
        assert_eq!(chords("C4"), chords("C"));
        let m7: Vec<String> = containing("C", &["m7"])
            .into_iter()
            .map(|c| format!("{} {}", c.chord, c.degree))
            .collect();
        assert_eq!(
            m7,
            ["Cm7 1", "Am7 b3", "Fm7 5", "Dm7 b7", "Bbm7 9", "Gm7 11"]
        );
    }

    #[test]
    fn test_containing_the_note_is_at_its_degree() {
        let types = ["maj7", "7", "m7", "m7b5", "dim7", "6", "m6", "M"];
        for n in ROOTS {
            for c in containing(n, &types) {
                assert_eq!(
                    chroma(&note_of(c.chord.as_str(), &c.degree)),
                    chroma(n),
                    "{n}: {c:?}"
                );
            }
        }
    }

    #[test]
    fn test_containing_invalid() {
        assert!(containing("nonsense", &[]).is_empty());
        assert!(containing("C", &["nonsense"]).is_empty());
    }

    #[test]
    fn test_substitutes_of_a_dominant() {
        use SubstituteKind::*;
        assert_eq!(
            substitutes("G7", SubstitutesOptions::default()),
            [
                sub(TritoneSubstitute, &["Db7"]),
                sub(Backdoor, &["Bb7"]),
                sub(Contained, &["Bdim"]),
                sub(RelatedTwo, &["Dm7", "G7"]),
            ]
        );
        let g9: Vec<Vec<String>> = substitutes("G9", SubstitutesOptions::default())
            .into_iter()
            .map(|s| s.chords)
            .collect();
        assert_eq!(
            g9,
            [
                vec!["Db9"],
                vec!["Bb7"],
                vec!["Bm7b5"],
                vec!["Dm6"],
                vec!["Dm7", "G9"]
            ]
        );
    }

    #[test]
    fn test_substitutes_with_the_next_chord() {
        use SubstituteKind::*;
        assert_eq!(
            substitutes("C", next("Dm7")),
            [
                sub(SecondaryDominant, &["C", "A7"]),
                sub(SubstituteDominant, &["C", "Eb7"]),
                sub(PassingDiminished, &["C", "C#dim7"]),
            ]
        );
        // G7 is already the dominant of C
        assert!(
            !substitutes("G7", next("C"))
                .iter()
                .any(|s| s.kind == SecondaryDominant)
        );
    }

    #[test]
    fn test_substitutes_kinds() {
        use SubstituteKind::*;
        assert_eq!(
            substitutes("G7", only(&[TritoneSubstitute])),
            [sub(TritoneSubstitute, &["Db7"])]
        );
        let g9: Vec<String> = substitutes("G9", only(&[Contained]))
            .into_iter()
            .map(|s| s.chords[0].clone())
            .collect();
        assert_eq!(g9, ["Bm7b5", "Dm6"]);
        let options = SubstitutesOptions {
            kinds: Some(vec![PassingDiminished]),
            ..next("Dm7")
        };
        assert_eq!(
            substitutes("C", options),
            [sub(PassingDiminished, &["C", "C#dim7"])]
        );
        // the order is the catalogue's, not the order of `kinds`
        let kinds: Vec<SubstituteKind> = substitutes("G7", only(&[RelatedTwo, TritoneSubstitute]))
            .into_iter()
            .map(|s| s.kind)
            .collect();
        assert_eq!(kinds, [TritoneSubstitute, RelatedTwo]);
        assert_eq!(substitutes("G7", only(&[])), []);
    }

    #[test]
    fn test_substitutes_minor() {
        use SubstituteKind::*;
        let minor = SubstitutesOptions {
            supertonic: SupertonicQuality::HalfDiminished,
            ..only(&[RelatedTwo])
        };
        assert_eq!(
            substitutes("G7", minor),
            [sub(RelatedTwo, &["Dm7b5", "G7"])]
        );
        let major = SubstitutesOptions {
            supertonic: SupertonicQuality::Minor7,
            ..only(&[RelatedTwo])
        };
        assert_eq!(substitutes("G7b9", major)[0].chords, ["Dm7", "G7b9"]);
    }

    #[test]
    fn test_no_substitutes() {
        for chord in ["C", "m7", "nonsense"] {
            assert!(
                substitutes(chord, SubstitutesOptions::default()).is_empty(),
                "{chord}"
            );
        }
    }

    #[test]
    fn test_substitute_kind_display() {
        let names: Vec<String> = [
            SubstituteKind::TritoneSubstitute,
            SubstituteKind::Backdoor,
            SubstituteKind::Contained,
            SubstituteKind::RelatedTwo,
            SubstituteKind::SecondaryDominant,
            SubstituteKind::SubstituteDominant,
            SubstituteKind::PassingDiminished,
        ]
        .iter()
        .map(|k| k.to_string())
        .collect();
        assert_eq!(
            names,
            [
                "tritone substitute",
                "backdoor",
                "contained",
                "related ii",
                "secondary dominant",
                "substitute dominant",
                "passing diminished"
            ]
        );
    }
}
