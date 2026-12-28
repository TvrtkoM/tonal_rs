//! Rank the scales that fit a set of notes and chords.

use std::collections::{HashMap, HashSet};

use crate::chord::get as get_chord;
use crate::pitch_distance::transpose;
use crate::pitch_interval::{Interval, IntoInterval};
use crate::pitch_note::{IntoNote, Note};
use crate::scale_type::get as get_scale_type;

/// A scale ranked by [`rank`].
///
/// ```rust
/// use tonal_rs::scale::{self, RankOptions};
/// let types = RankOptions { types: Some(vec!["major".into()]), ..Default::default() };
/// let ranked = scale::rank(&["C", "E", "G", "Bb"], types);
/// let c_major = ranked.iter().find(|s| s.name == "C major").unwrap();
/// assert_eq!(c_major.matched, 3);
/// assert_eq!(c_major.missing, ["D", "F", "A", "B"]);
/// assert_eq!(c_major.outside, ["Bb"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedScale {
    /// The scale name, like `"F major"`.
    pub name: String,
    /// The tonic pitch class.
    pub tonic: String,
    /// The scale type name, like `"major"`.
    pub kind: String,
    /// How many of the input pitch classes (notes and chord notes) are in
    /// the scale.
    pub matched: u32,
    /// The scale notes not in the input (notes and chord notes), spelled as
    /// in the scale.
    pub missing: Vec<String>,
    /// The input notes (and chord notes) not in the scale, as pitch classes.
    pub outside: Vec<String>,
    /// The input chords with a note outside the scale, as given.
    pub chords_outside: Vec<String>,
}

/// Options for [`rank`].
///
/// ```rust
/// use tonal_rs::scale::{self, RankOptions};
/// let chords = RankOptions {
///     chords: ["Dm7", "G7", "Cmaj7"].map(String::from).to_vec(),
///     ..Default::default()
/// };
/// assert_eq!(scale::rank(&[], chords)[0].name, "C major");
/// ```
#[derive(Debug, Clone, Default)]
pub struct RankOptions {
    /// Chord symbols that the scale should hold, like `["Dm7", "G7", "Cmaj7"]`.
    pub chords: Vec<String>,
    /// The scale types to try. `None` means the common ones: major and minor;
    /// harmonic and melodic minor; the modes and the pentatonics; the blues
    /// scales. `Some(vec![])` means none, which gives no result.
    pub types: Option<Vec<String>>,
    /// The number of results to return; all of them when `None`.
    pub limit: Option<usize>,
}

// The default types, in tiers of commonness.
const TIERS: &[&[&str]] = &[
    &["major", "minor"],
    &["harmonic minor", "melodic minor"],
    &[
        "dorian",
        "phrygian",
        "lydian",
        "mixolydian",
        "locrian",
        "major pentatonic",
        "minor pentatonic",
    ],
    &["major blues", "minor blues"],
];

fn tier_of(kind: &str) -> i32 {
    TIERS
        .iter()
        .position(|tier| tier.contains(&kind))
        .unwrap_or(TIERS.len()) as i32
}

const SHARPS: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const FLATS: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

// A note as a pitch class name and its chroma.
struct Parsed {
    name: String,
    chroma: i32,
}

struct ParsedChord {
    name: String,
    root: i32,
    chromas: Vec<i32>,
}

fn parse(name: &str) -> Option<Parsed> {
    name.into_note().map(|n| Parsed {
        name: n.pc,
        chroma: n.chroma,
    })
}

// The scale notes of a tonic and a list of intervals.
fn scale_notes(tonic: &str, intervals: &[Interval]) -> Vec<Note> {
    let Some(tonic) = tonic.into_note() else {
        return Vec::new();
    };
    intervals
        .iter()
        .filter_map(|ivl| transpose(&tonic, ivl).into_note())
        .collect()
}

// Points for a list that starts or ends on a pitch class.
fn first_last(list: &[i32], pc: i32) -> i32 {
    match (list.first(), list.last()) {
        (Some(&first), Some(&last)) => i32::from(first == pc) + i32::from(last == pc),
        _ => 0,
    }
}

/// Rank the scales that fit a set of notes (and chords), best first: "which
/// scale is this?".
///
/// Every tonic is tried with every type of `types` (by default the common
/// ones: major and minor; harmonic and melodic minor; the modes and the
/// pentatonics; the blues scales). A scale is listed when it holds at least
/// one note or chord. The first difference decides:
///
/// 1. more input notes in the scale (`matched`, by pitch class; the chords'
///    notes count as input notes);
/// 2. more input chords in the scale (every note of the chord);
/// 3. an exact fit: no scale note missing from the input (C D E G A is C
///    major pentatonic before C major);
/// 4. a more common type: major and minor, then harmonic and melodic minor,
///    then the modes and pentatonics, then the blues scales, then any other;
/// 5. evidence of the tonic: the first and the last chord on it, then the
///    chords on it, then the first and the last note on it, then the times
///    it's played, then the chords and the notes on the 5th;
/// 6. the type's order, then the tonic's name.
///
/// The tonic is spelled as an input note or chord root when one has its
/// pitch class, and otherwise as the spelling whose scale has more input
/// notes as written, then fewer accidentals (Bb major, not A# major).
///
/// Returns an empty vector without valid notes or chords.
///
/// ```rust
/// use tonal_rs::scale::{self, RankOptions};
/// let ranked = scale::rank(&["F", "G", "A", "Bb", "C", "D", "E"], RankOptions::default());
/// assert_eq!(ranked[0].name, "F major");
/// assert_eq!(ranked[1].name, "D minor");
///
/// let top = scale::rank(&["C", "D", "E", "G", "A"], RankOptions { limit: Some(1), ..Default::default() });
/// assert_eq!(top[0].name, "C major pentatonic");
/// assert_eq!(top[0].kind, "major pentatonic");
/// assert_eq!(top[0].matched, 5);
/// assert!(top[0].missing.is_empty());
/// ```
pub fn rank(notes: &[&str], options: RankOptions) -> Vec<RankedScale> {
    let input: Vec<Parsed> = notes.iter().filter_map(|n| parse(n)).collect();
    let chords: Vec<ParsedChord> = options
        .chords
        .iter()
        .filter_map(|name| {
            let chord = get_chord(name.as_str())?;
            let root = chord.tonic.as_str().into_note()?.chroma;
            let chromas = chord
                .notes
                .iter()
                .filter_map(|n| n.as_str().into_note().map(|n| n.chroma))
                .collect();
            Some(ParsedChord {
                name: name.clone(),
                root,
                chromas,
            })
        })
        .collect();
    if input.is_empty() && chords.is_empty() {
        return Vec::new();
    }

    // the notes to fit: the input notes and the chords' notes
    let chord_notes: Vec<Parsed> = options
        .chords
        .iter()
        .filter_map(|name| get_chord(name.as_str()))
        .flat_map(|chord| chord.notes)
        .filter_map(|n| parse(&n))
        .collect();
    let pool: Vec<&Parsed> = input.iter().chain(chord_notes.iter()).collect();
    let pcs: HashSet<i32> = pool.iter().map(|n| n.chroma).collect();
    let mut written: HashMap<i32, String> = HashMap::new();
    for n in &input {
        let _ = written.entry(n.chroma).or_insert_with(|| n.name.clone());
    }
    for name in &options.chords {
        if let Some(tonic) = get_chord(name.as_str()).and_then(|c| c.tonic.as_str().into_note()) {
            let _ = written.entry(tonic.chroma).or_insert(tonic.pc);
        }
    }
    let input_names: HashSet<&str> = pool.iter().map(|n| n.name.as_str()).collect();

    // the tonic as written in the input, or the spelling that fits it best
    let spell = |chroma: i32, intervals: &[Interval]| -> String {
        if let Some(given) = written.get(&chroma) {
            return given.clone();
        }
        let mut options: Vec<(&str, usize, i32)> =
            [SHARPS[chroma as usize], FLATS[chroma as usize]]
                .into_iter()
                .map(|tonic| {
                    let scale = scale_notes(tonic, intervals);
                    let same = scale
                        .iter()
                        .filter(|n| input_names.contains(n.pc.as_str()))
                        .count();
                    let acc = scale.iter().map(|n| n.alt.abs()).sum();
                    (tonic, same, acc)
                })
                .collect();
        options.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
        options[0].0.to_string()
    };

    let default_types: Vec<String>;
    let type_names = match &options.types {
        Some(names) => names,
        None => {
            default_types = TIERS
                .iter()
                .flat_map(|t| t.iter().map(|s| s.to_string()))
                .collect();
            &default_types
        }
    };
    let types: Vec<_> = type_names
        .iter()
        .filter_map(|name| get_scale_type(name))
        .collect();

    let input_chromas: Vec<i32> = input.iter().map(|n| n.chroma).collect();
    let chord_roots: Vec<i32> = chords.iter().map(|c| c.root).collect();
    let mut candidates: Vec<(RankedScale, [i32; 11])> = Vec::new();
    for (type_index, kind) in types.iter().enumerate() {
        let intervals: Vec<Interval> = kind
            .intervals
            .iter()
            .filter_map(|ivl| ivl.as_str().into_interval())
            .collect();
        for chroma in 0..12 {
            let tonic = spell(chroma, &intervals);
            let scale = scale_notes(&tonic, &intervals);
            let scale_chromas: HashSet<i32> = scale.iter().map(|n| n.chroma).collect();
            let matched = pcs.iter().filter(|pc| scale_chromas.contains(pc)).count();
            let fits: Vec<bool> = chords
                .iter()
                .map(|c| c.chromas.iter().all(|pc| scale_chromas.contains(pc)))
                .collect();
            let fit_count = fits.iter().filter(|&&f| f).count();
            if matched == 0 && fit_count == 0 {
                continue;
            }
            let fifth = (chroma + 7) % 12;
            let count = |list: &[i32], pc: i32| list.iter().filter(|&&x| x == pc).count() as i32;
            let missing: Vec<String> = scale
                .into_iter()
                .filter(|n| !pcs.contains(&n.chroma))
                .map(|n| n.pc)
                .collect();
            let mut outside: Vec<String> = Vec::new();
            for n in pool.iter().filter(|n| !scale_chromas.contains(&n.chroma)) {
                if !outside.contains(&n.name) {
                    outside.push(n.name.clone());
                }
            }
            let chords_outside = chords
                .iter()
                .zip(&fits)
                .filter(|(_, fit)| !**fit)
                .map(|(c, _)| c.name.clone())
                .collect();
            let key = [
                -(matched as i32),
                -(fit_count as i32),
                i32::from(!missing.is_empty()),
                tier_of(&kind.name),
                -first_last(&chord_roots, chroma),
                -count(&chord_roots, chroma),
                -first_last(&input_chromas, chroma),
                -count(&input_chromas, chroma),
                -count(&chord_roots, fifth),
                -count(&input_chromas, fifth),
                type_index as i32,
            ];
            candidates.push((
                RankedScale {
                    name: format!("{tonic} {}", kind.name),
                    tonic,
                    kind: kind.name.clone(),
                    matched: matched as u32,
                    missing,
                    outside,
                    chords_outside,
                },
                key,
            ));
        }
    }

    candidates.sort_by(|(a, ka), (b, kb)| ka.cmp(kb).then_with(|| a.tonic.cmp(&b.tonic)));
    let limit = options.limit.unwrap_or(candidates.len());
    candidates
        .into_iter()
        .take(limit)
        .map(|(scale, _)| scale)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::get;

    fn names(list: &[RankedScale], n: usize) -> Vec<&str> {
        list.iter().take(n).map(|s| s.name.as_str()).collect()
    }

    fn ranked(notes: &[&str]) -> Vec<RankedScale> {
        rank(notes, RankOptions::default())
    }

    fn with_chords(notes: &[&str], chords: &[&str]) -> Vec<RankedScale> {
        rank(
            notes,
            RankOptions {
                chords: chords.iter().map(|c| c.to_string()).collect(),
                ..Default::default()
            },
        )
    }

    fn with_types(notes: &[&str], types: &[&str]) -> Vec<RankedScale> {
        rank(
            notes,
            RankOptions {
                types: Some(types.iter().map(|t| t.to_string()).collect()),
                ..Default::default()
            },
        )
    }

    fn with_limit(notes: &[&str], limit: usize) -> Vec<RankedScale> {
        rank(
            notes,
            RankOptions {
                limit: Some(limit),
                ..Default::default()
            },
        )
    }

    // A fixed shuffle, so the test doesn't depend on randomness.
    fn shuffle<T: Clone>(list: &[T], seed: u64) -> Vec<T> {
        let mut out = list.to_vec();
        let mut s = seed;
        for i in (1..out.len()).rev() {
            s = (s * 9301 + 49297) % 233280;
            let j = ((s as f64 / 233280.0) * (i + 1) as f64).floor() as usize;
            out.swap(i, j);
        }
        out
    }

    const MAJORS: &str = "C G D A E B F# C# F Bb Eb Ab Db Gb Cb";
    const MODES: [&str; 7] = [
        "major",
        "dorian",
        "phrygian",
        "lydian",
        "mixolydian",
        "minor",
        "locrian",
    ];

    #[test]
    fn test_major_scale_notes() {
        assert_eq!(
            names(&ranked(&["F", "G", "A", "Bb", "C", "D", "E"]), 3),
            // the modes, the last note E first
            ["F major", "D minor", "E locrian"]
        );
        // the notes start and end on D
        assert_eq!(
            ranked(&["D", "E", "F", "G", "A", "Bb", "C", "D"])[0].name,
            "D minor"
        );
        // a mode is never before the major and minor with the same notes
        assert_eq!(
            names(&ranked(&["E", "F", "G", "A", "Bb", "C", "D"]), 3),
            ["D minor", "F major", "E locrian"]
        );
    }

    #[test]
    fn test_every_mode_of_every_major_key() {
        for tonic in MAJORS.split(' ') {
            let major = get(format!("{tonic} major").as_str()).unwrap().notes;
            let relative = format!("{} minor", major[5]);
            let key = format!("{tonic} major");
            for (i, mode) in MODES.iter().enumerate() {
                let notes = get(format!("{} {mode}", major[i]).as_str()).unwrap().notes;
                for seed in 1..=3 {
                    let shuffled = shuffle(&notes, seed + i as u64);
                    let refs: Vec<&str> = shuffled.iter().map(|n| n.as_str()).collect();
                    let list = ranked(&refs);
                    let top = names(&list, 2);
                    assert!(top.contains(&key.as_str()), "{key} {top:?}");
                    assert!(top.contains(&relative.as_str()), "{relative} {top:?}");
                }
                // starting and ending on the major tonic, it's first
                let mut from_tonic: Vec<&str> = major.iter().map(|n| n.as_str()).collect();
                from_tonic.push(tonic);
                assert_eq!(ranked(&from_tonic)[0].name, key);
            }
        }
    }

    #[test]
    fn test_chords() {
        assert_eq!(with_chords(&[], &["Dm7", "G7", "Cmaj7"])[0].name, "C major");
        assert_eq!(
            with_chords(&[], &["Am", "Dm", "E7"])[0].name,
            "A harmonic minor"
        );
        // the chords decide between the relative major and minor
        assert_eq!(
            with_chords(&[], &["Am", "Dm", "Em", "Am"])[0].name,
            "A minor"
        );
        assert_eq!(
            with_chords(&[], &["C", "Am", "F", "G", "C"])[0].name,
            "C major"
        );
        // a chord outside the scale
        let first = &with_chords(&["C", "D", "E"], &["C", "Bb"])[0];
        assert!(first.chords_outside.is_empty());
        let c = rank(
            &["C", "D", "E"],
            RankOptions {
                chords: vec!["C".into(), "Bb".into()],
                types: Some(vec!["major".into()]),
                limit: None,
            },
        );
        let c_major = c.iter().find(|s| s.name == "C major").unwrap();
        assert_eq!(c_major.chords_outside, ["Bb"]);
    }

    #[test]
    fn test_exact_fit_first() {
        assert_eq!(
            names(&ranked(&["C", "D", "E", "G", "A"]), 3),
            ["C major pentatonic", "A minor pentatonic", "C major"]
        );
        assert_eq!(
            names(&ranked(&["A", "C", "D", "Eb", "E", "G"]), 2),
            ["A minor blues", "C major blues"]
        );
    }

    #[test]
    fn test_one_note() {
        assert_eq!(names(&ranked(&["C"]), 2), ["C major", "C minor"]);
        assert_eq!(names(&ranked(&["C4", "C5"]), 2), ["C major", "C minor"]);
    }

    #[test]
    fn test_spelling() {
        let flats = ranked(&["Bb", "Eb", "F"]);
        assert!(flats.iter().all(|s| !s.name.contains('#')));
        assert_eq!(names(&flats, 2), ["Bb major", "Bb minor"]);
        let sharps = ranked(&["F#", "C#", "G#"]);
        assert!(sharps.iter().all(|s| !s.tonic.contains('b')));
        assert_eq!(sharps[0].name, "F# major");
    }

    #[test]
    fn test_the_result() {
        assert_eq!(
            with_limit(&["C", "D", "E", "G", "A"], 1),
            [RankedScale {
                name: "C major pentatonic".into(),
                tonic: "C".into(),
                kind: "major pentatonic".into(),
                matched: 5,
                missing: vec![],
                outside: vec![],
                chords_outside: vec![],
            }]
        );
        let list = with_types(&["C", "E", "G", "Bb"], &["major"]);
        let c_major = list.iter().find(|s| s.name == "C major").unwrap();
        assert_eq!(c_major.matched, 3);
        assert_eq!(c_major.missing, ["D", "F", "A", "B"]);
        assert_eq!(c_major.outside, ["Bb"]);
    }

    #[test]
    fn test_types_and_limit() {
        assert_eq!(
            names(
                &with_types(&["D", "E", "F", "G", "A", "B", "C"], &["dorian"]),
                1
            ),
            ["D dorian"]
        );
        // a type that isn't in the default tiers comes after them
        let list = with_types(
            &["C", "Db", "E", "F", "G", "Ab", "B"],
            &["double harmonic major", "major"],
        );
        assert_eq!(list[0].name, "C double harmonic major");
        assert_eq!(with_limit(&["C"], 3).len(), 3);
        assert!(with_limit(&["C"], 0).is_empty());
    }

    #[test]
    fn test_same_arguments_same_result() {
        let notes = ["E", "G", "B", "D", "F#"];
        assert_eq!(ranked(&notes), ranked(&notes));
    }

    #[test]
    fn test_first_of_a_major_ninth() {
        assert_eq!(ranked(&["C", "E", "G", "B", "D"])[0].name, "C major");
    }

    #[test]
    fn test_invalid() {
        assert!(ranked(&[]).is_empty());
        assert!(ranked(&["nonsense"]).is_empty());
        assert!(with_chords(&[], &["nonsense"]).is_empty());
        assert!(with_types(&["C"], &["nonsense"]).is_empty());
        // no types at all, not the common ones
        assert!(with_types(&["C"], &[]).is_empty());
    }
}
