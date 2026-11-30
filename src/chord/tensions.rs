//! The tensions of a chord and the pitch classes that clash with it.

use std::collections::HashSet;

use super::degrees::degree_to_interval;
use crate::interval::semitones;

/// The tensions of a chord by its 3rd, 5th and 7th, before removing the ones
/// the chord already says (see [`tensions_of`]).
///
/// Sources, both read on the books' pages:
///
/// - Ted Pease, *Jazz Composition: Theory and Practice*, "Available Tensions by
///   Chord Type", p. xv.
/// - John Novello, *The Contemporary Keyboardist*, "Tension Chart", example 5B,
///   p. 96.
///
/// They agree on the dominant 7th, maj7, mMaj7, augmented 7th and dim7 (a
/// whole step above each chord tone). Tensions marked "rare" (Pease) or "used
/// less often" (Novello, circled) are left out. Where they differ:
///
/// - 6 and m6: the major 7th is Pease's "special situation"; Novello leaves it
///   out (and circles #11 on m6, left out).
/// - m7: 9 and 11. Pease takes b9, b13 and 13 from the mode (Phrygian, Aeolian,
///   Dorian) and Novello circles the 13, so they come from a scale.
/// - m7b5: Novello circles b9; the 9 is in both.
/// - 7sus4: neither table has a row; the b9 is Mark Levine's susb9 (*The Jazz
///   Piano Book*, ch. 9).
pub(crate) fn base_tensions(formula: &[String]) -> &'static [&'static str] {
    let has = |degrees: &[&str]| degrees.iter().any(|d| formula.iter().any(|f| f == d));
    if has(&["b3"]) {
        if has(&["b5"]) && has(&["bb7"]) {
            &["9", "11", "b13", "7"]
        } else if has(&["b5"]) {
            &["9", "11", "b13"]
        } else if has(&["7"]) {
            &["9", "11", "13"]
        } else if has(&["6"]) {
            &["9", "11", "7"]
        } else {
            &["9", "11"]
        }
    } else if has(&["3"]) {
        if has(&["b7"]) && has(&["#5"]) {
            &["9", "#11"]
        } else if has(&["b7"]) {
            &["b9", "9", "#9", "#11", "b13", "13"]
        } else if has(&["#5"]) {
            &["9", "#11"]
        } else if has(&["6"]) {
            &["9", "#11", "7"]
        } else {
            &["9", "#11", "13"]
        }
    } else if has(&["b7"]) {
        &["b9", "9", "13"]
    } else {
        &["9", "11", "13"]
    }
}

/// The pitch class of a degree name, from the root (0 to 11), or -1.
pub(crate) fn degree_pc(degree: &str) -> i32 {
    semitones(&degree_to_interval(degree)).map_or(-1, |s| s.rem_euclid(12))
}

/// The tensions of a chord from its formula: the base tensions without the
/// ones the chord already says.
pub(crate) fn tensions_of(formula: &[String]) -> Vec<String> {
    if formula.is_empty() {
        return vec![];
    }
    let tones: HashSet<i32> = formula.iter().map(|d| degree_pc(d)).collect();
    let has = |d: &str| formula.iter().any(|f| f == d);
    let major = has("3");
    base_tensions(formula)
        .iter()
        .filter(|&&t| {
            // 1. the pitch class of a chord tone
            if tones.contains(&degree_pc(t)) {
                return false;
            }
            // 2. over a major 3rd, the 9 and its alterations exclude each other
            if major && t == "9" && (has("b9") || has("#9")) {
                return false;
            }
            if major && (t == "b9" || t == "#9") && has("9") {
                return false;
            }
            // 3. the 13 and the b13 exclude each other
            !(t == "b13" && has("13") || t == "13" && has("b13"))
        })
        .map(|t| t.to_string())
        .collect()
}

/// The pitch classes (from the root) that are another form of a chord's 3rd,
/// 5th or 7th: the slots the chord fills.
pub(crate) fn slot_pcs(formula: &[String]) -> HashSet<i32> {
    let has = |degrees: &[&str]| degrees.iter().any(|d| formula.iter().any(|f| f == d));
    let mut pcs = vec![];
    if has(&["b3", "3"]) {
        pcs.extend([3, 4]);
    }
    if has(&["b5", "5", "#5"]) {
        pcs.extend([6, 7, 8]);
    }
    if has(&["bb7"]) {
        pcs.extend([9, 10, 11]);
    } else if has(&["b7", "7"]) {
        pcs.extend([10, 11]);
    }
    pcs.into_iter().collect()
}

/// A note (pitch class from the root) that clashes with a chord: a half step
/// above a chord tone, or another form of its 3rd, 5th or 7th, unless it's a
/// tension. Chord tones never clash.
pub(crate) fn clashes(
    pc: i32,
    tones: &HashSet<i32>,
    slots: &HashSet<i32>,
    tensions: &HashSet<i32>,
) -> bool {
    if tones.contains(&pc) || tensions.contains(&pc) {
        return false;
    }
    tones.contains(&((pc + 11) % 12)) || slots.contains(&pc)
}

/// The common chord scales, in the order they are preferred: the modes of
/// major, melodic minor and harmonic minor, the two diminished scales and
/// whole tone.
#[rustfmt::skip]
pub(crate) const COMMON_CHORD_SCALES: &[&str] = &[
    "major", "dorian", "phrygian", "lydian", "mixolydian", "aeolian", "locrian",
    "melodic minor", "dorian b2", "lydian augmented", "lydian dominant", "mixolydian b6",
    "locrian #2", "altered",
    "harmonic minor", "locrian 6", "major augmented", "dorian #4", "phrygian dominant",
    "lydian #9", "ultralocrian",
    "whole-half diminished", "half-whole diminished", "whole tone",
];

/// The pitch classes of a chroma (`"101011010101"`), rotated by `from`.
pub(crate) fn chroma_pcs(chroma: &str, from: i32) -> Vec<i32> {
    chroma
        .chars()
        .enumerate()
        .filter(|&(_, c)| c == '1')
        .map(|(i, _)| (i as i32 - from).rem_euclid(12))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn test_tensions_of() {
        assert_eq!(tensions_of(&w("1 3 5 b7")), w("b9 9 #9 #11 b13 13"));
        assert_eq!(tensions_of(&w("1 3 5 b7 9 13")), w("#11"));
        assert_eq!(tensions_of(&[]), Vec::<String>::new());
    }

    #[test]
    fn test_degree_pc() {
        assert_eq!(degree_pc("b9"), 1);
        assert_eq!(degree_pc("13"), 9);
        assert_eq!(degree_pc("x"), -1);
    }

    #[test]
    fn test_clashes() {
        let f = w("1 3 5 7");
        let tones: HashSet<i32> = f.iter().map(|d| degree_pc(d)).collect();
        let slots = slot_pcs(&f);
        let tensions: HashSet<i32> = [2, 6, 9].into();
        assert!(clashes(5, &tones, &slots, &tensions));
        assert!(clashes(10, &tones, &slots, &tensions));
        assert!(!clashes(6, &tones, &slots, &tensions));
        assert!(!clashes(4, &tones, &slots, &tensions));
    }

    #[test]
    fn test_chroma_pcs() {
        assert_eq!(chroma_pcs("101011010101", 0), [0, 2, 4, 5, 7, 9, 11]);
        assert_eq!(chroma_pcs("101011010101", 2), [10, 0, 2, 3, 5, 7, 9]);
    }

    use crate::chord::{
        ChordScaleOptions, ClassifyOptions, NoteClass, chord_scale, chord_scales, classify, get,
        note_of, tensions,
    };
    use crate::chord_type::all as chord_types;
    use crate::pitch_note::note;

    fn pc(name: &str) -> i32 {
        note(name).map_or(-1, |n| n.chroma)
    }

    #[test]
    fn test_tensions_by_third_fifth_and_seventh() {
        assert_eq!(tensions("C7"), w("b9 9 #9 #11 b13 13"));
        assert_eq!(tensions("Cmaj7"), w("9 #11 13"));
        assert_eq!(tensions("C"), w("9 #11 13"));
        assert_eq!(tensions("C6"), w("9 #11 7"));
        assert_eq!(tensions("Caug"), w("9 #11"));
        assert_eq!(tensions("C7#5"), w("9 #11"));
        assert_eq!(tensions("C7sus4"), w("b9 9 13"));
        assert_eq!(tensions("CmMaj7"), w("9 11 13"));
        assert_eq!(tensions("Cm6"), w("9 11 7"));
        assert_eq!(tensions("Cm7"), w("9 11"));
        assert_eq!(tensions("Cm"), w("9 11"));
        assert_eq!(tensions("Cm7b5"), w("9 11 b13"));
        assert_eq!(tensions("Cdim7"), w("9 11 b13 7"));
        assert_eq!(tensions("C5"), w("9 11 13"));
    }

    #[test]
    fn test_tensions_without_what_the_chord_says() {
        assert_eq!(tensions("C9"), w("#11 b13 13"));
        assert_eq!(tensions("C13"), w("#11"));
        assert_eq!(tensions("C7b9"), w("#9 #11 b13 13"));
        assert_eq!(tensions("C7#9b13"), w("b9 #11"));
        assert_eq!(tensions("C7b5"), w("b9 9 #9 b13 13"));
        assert_eq!(tensions("Cmaj7#11"), w("9 13"));
        assert_eq!(tensions("C6/9"), w("#11 7"));
    }

    #[test]
    fn test_tensions_types_slash_and_invalid() {
        assert_eq!(tensions("m7"), w("9 11"));
        assert_eq!(tensions("Cmaj7/E"), w("9 #11 13"));
        assert!(tensions("nonsense").is_empty());
        assert!(tensions("").is_empty());
    }

    #[test]
    fn test_no_tension_is_a_chord_tone() {
        for t in chord_types() {
            let symbol = format!("C{}", t.aliases[0]);
            let tones: Vec<i32> = get(symbol.as_str())
                .unwrap()
                .notes
                .iter()
                .map(|n| pc(n))
                .collect();
            for tension in tensions(symbol.as_str()) {
                let n = note_of(symbol.as_str(), &tension);
                assert!(!tones.contains(&pc(&n)), "{tension} of {symbol}");
            }
        }
    }

    #[test]
    fn test_classify_without_context() {
        use NoteClass::*;
        let c = |chord: &str, n: &str| classify(chord, n, ClassifyOptions::default());
        assert_eq!(c("Cmaj7", "E"), Some(ChordTone));
        assert_eq!(c("Cmaj7", "D"), Some(Tension));
        assert_eq!(c("Cmaj7", "F#"), Some(Tension));
        assert_eq!(c("Cmaj7", "F"), Some(Avoid));
        assert_eq!(c("Cmaj7", "Bb"), Some(Avoid));
        assert_eq!(c("Cmaj7", "Eb"), Some(Avoid));
        assert_eq!(c("C7", "Db"), Some(Tension));
        assert_eq!(c("C7", "D#"), Some(Tension));
        assert_eq!(c("C7", "F"), Some(Avoid));
        assert_eq!(c("C7", "B"), Some(Avoid));
        assert_eq!(c("Dm7", "B"), Some(Outside));
        assert_eq!(c("Dm7", "F#"), Some(Avoid));
        assert_eq!(c("Cm7b5", "D"), Some(Tension));
        assert_eq!(c("Cm7b5", "G"), Some(Avoid));
        assert_eq!(c("Cdim7", "B"), Some(Tension));
        assert_eq!(c("Cdim7", "Bb"), Some(Avoid));
        assert_eq!(c("C6", "B"), Some(Tension));
        // the octave and spelling don't matter, the bass is a chord tone
        assert_eq!(c("C7", "C#5"), Some(Tension));
        assert_eq!(c("Cmaj7", "E#"), Some(Avoid));
        assert_eq!(c("C/Bb", "Bb"), Some(ChordTone));
    }

    fn key(key: &str) -> ClassifyOptions {
        ClassifyOptions {
            key: Some(key.into()),
            ..Default::default()
        }
    }

    fn scale(scale: &str) -> ClassifyOptions {
        ClassifyOptions {
            scale: Some(scale.into()),
            ..Default::default()
        }
    }

    fn with_tensions(tensions: Vec<String>) -> ClassifyOptions {
        ClassifyOptions {
            tensions: Some(tensions),
            ..Default::default()
        }
    }

    #[test]
    fn test_classify_with_key_or_scale() {
        use NoteClass::*;
        assert_eq!(classify("Dm7", "B", key("C major")), Some(Tension));
        assert_eq!(classify("Dm7", "Bb", key("F major")), Some(Avoid));
        assert_eq!(classify("Dm7", "B", key("F major")), Some(Outside));
        assert_eq!(classify("Em7", "F", key("C major")), Some(Avoid));
        assert_eq!(classify("Em7", "C", key("C major")), Some(Avoid));
        assert_eq!(classify("Em7", "A", key("C major")), Some(Tension));
        assert_eq!(classify("Bm7b5", "C", key("C major")), Some(Avoid));
        assert_eq!(classify("G7", "C", key("C major")), Some(Avoid));
        assert_eq!(classify("G7", "Ab", key("C major")), Some(Outside));
        assert_eq!(
            classify("G7", "Ab", scale("G phrygian dominant")),
            Some(Tension)
        );
        assert_eq!(classify("Fmaj7", "B", key("C major")), Some(Tension));
        // the scale wins over the key
        let both = ClassifyOptions {
            scale: Some("G altered".into()),
            ..key("C major")
        };
        assert_eq!(classify("G7", "Ab", both), Some(Tension));
    }

    #[test]
    fn test_classify_tensions_option() {
        use NoteClass::*;
        assert_eq!(
            classify("Dm7", "B", with_tensions(w("9 11 13"))),
            Some(Tension)
        );
        let less_dominant: Vec<String> = tensions("C7").into_iter().filter(|t| t != "b9").collect();
        assert_eq!(
            classify("C7", "Db", with_tensions(less_dominant)),
            Some(Avoid)
        );
        let mut more = tensions("Cmaj7");
        more.push("11".into());
        assert_eq!(classify("Cmaj7", "F", with_tensions(more)), Some(Tension));
    }

    #[test]
    fn test_classify_every_pitch_class_of_every_chord_type() {
        let notes = w("C Db D Eb E F F# G Ab A Bb B");
        for t in chord_types() {
            let symbol = format!("C{}", t.aliases[0]);
            for n in &notes {
                assert!(
                    classify(&symbol, n, ClassifyOptions::default()).is_some(),
                    "{n} {symbol}"
                );
                assert!(
                    classify(&symbol, n, key("C major")).is_some(),
                    "{n} {symbol}"
                );
            }
        }
    }

    #[test]
    fn test_classify_invalid() {
        assert_eq!(classify("nonsense", "C", ClassifyOptions::default()), None);
        assert_eq!(classify("maj7", "C", ClassifyOptions::default()), None);
        assert_eq!(
            classify("Cmaj7", "nonsense", ClassifyOptions::default()),
            None
        );
        assert_eq!(classify("Cmaj7", "D", key("C nonsense")), None);
        assert_eq!(classify("Cmaj7", "D", scale("nonsense")), None);
    }

    fn in_key(key: &str) -> ChordScaleOptions {
        ChordScaleOptions {
            key: Some(key.into()),
            ..Default::default()
        }
    }

    #[test]
    fn test_chord_scales_without_options_in_catalogue_order() {
        assert_eq!(
            chord_scales("C7b9", ChordScaleOptions::default()),
            [
                "phrygian dominant",
                "flamenco",
                "phrygian b4",
                "mixolydian b2",
                "spanish heptatonic",
                "half-whole diminished",
                "chromatic",
            ]
        );
    }

    #[test]
    fn test_chord_scales_ranked_in_a_key() {
        let ranked = chord_scales("D7", in_key("C major"));
        assert_eq!(
            ranked[..3],
            ["mixolydian", "lydian dominant", "mixolydian b6"]
        );
        let mut sorted = ranked.clone();
        sorted.sort();
        let mut unranked = chord_scales("D7", ChordScaleOptions::default());
        unranked.sort();
        assert_eq!(sorted, unranked);
    }

    #[test]
    fn test_chord_scale_outside_the_key() {
        let in_c = |symbol: &str| chord_scale(symbol, in_key("C major"));
        assert_eq!(in_c("D7"), "D mixolydian");
        assert_eq!(in_c("C7"), "C mixolydian");
        assert_eq!(in_c("A7"), "A mixolydian b6");
        assert_eq!(in_c("E7"), "E phrygian dominant");
        assert_eq!(in_c("B7"), "B phrygian dominant");
        assert_eq!(in_c("Bb7"), "Bb lydian dominant");
        assert_eq!(in_c("Bdim7"), "B diminished");
        assert_eq!(in_c("C#dim7"), "C# diminished");
        assert_eq!(in_c("Dm7b5"), "D locrian #2");
        assert_eq!(in_c("F#m7b5"), "F# locrian");
        assert_eq!(in_c("Fm6"), "F melodic minor");
        assert_eq!(in_c("Fm7"), "F dorian");
        assert_eq!(in_c("Gm7"), "G dorian");
        assert_eq!(in_c("Abmaj7"), "Ab lydian");
        assert_eq!(in_c("Ebmaj7"), "Eb lydian");
        assert_eq!(in_c("G7alt"), "G altered");
        assert_eq!(in_c("G7#11"), "G lydian dominant");
        assert_eq!(in_c("G7#5"), "G whole tone");
        // by notes, not by function: the books give lydian dominant
        assert_eq!(in_c("Db7"), "Db phrygian dominant");
    }

    #[test]
    fn test_chord_scale_without_a_key() {
        let c = |symbol: &str| chord_scale(symbol, ChordScaleOptions::default());
        assert_eq!(c("C7"), "C mixolydian");
        assert_eq!(c("Cmaj7"), "C major");
        assert_eq!(c("Cm7"), "C dorian");
        assert_eq!(c("Cm7b5"), "C locrian");
        assert_eq!(c("Cdim7"), "C diminished");
        assert_eq!(c("CmMaj7"), "C melodic minor");
    }

    #[test]
    fn test_chord_scale_tensions_option() {
        // lydian's #11 is another form of the 5th: without it as a tension,
        // the major scale comes first
        assert_eq!(chord_scale("Ebmaj7", in_key("C major")), "Eb lydian");
        let options = ChordScaleOptions {
            tensions: Some(w("9 13")),
            ..in_key("C major")
        };
        assert_eq!(chord_scale("Ebmaj7", options), "Eb major");
    }

    #[test]
    fn test_chord_scales_invalid() {
        assert!(chord_scales("nonsense", in_key("C major")).is_empty());
        assert!(chord_scales("C7", in_key("nonsense")).is_empty());
        assert!(chord_scales("7", in_key("C major")).is_empty());
        assert_eq!(chord_scale("nonsense", ChordScaleOptions::default()), "");
        assert_eq!(chord_scale("C7", in_key("C nonsense")), "");
    }
}
