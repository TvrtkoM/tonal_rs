//! Detect chord names from a set of notes.
//!
//! [`detect`] returns the chord symbols that a group of notes spells, best
//! first: names over the bass, then inversions (as slash chords), then chords
//! without their fifth (`"Cmaj7no5"`), then unusual readings. Every name
//! parses back with [`chord::get`](crate::chord::get). Pass [`DetectOptions`]
//! to assume a perfect fifth, leave out chords without their fifth, or
//! exclude chord types.

use crate::{
    chord_type::{ChordType, all},
    pcset::{IntoPcset, modes},
    pitch_distance::transpose,
    pitch_note::{IntoNote, Note},
};

#[derive(Debug, Clone, PartialEq)]
struct FoundChord {
    weight: f64,
    name: String,
}

struct NamedSet {
    pc_to_name: [Option<String>; 12],
}

impl NamedSet {
    fn from(notes: &[&str]) -> Self {
        let mut arr: [Option<String>; 12] = Default::default();
        for n in notes {
            let Some(note) = n.into_note() else {
                continue;
            };
            if let Some(slot) = arr.get_mut(note.chroma as usize) {
                let _ = slot.get_or_insert(note.name);
            }
        }
        Self { pc_to_name: arr }
    }

    fn get(&self, chroma: usize) -> Option<&String> {
        self.pc_to_name.get(chroma)?.as_ref()
    }
}

// The intervals of a chord type within an octave ("13m" is "6m")
fn simple_intervals(chord_type: &ChordType) -> Vec<String> {
    chord_type
        .intervals
        .iter()
        .map(|name| {
            let digits = name.chars().take_while(char::is_ascii_digit).count();
            let num: i32 = name[..digits].parse().unwrap_or(1);
            format!("{}{}", (num - 1) % 7 + 1, &name[digits..])
        })
        .collect()
}

// A chord type that is rarely the name of its notes, adapted from sharp11's
// "reasonable" test:
//
// - No perfect fifth, unless the name states an altered one (a diminished
//   fifth with a minor third or a seventh, an augmented fifth without a minor
//   third) or it's a dominant chord without its fifth (C7no5, C7b13).
//   E G C is C/E, not Em#5; C F Bb Eb is F7sus4/C, not Cquartal.
// - A fifth, a minor third and a minor sixth: E G B C is Cmaj7/E, not Emb6.
// - A sixth with an added fourth and no seventh.
// - A diminished seventh with a major seventh: C Eb Gb A B is B7b9/C, not
//   Co7M7.
fn is_unusual(chord_type: &ChordType) -> bool {
    let ivls = simple_intervals(chord_type);
    let has = |ivl: &str| ivls.iter().any(|i| i == ivl);
    let third = has("3M") || has("3m");
    let seventh = has("7M") || has("7m");
    let altered_fifth = (has("5d") && (has("3m") || seventh)) || (has("5A") && !has("3m"));
    let dominant = has("3M") && has("7m");
    (!has("5P") && !altered_fifth && !dominant)
        || ((has("5P") || has("5d")) && has("3m") && has("6m"))
        || (third && !seventh && has("6M") && has("4P"))
        || (has("5d") && has("6M") && has("7M"))
}

// 3m 000100000000
// 3M 000010000000
const ANY_THIRD: u16 = 384;

// 5P 000000010000
const PERFECT_FIFTH: u16 = 16;

// 5d 000000100000
// 5A 000000001000
const NON_PERFECT_FIFTH: u16 = 40;

const ANY_SEVENTH: u16 = 3;

fn has_any_third(chroma_number: u16) -> bool {
    (chroma_number & ANY_THIRD) != 0
}

fn has_perfect_fifth(chroma_number: u16) -> bool {
    (chroma_number & PERFECT_FIFTH) != 0
}

fn has_any_seventh(chroma_number: u16) -> bool {
    (chroma_number & ANY_SEVENTH) != 0
}

fn has_non_perfect_fifth(chroma_number: u16) -> bool {
    (chroma_number & NON_PERFECT_FIFTH) != 0
}

fn has_any_third_and_perfect_fifth_and_any_seventh(chord_type: &ChordType) -> bool {
    let chroma_num = chord_type.set_num as u16;
    has_any_third(chroma_num) && has_perfect_fifth(chroma_num) && has_any_seventh(chroma_num)
}

fn with_perfect_fifth(chroma: &str) -> Option<String> {
    let chroma_num = chroma.pcset_num() as u16;
    if has_non_perfect_fifth(chroma_num) {
        Some(chroma.to_string())
    } else {
        ((chroma_num | PERFECT_FIFTH) as i32).pcset_chroma()
    }
}

fn add_perfect_fifth(chroma: &str) -> Option<String> {
    ((chroma.pcset_num() as u16 | PERFECT_FIFTH) as i32).pcset_chroma()
}

// A reading without its perfect fifth goes after the inversions that have
// every note, and before the unusual readings
const NO_FIFTH: f64 = 0.4;

/// Options for [`detect`].
///
/// ```rust
/// use tonal_rs::chord_detect::{self, DetectOptions};
/// let options = DetectOptions { exclude: vec!["quartal".to_string()], ..Default::default() };
/// assert_eq!(
///     chord_detect::detect(&["C", "F", "Bb", "Eb"], options),
///     ["F7sus4/C", "Bbsus24/C", "Cm7add11no5"],
/// );
/// ```
#[derive(Debug, Clone)]
pub struct DetectOptions {
    /// Name chords whose fifth is missing as if they had it, without `no5`:
    /// `["D", "F", "C"]` is `Dm7`.
    pub assume_perfect_fifth: bool,
    /// Find chords with a third and a seventh whose perfect fifth is missing,
    /// named with `no5` (`["C", "E", "B"]` is `Cmaj7no5`). Default `true`.
    pub missing_fifth: bool,
    /// Chord types to leave out, by name or alias: `["quartal", "m#5"]`.
    pub exclude: Vec<String>,
}

impl Default for DetectOptions {
    /// Every option off or empty, except `missing_fifth`, which is `true`.
    ///
    /// ```rust
    /// use tonal_rs::chord_detect::DetectOptions;
    /// let options = DetectOptions::default();
    /// assert!(options.missing_fifth);
    /// assert!(!options.assume_perfect_fifth);
    /// assert!(options.exclude.is_empty());
    /// ```
    fn default() -> Self {
        Self {
            assume_perfect_fifth: false,
            missing_fifth: true,
            exclude: Vec::new(),
        }
    }
}

fn find_matches(notes: &[&str], weight: f64, options: &DetectOptions) -> Vec<FoundChord> {
    let Some(tonic) = notes.first() else {
        return Vec::new();
    };
    let Some(tonic_chroma) = tonic.into_note().map(|n| n.chroma) else {
        return Vec::new();
    };
    let named_set = NamedSet::from(notes);
    // every rotation is tested, to find the root of each reading
    let all_modes = modes(notes, false);

    let is_excluded = |chord_type: &ChordType| {
        options
            .exclude
            .iter()
            .any(|t| *t == chord_type.name || chord_type.aliases.contains(t))
    };

    let mut found: Vec<FoundChord> = Vec::new();
    let es = String::new();

    let mut add =
        |mut chord_types: Vec<&ChordType>, index: usize, reading_weight: f64, suffix: &str| {
            // Types with the same notes but other spellings: the type that
            // spells more of the given notes goes first (Eb G B D is
            // Ebmaj7#5, not EbM7b6)
            let base_note = named_set.get(index).unwrap_or(&es);
            let spelled = |chord_type: &ChordType| {
                chord_type
                    .intervals
                    .iter()
                    .filter(|ivl| {
                        let note = transpose(base_note.as_str(), ivl.as_str());
                        notes.contains(&note.as_str())
                    })
                    .count()
            };
            chord_types.sort_by_key(|t| std::cmp::Reverse(spelled(t)));

            // Unusual readings go after the others, inversions included,
            // unless the same notes over the same root have a usual name too
            let rarity = if chord_types.iter().all(|t| is_unusual(t)) {
                0.1
            } else {
                1.0
            };

            let is_inversion = index != tonic_chroma as usize;
            for chord_type in chord_types {
                let alias = chord_type.aliases.first().unwrap_or(&es);
                if is_inversion {
                    found.push(FoundChord {
                        weight: 0.5 * rarity * reading_weight,
                        name: format!("{base_note}{alias}{suffix}/{tonic}"),
                    });
                } else {
                    found.push(FoundChord {
                        weight: rarity * reading_weight,
                        name: format!("{base_note}{alias}{suffix}"),
                    });
                }
            }
        };

    for (index, mode) in all_modes.iter().enumerate() {
        let mode_with_perfect_fifth = options
            .assume_perfect_fifth
            .then(|| with_perfect_fifth(mode))
            .flatten();

        // some chords could have the same chroma but different interval spelling
        let chord_types: Vec<&ChordType> = all()
            .iter()
            .filter(|&ct| {
                if is_excluded(ct) {
                    return false;
                }
                if options.assume_perfect_fifth
                    && has_any_third_and_perfect_fifth_and_any_seventh(ct)
                {
                    return mode_with_perfect_fifth.as_ref() == Some(&ct.chroma);
                }
                ct.chroma == *mode
            })
            .collect();
        let no_match = chord_types.is_empty();

        add(chord_types, index, weight, "");

        // A chord with a third and a seventh is often played without its
        // perfect fifth: C E B is Cmaj7no5. Notes with a name of their own
        // keep it
        if options.missing_fifth && !options.assume_perfect_fifth && no_match {
            let fifth = add_perfect_fifth(mode);
            let without_fifth: Vec<&ChordType> = all()
                .iter()
                .filter(|&ct| {
                    !is_excluded(ct)
                        && has_any_third_and_perfect_fifth_and_any_seventh(ct)
                        && fifth.as_ref() == Some(&ct.chroma)
                })
                .collect();
            add(without_fifth, index, NO_FIFTH * weight, "no5");
        }
    }

    found
}

// The notes as pitch classes, with the bass first: the lowest note when
// every note has an octave, the first note otherwise
fn bass_first(source: &[&str]) -> Vec<String> {
    let valid: Vec<Note> = source.iter().filter_map(|s| s.into_note()).collect();
    let with_octaves = valid.iter().all(|n| n.oct.is_some());
    let lowest = if with_octaves {
        valid.iter().enumerate().fold(
            0,
            |low, (i, n)| if n.height < valid[low].height { i } else { low },
        )
    } else {
        0
    };
    let mut notes = Vec::with_capacity(valid.len());
    if let Some(bass) = valid.get(lowest) {
        notes.push(bass.pc.clone());
    }
    notes.extend(
        valid
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != lowest)
            .map(|(_, n)| n.pc.clone()),
    );
    notes
}

/// Detect the chord symbols that have the notes of a list, best first.
///
/// Returns an empty vector if no chord matches or no note is valid.
///
/// The first note is the bass, or the lowest note if every note has an
/// octave. Names over the bass come first, then inversions (`"CM/E"`), then
/// chords without their fifth (`"Cmaj7no5"`), then unusual readings (`Em#5`
/// for `E G C`). Among names with the same notes and root, the one whose
/// intervals spell the given notes comes first.
///
/// A chord with a third and a seventh can miss its perfect fifth: when the
/// notes over a root have no name of their own, they're named after the chord
/// with the fifth added, with `no5`. Every name parses back with
/// [`chord::get`](crate::chord::get).
///
/// See [`DetectOptions`] to name those chords without `no5`
/// (`assume_perfect_fifth`), leave them out (`missing_fifth: false`), or
/// leave out chord types (`exclude`).
///
/// ```rust
/// use tonal_rs::chord_detect::{self, DetectOptions};
/// assert_eq!(chord_detect::detect(&["D", "F#", "A", "C"], DetectOptions::default()), ["D7"]);
/// assert_eq!(chord_detect::detect(&["E4", "G4", "C5"], DetectOptions::default()), ["CM/E", "Em#5"]);
/// assert_eq!(chord_detect::detect(&["C", "E", "B"], DetectOptions::default()), ["Cmaj7no5"]);
/// let options = DetectOptions { assume_perfect_fifth: true, ..Default::default() };
/// assert_eq!(chord_detect::detect(&["C", "E", "B"], options), ["Cmaj7"]);
/// ```
pub fn detect(source: &[&str], options: DetectOptions) -> Vec<String> {
    let notes = bass_first(source);
    if notes.is_empty() {
        return Vec::new();
    }
    let notes: Vec<&str> = notes.iter().map(String::as_str).collect();

    let mut found = find_matches(&notes, 1.0, &options);
    found.retain(|c| c.weight != 0.0);
    found.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    found.into_iter().map(|c| c.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord;

    fn detect_default(source: &[&str]) -> Vec<String> {
        detect(source, DetectOptions::default())
    }

    fn detect_pf(source: &[&str], assume_perfect_fifth: bool) -> Vec<String> {
        detect(
            source,
            DetectOptions {
                assume_perfect_fifth,
                ..Default::default()
            },
        )
    }

    fn without(exclude: &[&str], missing_fifth: bool) -> DetectOptions {
        DetectOptions {
            exclude: exclude.iter().map(|s| s.to_string()).collect(),
            missing_fifth,
            ..Default::default()
        }
    }

    #[test]
    fn test_detect() {
        assert_eq!(detect_default(&["D", "F#", "A", "C"]), ["D7"]);
        assert_eq!(detect_default(&["F#", "A", "C", "D"]), ["D7/F#"]);
        assert_eq!(detect_default(&["A", "C", "D", "F#"]), ["D7/A"]);
        assert_eq!(detect_default(&["E", "G#", "B", "C#"]), ["E6", "C#m7/E"]);
    }

    #[test]
    fn test_assume_perfect_fifth() {
        assert_eq!(detect_pf(&["D", "F", "C"], true), ["Dm7"]);
        assert_eq!(detect_pf(&["D", "F", "C"], false), ["Dm7no5"]);
        assert_eq!(detect_pf(&["D", "F", "A", "C"], true), ["Dm7", "F6/D"]);
        assert_eq!(detect_pf(&["D", "F", "A", "C"], false), ["Dm7", "F6/D"]);
        assert_eq!(detect_pf(&["D", "F", "Ab", "C"], true), ["Dm7b5", "Fm6/D"]);
    }

    #[test]
    fn test_chords_without_their_fifth() {
        assert_eq!(detect_default(&["C", "E", "B"]), ["Cmaj7no5"]);
        assert_eq!(detect_default(&["C", "Eb", "Bb"]), ["Cm7no5"]);
        assert_eq!(detect_default(&["C", "Eb", "Bb", "D"]), ["Cm9no5"]);
        assert_eq!(detect_default(&["C", "E", "B", "D"]), ["Cmaj9no5"]);
        assert_eq!(detect_default(&["C", "Eb", "B"]), ["CmMaj7no5"]);
        assert_eq!(detect_default(&["E", "C", "B"]), ["Cmaj7no5/E"]);
        // listed types without fifth keep their name
        assert_eq!(detect_default(&["C", "E", "Bb"]), ["C7no5"]);
        assert_eq!(detect_default(&["C", "E", "Bb", "D"]), ["C9no5"]);
        // notes with a name of their own over a root don't get one without fifth
        assert_eq!(
            detect_default(&["C", "E", "G#", "Bb"]),
            ["C7#5", "C7b13", "G#M#5add9/C"]
        );
        // they go after inversions with every note
        assert_eq!(
            detect(&["C", "F", "Bb", "Eb"], without(&["quartal"], true)),
            ["F7sus4/C", "Bbsus24/C", "Cm7add11no5"]
        );
        // triads and chords without seventh need their fifth
        assert!(detect_default(&["C", "E"]).is_empty());
        assert!(detect_default(&["C", "E", "D"]).is_empty());
    }

    #[test]
    fn test_missing_fifth_false_only_names_listed_types() {
        assert!(detect(&["C", "E", "B"], without(&[], false)).is_empty());
        assert_eq!(detect(&["C", "E", "Bb"], without(&[], false)), ["C7no5"]);
        assert_eq!(detect(&["C", "E", "B"], without(&[], true)), ["Cmaj7no5"]);
    }

    #[test]
    fn test_regression_detect_aug() {
        assert_eq!(
            detect_default(&["C", "E", "G#"]),
            ["Caug", "Eaug/C", "G#aug/C"]
        );
    }

    #[test]
    fn test_the_lowest_note_is_the_bass_when_every_note_has_an_octave() {
        let notes = ["F3", "A3", "C4"];
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in orders {
            assert_eq!(detect_default(&order.map(|i| notes[i])), ["FM", "Am#5/F"]);
        }
        assert_eq!(detect_default(&["A3", "C4", "F3"]), ["FM", "Am#5/F"]);
        // without octaves (or with some missing), the first note is the bass
        assert_eq!(detect_default(&["A", "C", "F"]), ["FM/A", "Am#5"]);
        assert_eq!(detect_default(&["A3", "C4", "F"]), ["FM/A", "Am#5"]);
    }

    #[test]
    fn test_unusual_readings_go_after_inversions() {
        assert_eq!(detect_default(&["E4", "G4", "C5"]), ["CM/E", "Em#5"]);
        assert_eq!(detect_default(&["E", "G", "B", "C"]), ["Cmaj7/E", "Emb6"]);
        assert_eq!(
            detect_default(&["C", "F", "Bb", "Eb"]),
            ["F7sus4/C", "Bbsus24/C", "Cquartal"]
        );
        assert_eq!(
            detect_default(&["C", "D", "G", "A"]),
            ["D7sus4/C", "Gsus24/C", "Aquartal/C"]
        );
        assert_eq!(
            detect_default(&["C", "Eb", "Gb", "A", "B"]),
            ["B7b9/C", "Co7M7"]
        );
        // dominant chords without fifth are usual
        assert_eq!(detect_default(&["C", "E", "Bb", "D", "A"])[0], "C13no5");
    }

    #[test]
    fn test_names_that_parse_back() {
        assert_eq!(detect_default(&["C", "F", "G", "Bb", "Db"])[0], "C7b9sus4");
        assert_eq!(detect_default(&["Eb", "G", "B", "C"]), ["CmMaj7/Eb"]);
    }

    #[test]
    fn test_the_name_that_spells_the_notes_goes_first() {
        assert_eq!(detect_default(&["Eb", "G", "B", "D"])[0], "Ebmaj7#5");
        assert_eq!(detect_default(&["Eb", "G", "Cb", "D"])[0], "EbM7b6");
        assert_eq!(detect_default(&["C", "E", "Ab", "Bb"])[0], "C7b13");
        assert_eq!(detect_default(&["C", "E", "G#", "Bb"])[0], "C7#5");
    }

    #[test]
    fn test_exclude_chord_types() {
        assert_eq!(
            detect(&["C", "F", "Bb", "Eb"], without(&["quartal"], false)),
            ["F7sus4/C", "Bbsus24/C"]
        );
        assert_eq!(
            detect(&["C", "F", "Bb", "Eb"], without(&["4"], false)),
            ["F7sus4/C", "Bbsus24/C"]
        );
        assert_eq!(
            detect(&["E", "G", "C"], without(&["minor augmented"], true)),
            ["CM/E"]
        );
    }

    #[test]
    fn test_edge_cases() {
        assert_eq!(detect_default(&[]), Vec::<String>::new());
        assert_eq!(detect_default(&["x", "y"]), Vec::<String>::new());
    }

    fn tonics() -> Vec<String> {
        "CDEFGAB"
            .chars()
            .flat_map(|l| [format!("{l}b"), l.to_string(), format!("{l}#")])
            .collect()
    }

    fn chroma(notes: &[String]) -> Vec<i32> {
        let mut c: Vec<i32> = notes
            .iter()
            .filter_map(|n| n.as_str().into_note().map(|n| n.chroma))
            .collect();
        c.sort_unstable();
        c.dedup();
        c
    }

    fn note_chroma(name: &str) -> Option<i32> {
        name.into_note().map(|n| n.chroma)
    }

    // Every chord type, tonic and inversion: slow in a debug build
    #[test]
    fn test_every_name_detect_finds_parses_back_to_its_notes_and_bass() {
        for t in all() {
            for tonic in tonics() {
                let notes = chord::get_chord(&t.aliases[0], Some(&tonic), None)
                    .unwrap()
                    .parts()
                    .notes
                    .to_vec();
                for i in 0..notes.len() {
                    let mut inversion = notes[i..].to_vec();
                    inversion.extend_from_slice(&notes[..i]);
                    let refs: Vec<&str> = inversion.iter().map(String::as_str).collect();
                    for name in detect_default(&refs) {
                        let c = chord::get(name.as_str()).unwrap_or_else(|| panic!("{name}"));
                        let p = c.parts();
                        assert_eq!(chroma(p.notes), chroma(&inversion), "{name}");
                        let bass = if p.bass.is_empty() { p.tonic } else { p.bass };
                        assert_eq!(note_chroma(bass), note_chroma(&inversion[0]), "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_every_chord_without_its_fifth_is_detected_and_parses_back() {
        let types = all().iter().filter(|t| {
            let has = |ivls: &[&str]| t.intervals.iter().any(|i| ivls.contains(&i.as_str()));
            has(&["5P"]) && has(&["3m", "3M"]) && has(&["7m", "7M"])
        });
        for t in types {
            for tonic in tonics() {
                let notes = chord::get_chord(&t.aliases[0], Some(&tonic), None)
                    .unwrap()
                    .parts()
                    .notes
                    .to_vec();
                let without_fifth: Vec<String> = notes
                    .iter()
                    .zip(&t.intervals)
                    .filter(|(_, ivl)| *ivl != "5P")
                    .map(|(n, _)| n.clone())
                    .collect();
                let refs: Vec<&str> = without_fifth.iter().map(String::as_str).collect();
                let names = detect_default(&refs);
                assert!(!names.is_empty(), "{tonic}{}", t.aliases[0]);
                for name in names {
                    let c = chord::get(name.as_str()).unwrap_or_else(|| panic!("{name}"));
                    let p = c.parts();
                    assert_eq!(chroma(p.notes), chroma(&without_fifth), "{name}");
                    let bass = if p.bass.is_empty() { p.tonic } else { p.bass };
                    assert_eq!(note_chroma(bass), note_chroma(&tonic), "{name}");
                }
            }
        }
        assert_eq!(detect_default(&["C", "Eb", "Bb", "D"]), ["Cm9no5"]);
        assert_eq!(chord::notes("Cm9no5", None), ["C", "Eb", "Bb", "D"]);
    }

    #[test]
    fn test_only_unusual_types_go_after_other_readings() {
        // In root position, a chord type loses first place only when its
        // reading is unusual. A change to the chord types or to the rule that
        // changes this list should be deliberate.
        let tonics = tonics();
        let mut demoted: Vec<&str> = all()
            .iter()
            .map(|t| t.aliases[0].as_str())
            .filter(|alias| {
                tonics.iter().any(|tonic| {
                    let notes = chord::get_chord(alias, Some(tonic), None)
                        .unwrap()
                        .parts()
                        .notes
                        .to_vec();
                    let refs: Vec<&str> = notes.iter().map(String::as_str).collect();
                    let first = detect_default(&refs).into_iter().next().unwrap_or_default();
                    match chord::get(first.as_str()) {
                        Some(c) => c.parts().tonic != tonic || !c.parts().bass.is_empty(),
                        None => true,
                    }
                })
            })
            .collect();
        demoted.sort_unstable();
        assert_eq!(
            demoted,
            "m#5 m11A m7#5 m7b6 m9b6 mMaj7b6 mMaj9b6 mb6 mb6b9 o7M7 quartal"
                .split(' ')
                .collect::<Vec<_>>()
        );
    }
}
