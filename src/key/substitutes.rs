//! The chords a key borrows from its parallel scales, and the substitutes of
//! a chord in a key.

use crate::chord::{
    SubstituteKind, SubstitutesOptions, get as get_chord, substitutes as chord_substitutes,
};
use crate::note::transpose;
use crate::pitch_note::note;
use crate::roman_numeral::get as roman;

use super::analyze::{key_forms, numeral_of, parse};
use super::{major_scale, natural_scale};

/// A chord borrowed from a parallel scale, as returned by
/// [`borrowed_chords`](super::borrowed_chords).
///
/// ```rust
/// use tonal_rs::key::{self, BorrowedChord};
/// assert_eq!(
///     key::borrowed_chords("C major")[1],
///     BorrowedChord {
///         chord: "Ebmaj7".into(),
///         numeral: "bIIImaj7".into(),
///         from: "C minor".into(),
///         replaces: vec!["IV".into(), "V7".into()],
///     }
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowedChord {
    /// The chord, like `"Abmaj7"`.
    pub chord: String,
    /// Its numeral in the key, like `"bVImaj7"`.
    pub numeral: String,
    /// The scale it comes from, like `"C minor"` or `"C phrygian"`.
    pub from: String,
    /// The numerals of the key's chords it replaces, like `["iv"]`.
    pub replaces: Vec<String>,
}

/// The kind of a [`KeySubstitute`]: a kind of
/// [`chord::substitutes`](crate::chord::substitutes), or one of the key's
/// own.
///
/// Its `Display` prints tonal's name: the [`SubstituteKind`]'s,
/// `"diatonic"` or `"borrowed"`.
///
/// ```rust
/// use tonal_rs::chord::SubstituteKind;
/// use tonal_rs::key::KeySubstituteKind;
/// assert_eq!(KeySubstituteKind::Borrowed.to_string(), "borrowed");
/// let kind: KeySubstituteKind = SubstituteKind::RelatedTwo.into();
/// assert_eq!(kind.to_string(), "related ii");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeySubstituteKind {
    /// A substitute of the chord itself, from
    /// [`chord::substitutes`](crate::chord::substitutes).
    Chord(SubstituteKind),
    /// A chord of the key with the same harmonic function.
    Diatonic,
    /// A chord borrowed from a parallel scale that replaces the chord's
    /// numeral.
    Borrowed,
}

impl From<SubstituteKind> for KeySubstituteKind {
    fn from(kind: SubstituteKind) -> Self {
        KeySubstituteKind::Chord(kind)
    }
}

impl std::fmt::Display for KeySubstituteKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeySubstituteKind::Chord(kind) => kind.fmt(f),
            KeySubstituteKind::Diatonic => f.write_str("diatonic"),
            KeySubstituteKind::Borrowed => f.write_str("borrowed"),
        }
    }
}

/// A substitute in a key, as returned by [`substitutes`](super::substitutes):
/// the chords that take a chord's place, and its kind.
///
/// ```rust
/// use tonal_rs::key::{self, KeySubstitute, KeySubstituteKind};
/// assert_eq!(
///     key::substitutes("C major", "Fmaj7", Default::default())[1],
///     KeySubstitute { chords: vec!["Dm7".into()], kind: KeySubstituteKind::Diatonic }
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySubstitute {
    /// One chord, or two when the substitute adds a chord: `["Dm7", "G7"]`.
    pub chords: Vec<String>,
    /// The kind of substitute.
    pub kind: KeySubstituteKind,
}

/// Options of [`substitutes`](super::substitutes).
///
/// ```rust
/// use tonal_rs::key::{self, KeySubstituteKind, KeySubstitutesOptions};
/// let options = KeySubstitutesOptions {
///     kinds: Some(vec![KeySubstituteKind::Diatonic, KeySubstituteKind::Borrowed]),
///     ..Default::default()
/// };
/// let chords: Vec<String> = key::substitutes("C major", "C", options)
///     .into_iter()
///     .map(|s| s.chords[0].clone())
///     .collect();
/// assert_eq!(chords, ["Em", "Am", "Cmaj7#11"]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct KeySubstitutesOptions {
    /// The chord after, like `"Dm7"`: adds the approach chords to it.
    pub next: Option<String>,
    /// Only these kinds, like `Some(vec![KeySubstituteKind::Diatonic])`.
    /// `None` (the default) means every kind; `Some(vec![])` means none.
    pub kinds: Option<Vec<KeySubstituteKind>>,
    /// The related ii is an m7b5. By default (`None`), when the dominant's
    /// target (a 4th up) is a minor chord of the key, or the dominant has a
    /// b9.
    pub minor: Option<bool>,
}

// The same pitch classes (a chord's `chroma` is its type's, from the root)
fn pcs(name: &str) -> Vec<i32> {
    let mut chromas: Vec<i32> = get_chord(name).map_or(vec![], |c| {
        c.notes
            .iter()
            .filter_map(|n| note(n))
            .map(|n| n.chroma)
            .collect()
    });
    chromas.sort_unstable();
    chromas
}

// The interval from the tonic, the chord type, the scale it comes from and
// the numerals it replaces
type Borrowing = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);

// Pease, Jazz Composition (pp. 75-76): modal interchange into a major key
#[rustfmt::skip]
const INTO_MAJOR: &[Borrowing] = &[
    ("2M", "m7b5", "minor", &["ii7"]),
    ("3m", "maj7", "minor", &["IV", "V7"]),
    ("4P", "m7", "minor", &["IV"]),
    ("4P", "m6", "minor", &["IV"]),
    ("5P", "m7", "minor", &["V7"]),
    ("6m", "maj7", "minor", &["iv"]),
    ("7m", "7", "minor", &["iv"]),
    ("2m", "maj7", "phrygian", &["iv"]),
    ("7m", "maj7", "mixolydian", &["IV"]),
    ("1P", "maj7#11", "lydian", &["I"]),
];

// Into a minor key, from the parallel major: Jazzology (ch. 7, "Modal
// Interchange in Minor Keys"): the major tonic (Picardy 3rd), the most
// common, and the ii7 for the ii7b5; Pease (Jazz Composition, p. 76): the
// IVmaj7 for the IV7 (from major into Dorian)
#[rustfmt::skip]
const INTO_MINOR: &[Borrowing] = &[
    ("1P", "maj7", "major", &["i"]),
    ("2M", "m7", "major", &["ii7b5"]),
    ("4P", "maj7", "major", &["IV7"]),
];

/// The chords a key borrows from its parallel scales.
pub(super) fn borrowed_chords_of(key: &str) -> Vec<BorrowedChord> {
    let Some(forms) = key_forms(key) else {
        return vec![];
    };
    let tonic = forms.tonic.as_str();
    let table = if forms.minor { INTO_MINOR } else { INTO_MAJOR };
    table
        .iter()
        .map(|(ivl, kind, from, replaces)| {
            let root = note(&transpose(tonic, *ivl)).map_or(String::new(), |n| n.pc);
            let chord = format!("{root}{kind}");
            let numeral = parse(&chord).map_or(String::new(), |c| numeral_of(tonic, &c));
            BorrowedChord {
                chord,
                numeral,
                from: format!("{tonic} {from}"),
                replaces: replaces.iter().map(|r| r.to_string()).collect(),
            }
        })
        .collect()
}

// Does a chord play a numeral of the key: the same root (as a degree of the
// key, with its alteration), the same 3rd (case), and a dominant for an
// uppercase numeral with a 7?
fn plays(tonic: &str, chord_name: &str, numeral: &str) -> bool {
    let (Some(r), Some(chord)) = (roman(numeral), get_chord(chord_name)) else {
        return false;
    };
    if chord.tonic.is_empty() {
        return false;
    }
    let expected = transpose(tonic, r.interval.as_str());
    let same_root = matches!(
        (note(&expected), note(&chord.tonic)),
        (Some(a), Some(b)) if a.chroma == b.chroma
    );
    if !same_root {
        return false;
    }
    let has = |ivl: &str| chord.intervals.iter().any(|i| i == ivl);
    if !has(if r.major { "3M" } else { "3m" }) {
        return false;
    }
    if r.major && r.chord_type == "7" {
        return has("7m");
    }
    true
}

/// The substitutes of a chord in a key.
pub(super) fn key_substitutes(
    key: &str,
    chord_name: &str,
    options: KeySubstitutesOptions,
) -> Vec<KeySubstitute> {
    let (Some(forms), Some(parsed)) = (key_forms(key), parse(chord_name)) else {
        return vec![];
    };
    let kinds = options.kinds.as_deref();
    let wants = |kind: KeySubstituteKind| kinds.is_none_or(|kinds| kinds.contains(&kind));

    // the related ii is minor when the dominant's target is a minor chord
    let mut minor = options.minor;
    if minor.is_none() {
        let target = note(&transpose(parsed.root.as_str(), "4P")).map_or(String::new(), |n| n.pc);
        if let Some(i) = forms.scale.iter().position(|n| *n == target)
            && forms.triads[i] == "m"
        {
            minor = Some(true);
        }
    }
    let chord_kinds: Vec<SubstituteKind> = kinds
        .unwrap_or_default()
        .iter()
        .filter_map(|k| match k {
            KeySubstituteKind::Chord(kind) => Some(*kind),
            _ => None,
        })
        .collect();
    // asked only for the key's own kinds: none of the chord's
    let mut result: Vec<KeySubstitute> = if kinds.is_some() && chord_kinds.is_empty() {
        vec![]
    } else {
        chord_substitutes(
            chord_name,
            SubstitutesOptions {
                next: options.next.clone(),
                kinds: chord_kinds,
                minor,
            },
        )
        .into_iter()
        .map(|s| KeySubstitute {
            chords: s.chords,
            kind: KeySubstituteKind::Chord(s.kind),
        })
        .collect()
    };

    // diatonic: the key's chords with the same function, triads for a triad
    if wants(KeySubstituteKind::Diatonic) {
        let scale = if forms.minor {
            natural_scale(&forms.tonic)
        } else {
            major_scale(&forms.tonic)
        };
        let chords = if parsed.intervals.len() == 3 {
            &scale.triads
        } else {
            &scale.chords
        };
        let pc = |n: &str| note(n).map_or(String::new(), |n| n.pc);
        // a chord of the key: its root a degree, its notes in the scale
        let degree = scale.scale.iter().position(|n| *n == pc(&parsed.root));
        let in_key = parsed.notes.iter().all(|n| scale.scale.contains(&pc(n)));
        if let Some(degree) = degree
            && in_key
        {
            let functions = &scale.chords_harmonic_function;
            let function = &functions[degree];
            for (i, f) in functions.iter().enumerate() {
                if i != degree && f == function {
                    result.push(KeySubstitute {
                        chords: vec![chords[i].clone()],
                        kind: KeySubstituteKind::Diatonic,
                    });
                }
            }
        }
    }

    // borrowed: the chords that replace the chord's numeral
    if wants(KeySubstituteKind::Borrowed) {
        let own = pcs(&parsed.symbol);
        for b in borrowed_chords_of(key) {
            if pcs(&b.chord) != own
                && b.replaces
                    .iter()
                    .any(|n| plays(&forms.tonic, &parsed.symbol, n))
            {
                result.push(KeySubstitute {
                    chords: vec![b.chord],
                    kind: KeySubstituteKind::Borrowed,
                });
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{borrowed_chords, substitutes};

    const TONICS: [&str; 15] = [
        "C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb",
    ];

    fn show(list: Vec<KeySubstitute>) -> Vec<String> {
        list.iter()
            .map(|s| format!("{}: {}", s.kind, s.chords.join(" ")))
            .collect()
    }

    fn only(kinds: &[KeySubstituteKind]) -> KeySubstitutesOptions {
        KeySubstitutesOptions {
            kinds: Some(kinds.to_vec()),
            ..Default::default()
        }
    }

    fn borrowed(chord: &str, numeral: &str, from: &str, replaces: &[&str]) -> BorrowedChord {
        BorrowedChord {
            chord: chord.into(),
            numeral: numeral.into(),
            from: from.into(),
            replaces: replaces.iter().map(|r| r.to_string()).collect(),
        }
    }

    // Without the numeral: a lowercase numeral is spelled for
    // `progression::from_roman_numerals`, which reads it as written ("ivm7")
    fn unnumbered(list: Vec<BorrowedChord>) -> Vec<(String, String, Vec<String>)> {
        list.into_iter()
            .map(|b| (b.chord, b.from, b.replaces))
            .collect()
    }

    #[test]
    fn test_borrowed_chords_in_a_major_key() {
        let list = borrowed_chords("C major");
        let expected = [
            borrowed("Dm7b5", "ii7b5", "C minor", &["ii7"]),
            borrowed("Ebmaj7", "bIIImaj7", "C minor", &["IV", "V7"]),
            borrowed("Fm7", "iv7", "C minor", &["IV"]),
            borrowed("Fm6", "iv6", "C minor", &["IV"]),
            borrowed("Gm7", "v7", "C minor", &["V7"]),
            borrowed("Abmaj7", "bVImaj7", "C minor", &["iv"]),
            borrowed("Bb7", "bVII7", "C minor", &["iv"]),
            borrowed("Dbmaj7", "bIImaj7", "C phrygian", &["iv"]),
            borrowed("Bbmaj7", "bVIImaj7", "C mixolydian", &["IV"]),
            borrowed("Cmaj7#11", "Imaj7#11", "C lydian", &["I"]),
        ];
        assert_eq!(unnumbered(list.clone()), unnumbered(expected.to_vec()));
        // the uppercase numerals
        for i in [1, 5, 6, 7, 8, 9] {
            assert_eq!(list[i], expected[i]);
        }
        assert_eq!(borrowed_chords("C"), list);
    }

    #[test]
    fn test_borrowed_chords_in_a_minor_key() {
        let list = borrowed_chords("A minor");
        let expected = [
            borrowed("Amaj7", "Imaj7", "A major", &["i"]),
            borrowed("Bm7", "ii7", "A major", &["ii7b5"]),
            borrowed("Dmaj7", "IVmaj7", "A major", &["IV7"]),
        ];
        assert_eq!(unnumbered(list.clone()), unnumbered(expected.to_vec()));
        assert_eq!(list[0], expected[0]);
        assert_eq!(list[2], expected[2]);
        let borrowed = || only(&[KeySubstituteKind::Borrowed]);
        assert_eq!(
            show(substitutes("E minor", "F#m7b5", borrowed())),
            ["borrowed: F#m7"]
        );
        assert_eq!(
            show(substitutes("A minor", "D7", borrowed())),
            ["borrowed: Dmaj7"]
        );
        // the iv is not replaced by IVmaj7
        assert!(substitutes("A minor", "Dm7", borrowed()).is_empty());
    }

    #[test]
    fn test_borrowed_chords_in_every_key() {
        let numerals: Vec<String> = borrowed_chords("C major")
            .into_iter()
            .map(|b| b.numeral)
            .collect();
        for tonic in TONICS {
            let list = borrowed_chords(&format!("{tonic} major"));
            let these: Vec<&str> = list.iter().map(|b| b.numeral.as_str()).collect();
            assert_eq!(these, numerals, "{tonic}");
            for b in list {
                assert!(get_chord(b.chord.as_str()).is_some(), "{}", b.chord);
                assert!(b.from.starts_with(&format!("{tonic} ")), "{}", b.from);
            }
        }
    }

    #[test]
    fn test_borrowed_chords_invalid() {
        assert!(borrowed_chords("nonsense").is_empty());
        assert!(borrowed_chords("C dorian").is_empty());
        assert!(borrowed_chords("").is_empty());
    }

    #[test]
    fn test_substitutes_in_a_major_key() {
        assert_eq!(
            show(substitutes("C major", "Fmaj7", Default::default())),
            [
                "contained: Am",
                "diatonic: Dm7",
                "borrowed: Ebmaj7",
                "borrowed: Fm7",
                "borrowed: Fm6",
                "borrowed: Bbmaj7",
            ]
        );
        assert_eq!(
            show(substitutes("C major", "G7", Default::default())),
            [
                "tritone substitute: Db7",
                "backdoor: Bb7",
                "contained: Bdim",
                "related ii: Dm7 G7",
                "diatonic: Bm7b5",
                "borrowed: Ebmaj7",
                "borrowed: Gm7",
            ]
        );
        // triads for a triad
        assert_eq!(
            show(substitutes("C major", "C", Default::default())),
            ["diatonic: Em", "diatonic: Am", "borrowed: Cmaj7#11"]
        );
        // a chord of the key with more notes
        assert_eq!(
            show(substitutes(
                "C major",
                "G9",
                only(&[KeySubstituteKind::Diatonic])
            )),
            ["diatonic: Bm7b5"]
        );
    }

    #[test]
    fn test_substitutes_in_a_minor_key() {
        assert_eq!(
            show(substitutes("A minor", "Am7", Default::default())),
            ["contained: C6", "diatonic: Cmaj7", "borrowed: Amaj7"]
        );
    }

    #[test]
    fn test_the_related_two_of_a_dominant_to_a_minor_chord() {
        let related_two = || only(&[SubstituteKind::RelatedTwo.into()]);
        assert_eq!(
            substitutes("C major", "E7", related_two()),
            [KeySubstitute {
                chords: vec!["Bm7b5".into(), "E7".into()],
                kind: KeySubstituteKind::Chord(SubstituteKind::RelatedTwo),
            }]
        );
        let major = KeySubstitutesOptions {
            minor: Some(false),
            ..related_two()
        };
        assert_eq!(substitutes("C major", "E7", major)[0].chords, ["Bm7", "E7"]);
        assert_eq!(
            substitutes("C major", "A7", related_two())[0].chords,
            ["Em7b5", "A7"]
        );
        assert_eq!(
            substitutes("C major", "D7", related_two())[0].chords,
            ["Am7", "D7"]
        );
    }

    #[test]
    fn test_kinds_and_next() {
        let options = KeySubstitutesOptions {
            next: Some("Dm7".into()),
            kinds: Some(vec![
                KeySubstituteKind::Diatonic,
                SubstituteKind::SecondaryDominant.into(),
            ]),
            ..Default::default()
        };
        assert_eq!(
            show(substitutes("C major", "C", options)),
            ["secondary dominant: C A7", "diatonic: Em", "diatonic: Am"]
        );
        assert_eq!(
            substitutes("C major", "G7", only(&[KeySubstituteKind::Borrowed])).len(),
            2
        );
        assert!(substitutes("C major", "G7", only(&[])).is_empty());
    }

    #[test]
    fn test_not_in_the_key() {
        // no diatonic substitutes for a chord outside the key
        assert!(substitutes("C major", "Ebmaj7", only(&[KeySubstituteKind::Diatonic])).is_empty());
    }

    #[test]
    fn test_substitutes_invalid() {
        assert!(substitutes("nonsense", "C", Default::default()).is_empty());
        assert!(substitutes("C major", "nonsense", Default::default()).is_empty());
    }

    #[test]
    fn test_key_substitute_kind_display() {
        assert_eq!(KeySubstituteKind::Diatonic.to_string(), "diatonic");
        assert_eq!(KeySubstituteKind::Borrowed.to_string(), "borrowed");
        assert_eq!(
            KeySubstituteKind::Chord(SubstituteKind::TritoneSubstitute).to_string(),
            "tritone substitute"
        );
    }
}
