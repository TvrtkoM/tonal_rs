//! The chords two keys share: pivot chords, to modulate from one to the
//! other.

use std::collections::HashSet;

use crate::chord::get as get_chord;
use crate::pitch_note::note;

use super::analyze::{AnalyzeChordOptions, ChordReading, ChordSource};
use super::{analyze_chord, harmonic_scale, major_scale, melodic_scale, natural_scale};

/// A chord two keys share, as returned by
/// [`pivot_chords`](super::pivot_chords).
///
/// ```rust
/// use tonal_rs::key::{self, ChordSource, PivotChord};
/// assert_eq!(
///     key::pivot_chords("C major", "G major", Default::default())[2],
///     PivotChord {
///         chord: "G".into(),
///         from: "V".into(),
///         to: "I".into(),
///         from_source: ChordSource::Diatonic,
///         to_source: ChordSource::Diatonic,
///     }
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PivotChord {
    /// The chord, spelled in the destination key (or in the key it belongs
    /// to).
    pub chord: String,
    /// Its numeral in the first key, like `"iii"`.
    pub from: String,
    /// Its numeral in the second key, like `"vi"`.
    pub to: String,
    /// Where its reading in the first key comes from.
    pub from_source: ChordSource,
    /// Where its reading in the second key comes from.
    pub to_source: ChordSource,
}

/// Options of [`pivot_chords`](super::pivot_chords).
///
/// ```rust
/// use tonal_rs::key::{self, PivotChordsOptions};
/// let options = PivotChordsOptions { sevenths: true, ..Default::default() };
/// let chords: Vec<String> = key::pivot_chords("C major", "G major", options)
///     .into_iter()
///     .map(|p| p.chord)
///     .collect();
/// assert_eq!(chords, ["Cmaj7", "Em7", "Am7"]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct PivotChordsOptions {
    /// 7th chords instead of triads.
    pub sevenths: bool,
    /// Also the chords of one key that have a functional reading in the other
    /// (secondary dominants, borrowed from the parallel major or minor...):
    /// `D7` is `V7/V` in C and `V7` in G.
    pub chromatic: bool,
}

// The root pitch class and the type: the same chord, whatever its spelling
type Identity = (Option<i32>, String);

fn identity(name: &str) -> Identity {
    get_chord(name).map_or((None, String::new()), |c| {
        (note(&c.tonic).map(|n| n.chroma), c.chroma)
    })
}

// A key's chords, each once: the major's, or the three minor forms'
fn key_chords(key: &str, sevenths: bool) -> Option<Vec<String>> {
    let mut words = key.split_whitespace();
    let tonic = words.next().unwrap_or("");
    let kind = words.next().unwrap_or("major");
    if words.next().is_some() || (kind != "major" && kind != "minor") {
        return None;
    }
    let tonic = note(tonic)?.pc;
    let scales = if kind == "minor" {
        vec![
            natural_scale(&tonic),
            harmonic_scale(&tonic),
            melodic_scale(&tonic),
        ]
    } else {
        vec![major_scale(&tonic)]
    };
    let mut chords = vec![];
    let mut seen = HashSet::new();
    for scale in scales {
        let list = if sevenths { scale.chords } else { scale.triads };
        for chord in list {
            if seen.insert(identity(&chord)) {
                chords.push(chord);
            }
        }
    }
    Some(chords)
}

fn diatonic(key: &str, chord: &str) -> Option<ChordReading> {
    analyze_chord(key, chord, AnalyzeChordOptions::default())
        .into_iter()
        .find(|r| r.source == ChordSource::Diatonic)
}

// A reading that isn't chromatic, and borrowed only from the parallel major
// or minor (not from a mode)
fn functional(key: &str, chord: &str) -> Option<ChordReading> {
    analyze_chord(key, chord, AnalyzeChordOptions::default())
        .into_iter()
        .find(|r| {
            r.source != ChordSource::Chromatic
                && (r.source != ChordSource::Borrowed
                    || r.scale.ends_with(" major")
                    || r.scale.ends_with(" minor"))
        })
}

/// The chords two keys share, with their numerals in both.
pub(super) fn pivot_chords_of(
    from: &str,
    to: &str,
    options: PivotChordsOptions,
) -> Vec<PivotChord> {
    let (Some(a), Some(b)) = (
        key_chords(from, options.sevenths),
        key_chords(to, options.sevenths),
    ) else {
        return vec![];
    };
    let in_b: Vec<(Identity, &String)> = b.iter().map(|c| (identity(c), c)).collect();
    let shared_in_b = |id: &Identity| in_b.iter().find(|(i, _)| i == id).map(|(_, c)| *c);
    let in_a: HashSet<Identity> = a.iter().map(|c| identity(c)).collect();

    let mut result = vec![];
    for chord in &a {
        let Some(shared) = shared_in_b(&identity(chord)) else {
            continue;
        };
        let (Some(ra), Some(rb)) = (diatonic(from, chord), diatonic(to, shared)) else {
            continue;
        };
        result.push(PivotChord {
            chord: shared.clone(),
            from: ra.numeral,
            to: rb.numeral,
            from_source: ChordSource::Diatonic,
            to_source: ChordSource::Diatonic,
        });
    }
    if !options.chromatic {
        return result;
    }

    // the chords of one key with a functional reading in the other
    for chord in &a {
        if shared_in_b(&identity(chord)).is_some() {
            continue;
        }
        let (Some(ra), Some(rb)) = (diatonic(from, chord), functional(to, chord)) else {
            continue;
        };
        result.push(PivotChord {
            chord: chord.clone(),
            from: ra.numeral,
            to: rb.numeral,
            from_source: ChordSource::Diatonic,
            to_source: rb.source,
        });
    }
    for chord in &b {
        if in_a.contains(&identity(chord)) {
            continue;
        }
        let (Some(ra), Some(rb)) = (functional(from, chord), diatonic(to, chord)) else {
            continue;
        };
        result.push(PivotChord {
            chord: chord.clone(),
            from: ra.numeral,
            to: rb.numeral,
            from_source: ra.source,
            to_source: ChordSource::Diatonic,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::pivot_chords;

    const TONICS: [&str; 15] = [
        "C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb",
    ];

    fn show(list: &[PivotChord]) -> Vec<String> {
        list.iter()
            .map(|p| format!("{}: {} {}", p.chord, p.from, p.to))
            .collect()
    }

    fn chords(list: &[PivotChord]) -> Vec<&str> {
        list.iter().map(|p| p.chord.as_str()).collect()
    }

    // The pivots on chords that aren't minor: a lowercase numeral with a
    // chord type is spelled for `progression::from_roman_numerals`, which
    // reads it as written ("iiim")
    fn not_minor(list: &[PivotChord]) -> Vec<String> {
        let minor = |p: &PivotChord| {
            get_chord(p.chord.as_str())
                .is_some_and(|c| c.quality == crate::chord_type::ChordQuality::Minor)
        };
        let kept: Vec<PivotChord> = list.iter().filter(|p| !minor(p)).cloned().collect();
        show(&kept)
    }

    fn sevenths() -> PivotChordsOptions {
        PivotChordsOptions {
            sevenths: true,
            ..Default::default()
        }
    }

    fn chromatic() -> PivotChordsOptions {
        PivotChordsOptions {
            chromatic: true,
            ..Default::default()
        }
    }

    #[test]
    fn test_keys_a_fifth_apart_share_four_triads() {
        let list = pivot_chords("C major", "G major", Default::default());
        assert_eq!(chords(&list), ["C", "Em", "G", "Am"]);
        assert_eq!(not_minor(&list), ["C: I IV", "G: V I"]);
        let list = pivot_chords("Eb major", "Bb major", Default::default());
        assert_eq!(chords(&list), ["Eb", "Gm", "Bb", "Cm"]);
        assert_eq!(not_minor(&list), ["Eb: I IV", "Bb: V I"]);
        for tonic in TONICS {
            let key = format!("{tonic} major");
            assert_eq!(
                pivot_chords(&key, &key, Default::default()).len(),
                7,
                "{key}"
            );
        }
    }

    #[test]
    fn test_relative_keys_share_the_seven_natural_minor_triads() {
        let list = pivot_chords("C major", "A minor", Default::default());
        assert_eq!(chords(&list), ["C", "Dm", "Em", "F", "G", "Am", "Bdim"]);
        assert_eq!(
            not_minor(&list),
            ["C: I bIII", "F: IV bVI", "G: V bVII", "Bdim: viio iio"]
        );
    }

    #[test]
    fn test_the_three_minor_forms() {
        // C minor's melodic ii and IV, harmonic V and vii
        let list = pivot_chords("C major", "C minor", Default::default());
        assert_eq!(chords(&list), ["Dm", "F", "G", "Bdim"]);
        assert_eq!(not_minor(&list), ["F: IV IV", "G: V V", "Bdim: viio viio"]);
    }

    #[test]
    fn test_no_shared_chords() {
        assert!(pivot_chords("C major", "F# major", Default::default()).is_empty());
    }

    #[test]
    fn test_symmetric_spelled_in_the_destination() {
        let keys: Vec<String> = ["C", "G", "E", "F#", "F", "Bb", "Db"]
            .iter()
            .flat_map(|t| [format!("{t} major"), format!("{t} minor")])
            .collect();
        let own: Vec<Vec<String>> = keys
            .iter()
            .map(|k| {
                pivot_chords(k, k, Default::default())
                    .into_iter()
                    .map(|p| p.chord)
                    .collect()
            })
            .collect();
        let pairs = |list: &[PivotChord], swap: bool| {
            let mut pairs: Vec<(Identity, String, String)> = list
                .iter()
                .map(|p| {
                    let (a, b) = if swap {
                        (&p.to, &p.from)
                    } else {
                        (&p.from, &p.to)
                    };
                    (identity(&p.chord), a.clone(), b.clone())
                })
                .collect();
            pairs.sort();
            pairs
        };
        for a in &keys {
            for (j, b) in keys.iter().enumerate() {
                let ab = pivot_chords(a, b, Default::default());
                let ba = pivot_chords(b, a, Default::default());
                assert_eq!(pairs(&ab, false), pairs(&ba, true), "{a} {b}");
                // spelled as in the destination
                for p in &ab {
                    assert!(own[j].contains(&p.chord), "{a} {b}: {}", p.chord);
                }
            }
        }
    }

    #[test]
    fn test_sevenths() {
        let list = pivot_chords("C major", "G major", sevenths());
        assert_eq!(chords(&list), ["Cmaj7", "Em7", "Am7"]);
        assert_eq!(not_minor(&list), ["Cmaj7: Imaj7 IVmaj7"]);
    }

    #[test]
    fn test_chromatic() {
        let list = pivot_chords("C major", "G major", chromatic());
        assert_eq!(chords(&list), ["C", "Em", "G", "Am", "Dm", "F", "D"]);
        assert_eq!(
            not_minor(&list),
            ["C: I IV", "G: V I", "F: IV bVII", "D: V/V V"]
        );
        assert_eq!(
            list[6],
            PivotChord {
                chord: "D".into(),
                from: "V/V".into(),
                to: "V".into(),
                from_source: ChordSource::SecondaryDominant,
                to_source: ChordSource::Diatonic,
            }
        );
        let options = PivotChordsOptions {
            sevenths: true,
            chromatic: true,
        };
        let list = show(&pivot_chords("C major", "G major", options));
        assert!(list.contains(&"D7: V7/V V7".to_string()));
        // borrowed from a mode doesn't count: Gmaj7 isn't a pivot from C
        assert!(!list.contains(&"Gmaj7: Vmaj7 Imaj7".to_string()));
    }

    #[test]
    fn test_invalid() {
        assert!(pivot_chords("nonsense", "C major", Default::default()).is_empty());
        assert!(pivot_chords("C major", "C dorian", Default::default()).is_empty());
        assert!(pivot_chords("C major", "", Default::default()).is_empty());
    }
}
