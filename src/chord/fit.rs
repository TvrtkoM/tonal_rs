//! Fit a chord degree to another chord: the degree of the other chord that
//! plays the same role.

use super::degrees::degree_num;
use super::tensions::degree_pc;

// The number of a degree in the octave: 9 is 2, 11 is 4, 13 is 6
fn simple(degree: &str) -> Option<i32> {
    degree_num(degree).map(|num| (num - 1) % 7 + 1)
}

// The degrees of a list with a number in the octave
fn same_number(list: &[String], num: i32) -> Vec<&String> {
    list.iter().filter(|d| simple(d) == Some(num)).collect()
}

// The signed distance in semitones from one pitch class to another, -5 to 6
fn pc_distance(a: i32, b: i32) -> i32 {
    let d = (b - a).rem_euclid(12);
    if d > 6 { d - 12 } else { d }
}

// The candidate closest to the degree: the same name, else the nearest in
// semitones, ties up
fn closest(candidates: &[&String], degree: &str) -> String {
    if candidates.iter().any(|c| *c == degree) {
        return degree.to_string();
    }
    let pc = degree_pc(degree);
    let mut best = candidates[0];
    // twice the distance, one less going up, so that ties go up
    let mut best_dist = i32::MAX;
    for &candidate in candidates {
        let d = pc_distance(pc, degree_pc(candidate));
        let dist = 2 * d.abs() - if d > 0 { 1 } else { 0 };
        if dist < best_dist {
            best = candidate;
            best_dist = dist;
        }
    }
    best.clone()
}

/// The degree of a chord (its formula and tensions) that plays the role of a
/// degree, by the rules of [`fit_degree`](super::fit_degree). `scale` are the
/// scale's degrees counted from the chord's root.
pub(crate) fn fit_degree_in(
    degree: &str,
    formula: &[String],
    tensions: &[String],
    scale: Option<&[String]>,
) -> String {
    let (Some(num), pc) = (simple(degree), degree_pc(degree)) else {
        return String::new();
    };
    if pc < 0 || formula.is_empty() {
        return String::new();
    }
    // 0. a chord tone stays, and a tension the scale (if any) has
    if formula.iter().any(|d| d == degree) {
        return degree.to_string();
    }
    let in_scale = scale.is_none_or(|s| s.iter().any(|d| degree_pc(d) == pc));
    if in_scale && tensions.iter().any(|d| d == degree) {
        return degree.to_string();
    }

    // 1. a chord tone with the same number
    let tones = same_number(formula, num);
    if !tones.is_empty() {
        return closest(&tones, degree);
    }

    // 2. a chord tone with the same pitch class
    if let Some(same_pc) = formula.iter().find(|d| degree_pc(d) == pc) {
        return same_pc.clone();
    }

    // 3. the scale note with the same number, keeping the degree's number
    if let Some(step) = scale.and_then(|s| s.iter().find(|d| simple(d) == Some(num))) {
        let acc = step.trim_end_matches(|c: char| c.is_ascii_digit());
        return format!("{acc}{}", degree_num(degree).unwrap_or(num));
    }

    // 4. a tension with the same number
    let available = same_number(tensions, num);
    if !available.is_empty() {
        return closest(&available, degree);
    }

    // 5. a 3rd on a chord without 3rd: its sus tone
    if num == 3
        && let Some(sus) = formula.iter().find(|d| matches!(simple(d), Some(4 | 2)))
    {
        return sus.clone();
    }

    // 6. the degree stays
    degree.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn test_fit_degree_in() {
        let m7b5 = w("1 b3 b5 b7");
        let tensions = w("9 11 b13");
        assert_eq!(fit_degree_in("3", &m7b5, &tensions, None), "b3");
        assert_eq!(fit_degree_in("9", &m7b5, &tensions, None), "9");
        assert_eq!(
            fit_degree_in("9", &m7b5, &tensions, Some(&w("1 b2 b3 4 b5 b6 b7"))),
            "b9"
        );
        assert_eq!(fit_degree_in("x", &m7b5, &tensions, None), "");
        assert_eq!(fit_degree_in("3", &[], &[], None), "");
    }

    use crate::chord::{
        FitKeep, FitOptions, degree_of, fit_degree, fit_note, formula, note_of, tensions,
    };
    use crate::pitch_note::note;

    // source degree × target chord type
    const MATRIX: &str = "
deg  maj7   7      m7     m7b5   dim7   7sus4  sus4   6      m6     mMaj7  7#5    7alt   M      m      aug    7b9    13     maj7#11
b9   9      b9     9      9      9      b9     9      9      9      9      9      #9     9      9      9      b9     9      9
9    9      9      9      9      9      9      9      9      9      9      9      #9     9      9      9      b9     9      9
#9   9      #9     b3     b3     b3     9      9      9      b3     b3     9      #9     9      b3     9      #9     9      9
3    3      3      b3     b3     b3     4      4      3      b3     b3     3      3      3      b3     3      3      3      3
11   #11    #11    11     11     11     4      4      #11    11     11     #11    #11    #11    11     #11    #11    #11    #11
#11  #11    #11    11     b5     b5     4      4      #11    11     11     #11    #11    #11    11     #11    #11    #11    #11
5    5      5      5      b5     b5     5      5      5      5      5      #5     #5     5      5      #5     5      5      5
b13  13     b13    b13    b13    b13    13     13     6      6      13     #5     #5     13     b13    #5     b13    13     13
13   13     13     13     b13    bb7    13     13     6      6      13     13     13     13     13     13     13     13     13
b7   7      b7     b7     b7     bb7    b7     b7     7      7      7      b7     b7     b7     b7     b7     b7     b7     7
7    7      b7     b7     b7     7      b7     7      7      7      7      b7     b7     7      7      7      b7     b7     7
";

    const TYPES: &[&str] = &[
        "maj7", "7", "m7", "m7b5", "dim7", "7sus4", "sus4", "6", "m6", "mMaj7", "7#5", "7alt", "",
        "m", "aug", "7b9", "13", "maj7#11",
    ];
    const ROOTS: &[&str] = &[
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];

    fn height(n: &str) -> i32 {
        note(n).map_or(i32::MIN, |n| n.height)
    }

    fn chroma(n: &str) -> i32 {
        note(n).map_or(-1, |n| n.chroma)
    }

    fn fit(n: &str, from: &str, to: &str) -> String {
        fit_note(n, from, to, FitOptions::default())
    }

    fn keep() -> FitOptions {
        FitOptions {
            keep: Some(FitKeep::NonChord),
            ..Default::default()
        }
    }

    fn bass() -> FitOptions {
        FitOptions {
            bass: true,
            ..Default::default()
        }
    }

    fn scale(scale: &str) -> FitOptions {
        FitOptions {
            scale: Some(scale.into()),
            ..Default::default()
        }
    }

    #[test]
    fn test_fit_degree_rule_table() {
        let mut lines = MATRIX.trim().lines();
        let types: Vec<&str> = lines.next().unwrap().split_whitespace().skip(1).collect();
        for row in lines {
            let mut cells = row.split_whitespace();
            let degree = cells.next().unwrap();
            for (kind, expected) in types.iter().zip(cells) {
                let chord = format!("C{}", if *kind == "M" { "" } else { kind });
                assert_eq!(
                    fit_degree(degree, chord.as_str(), None),
                    expected,
                    "{degree} on {chord}"
                );
            }
        }
    }

    #[test]
    fn test_fit_degree_root_stays() {
        for kind in TYPES {
            assert_eq!(fit_degree("1", format!("C{kind}").as_str(), None), "1");
        }
    }

    #[test]
    fn test_fit_degree_types_without_root_and_other_numbers() {
        assert_eq!(fit_degree("3", "m7", None), "b3");
        assert_eq!(fit_degree("2", "C9", None), "9");
        assert_eq!(fit_degree("4", "C7", None), "#11");
        assert_eq!(fit_degree("6", "C13", None), "13");
        assert_eq!(fit_degree("13", "C6", None), "6");
    }

    #[test]
    fn test_fit_degree_scale_before_tensions() {
        assert_eq!(fit_degree("9", "Fm7b5", Some("F locrian")), "b9");
        assert_eq!(fit_degree("13", "Dm7", Some("D dorian")), "13");
        assert_eq!(fit_degree("13", "Dm7", Some("D minor")), "b13");
        assert_eq!(fit_degree("11", "C7", Some("C mixolydian")), "11");
        // a scale on another tonic counts from the chord's root
        assert_eq!(fit_degree("13", "Dm7", Some("C major")), "13");
        // chord tones still come first
        assert_eq!(fit_degree("3", "Cm7", Some("C major")), "b3");
    }

    #[test]
    fn test_fit_degree_invalid() {
        assert_eq!(fit_degree("x", "C7", None), "");
        assert_eq!(fit_degree("3", "x", None), "");
        assert_eq!(fit_degree("3", "C7", Some("C nope")), "");
        assert_eq!(fit_degree("3", "C7", Some("nope")), "");
    }

    #[test]
    fn test_fit_note_examples() {
        assert_eq!(fit("E4", "C7", "Fm7b5"), "Ab4");
        assert_eq!(fit("D4", "C7", "Fm7b5"), "G4");
        assert_eq!(fit_note("D4", "C7", "Fm7b5", scale("F locrian")), "Gb4");
        assert_eq!(fit("F4", "C7", "Fmaj7"), "B4");
        assert_eq!(fit("E4", "C7", "F7sus4"), "Bb4");
    }

    #[test]
    fn test_fit_note_phrase() {
        let bar = ["C3", "E3", "G3", "A3"];
        let map = |to: &str| -> Vec<String> { bar.iter().map(|n| fit(n, "C7", to)).collect() };
        assert_eq!(map("Ebm7"), ["Eb3", "Gb3", "Bb3", "C4"]);
        // the root moves the nearest way: down a whole step, up a tritone
        assert_eq!(map("Bb7"), ["Bb2", "D3", "F3", "G3"]);
        assert_eq!(map("F#7"), ["F#3", "A#3", "C#4", "D#4"]);
    }

    #[test]
    fn test_fit_note_slash_chords() {
        assert_eq!(fit("C3", "C7", "F7/Eb"), "F3");
        assert_eq!(fit_note("C3", "C7", "F7/Eb", bass()), "Eb3");
        // only the root role moves to the bass
        assert_eq!(fit_note("E3", "C7", "F7/Eb", bass()), "A3");
        // the bass of the source chord doesn't change the roles
        assert_eq!(fit("E3", "C/E", "Am"), "C3");
        // without a slash bass, `bass` changes nothing
        assert_eq!(fit_note("C3", "C7", "F7", bass()), "F3");
    }

    #[test]
    fn test_fit_note_keep_non_chord() {
        let line = ["C3", "Db3", "D3", "Eb3", "E3"];
        let map = |to: &str, options: FitOptions| -> Vec<String> {
            line.iter()
                .map(|n| fit_note(n, "C7", to, options.clone()))
                .collect()
        };
        // fitted by role, the chromatic line collapses
        assert_eq!(
            map("Fmaj7", FitOptions::default()),
            ["F3", "G3", "G3", "G3", "A3"]
        );
        // kept, the non-chord tones move with the root, spelled by their role
        // (Eb is the #9 of C7), and chord tones still fit
        assert_eq!(map("Fmaj7", keep()), ["F3", "Gb3", "G3", "G#3", "A3"]);
        assert_eq!(map("Fm7", keep()), ["F3", "Gb3", "G3", "G#3", "Ab3"]);
        // a chord tone of `from` is still fitted, with scale and bass
        assert_eq!(fit_note("Bb3", "C7", "Fmaj7", keep()), "E4");
        let both = FitOptions {
            bass: true,
            ..keep()
        };
        assert_eq!(fit_note("C3", "C7", "F7/Eb", both), "Eb3");
    }

    #[test]
    fn test_fit_note_pitch_classes() {
        assert_eq!(fit("E", "C7", "Am7"), "C");
        assert_eq!(fit("Bb", "C7", "Fmaj7"), "E");
    }

    // The chord tones and tensions of a chord, as notes in the 4th octave
    fn degree_notes(chord: &str) -> Vec<(String, String)> {
        let mut degrees = formula(chord);
        degrees.extend(tensions(chord));
        degrees
            .into_iter()
            .map(|d| (format!("{}4", note_of(chord, &d)), d))
            .collect()
    }

    #[test]
    fn test_fit_note_equal_chords() {
        for kind in TYPES {
            let chord = format!("C{kind}");
            for (n, _) in degree_notes(&chord) {
                assert_eq!(
                    height(&fit(&n, &chord, &chord)),
                    height(&n),
                    "{n} on {chord}"
                );
            }
        }
    }

    #[test]
    fn test_fit_note_transposition() {
        for kind in TYPES {
            let from = format!("C{kind}");
            for root in ROOTS {
                let to = format!("{root}{kind}");
                let mut motion = chroma(root);
                if motion > 6 {
                    motion -= 12;
                }
                for (n, d) in degree_notes(&from) {
                    let fitted = fit(&n, &from, &to);
                    assert_eq!(
                        degree_of(to.as_str(), &fitted),
                        degree_of(from.as_str(), &n),
                        "{d} of {from} to {to}"
                    );
                    assert_eq!(height(&fitted), height(&n) + motion);
                }
            }
        }
    }

    #[test]
    fn test_fit_note_lands_near_on_an_allowed_note() {
        let chromatic = w("C Db D Eb E F F# G Ab A Bb B");
        for from_type in ["7", "maj7", "m7"] {
            let from = format!("C{from_type}");
            for kind in TYPES {
                for root in ROOTS {
                    let to = format!("{root}{kind}");
                    let allowed: Vec<i32> =
                        degree_notes(&to).iter().map(|(n, _)| chroma(n)).collect();
                    let mut motion = chroma(root);
                    if motion > 6 {
                        motion -= 12;
                    }
                    for pc in &chromatic {
                        let n = format!("{pc}4");
                        let fitted = fit(&n, &from, &to);
                        let role = degree_of(from.as_str(), &n);
                        let kept = fit_degree(&role, to.as_str(), None) == role;
                        assert!(
                            allowed.contains(&chroma(&fitted)) || kept,
                            "{n} from {from} to {to}: {fitted}"
                        );
                        let shift = height(&fitted) - (height(&n) + motion);
                        assert!(shift.abs() <= 6, "{n} from {from} to {to}: {fitted}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_fit_note_invalid() {
        assert_eq!(fit("x", "C7", "F7"), "");
        assert_eq!(fit("C4", "x", "F7"), "");
        assert_eq!(fit("C4", "C7", "x"), "");
        assert_eq!(fit("C4", "C7", "m7"), "");
        assert_eq!(fit_note("C4", "C7", "F7", scale("F nope")), "");
    }
}
