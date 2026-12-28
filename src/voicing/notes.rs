//! Describe and reshape voicings: [`analyze`], [`invert`], [`drop`] and
//! [`steps`].

use std::collections::HashMap;

use super::VoicingAnalysis;
use super::spacing::{spacing_name, steps_of};
use crate::{chord, note};

struct Pitch {
    name: String,
    pc: String,
    midi: i32,
    chroma: i32,
}

/// The notes of a voicing, sorted from the bottom, or `None` if the voicing is
/// empty or a note has no octave.
fn pitches(notes: &[&str]) -> Option<Vec<Pitch>> {
    if notes.is_empty() {
        return None;
    }
    let mut list = Vec::with_capacity(notes.len());
    for n in notes {
        let n = note::get(n)?;
        list.push(Pitch {
            midi: n.midi?,
            name: n.name,
            pc: n.pc,
            chroma: n.chroma,
        });
    }
    list.sort_by_key(|p| p.midi);
    Some(list)
}

/// Describe a voicing (a list of notes with octave): its notes from the
/// bottom, the bass and top notes, the span, the spacing in chord steps and
/// its name (block, close, open, drop2, drop3, drop24, spread), and, with a
/// chord symbol, the chord degree of each note.
///
/// Returns `None` if the voicing is empty or has a note without octave.
///
/// Sources: chord steps, close and open position, Dmitri Tymoczko, *Tonality:
/// An Owner's Manual* (2023), prelude to ch. 2; drop voicings and spread, Gary
/// Lindsay, *Jazz Arranging Techniques* (2005), chs. 11 and 16; block chords,
/// Mark Levine, *The Jazz Piano Book* (1989), ch. 19.
///
/// ```rust
/// use tonal_rs::voicing::{self, VoicingSpacing};
/// let a = voicing::analyze(&["G3", "C4", "E4", "B4"], Some("Cmaj7")).unwrap();
/// assert_eq!(a.spacing, Some(VoicingSpacing::Drop2));
/// let degrees: Vec<&str> = a.degrees.as_ref().unwrap().iter().flatten().map(String::as_str).collect();
/// assert_eq!(degrees, ["5", "1", "3", "7"]);
/// assert_eq!(a.span, "10M");
/// assert_eq!(voicing::analyze(&["C4", "G4", "E5"], None).unwrap().steps, [2, 2]);
/// assert_eq!(voicing::analyze(&["C", "E"], None), None);
/// ```
pub fn analyze(notes: &[&str], chord: Option<&str>) -> Option<VoicingAnalysis> {
    let list = pitches(notes)?;
    let midis: Vec<i32> = list.iter().map(|p| p.midi).collect();
    let chord = chord.filter(|c| !c.is_empty());
    let root_chroma = chord
        .and_then(chord::get)
        .filter(|c| !c.tonic.is_empty())
        .and_then(|c| note::chroma(c.tonic.as_str()));
    let bass = list[0].name.clone();
    let top = list[list.len() - 1].name.clone();
    Some(VoicingAnalysis {
        notes: list.iter().map(|p| p.name.clone()).collect(),
        span: note::distance(bass.as_str(), top.as_str()),
        bass,
        top,
        steps: steps_of(&midis),
        spacing: spacing_name(&midis, root_chroma),
        degrees: chord.map(|c| {
            list.iter()
                .map(|p| Some(chord::degree_of(c, &p.name)).filter(|d| !d.is_empty()))
                .collect()
        }),
    })
}

/// The note with a pitch class at a midi number, spelled as the pitch class.
fn spell(pc: &str, midi: i32) -> String {
    (-1..=10)
        .filter_map(|oct| note::get(format!("{pc}{oct}").as_str()))
        .find(|n| n.midi == Some(midi))
        .map(|n| n.name)
        .unwrap_or_default()
}

/// Invert a voicing: move every voice `n` steps along the voicing's own notes
/// (up for a positive `n`, down for a negative one), so the spacing doesn't
/// change. In close position it's the usual inversion (`C4 E4 G4` becomes
/// `E4 G4 C5`); in other spacings the voicing keeps its shape. The spelling is
/// kept.
///
/// Returns an empty vector if the voicing is empty or has a note without
/// octave.
///
/// After Dmitri Tymoczko, *Tonality: An Owner's Manual* (2023), prelude to
/// ch. 2: moving each voice along the chord forms registral inversions without
/// destroying the voicing's spacing, which moving the bass to the top does.
///
/// ```rust
/// use tonal_rs::voicing;
/// assert_eq!(voicing::invert(&["C4", "E4", "G4"], 1), ["E4", "G4", "C5"]);
/// assert_eq!(voicing::invert(&["C4", "G4", "E5"], 1), ["E4", "C5", "G5"]);
/// assert_eq!(voicing::invert(&["C4", "E4", "G4"], -1), ["G3", "C4", "E4"]);
/// ```
pub fn invert(notes: &[&str], n: i32) -> Vec<String> {
    let Some(list) = pitches(notes) else {
        return vec![];
    };
    // the pitch classes of the voicing, spelled as in the voicing
    let mut names: HashMap<i32, &str> = HashMap::new();
    for p in &list {
        let _ = names.entry(p.chroma).or_insert(p.pc.as_str());
    }
    let dir = n.signum();
    list.iter()
        .filter_map(|p| {
            let mut midi = p.midi;
            for _ in 0..n.unsigned_abs() {
                loop {
                    midi += dir;
                    if names.contains_key(&midi.rem_euclid(12)) {
                        break;
                    }
                }
            }
            let name = spell(names[&midi.rem_euclid(12)], midi);
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// Drop voices of a voicing an octave: `voices` are the positions counting
/// from the top (1 is the top voice). A close voicing with the 2nd voice from
/// the top dropped is a "drop 2" voicing. The result is sorted from the
/// bottom, and the spelling is kept.
///
/// Returns an empty vector if the voicing is invalid, `voices` is empty or a
/// position doesn't exist.
///
/// After Gary Lindsay, *Jazz Arranging Techniques* (2005), ch. 11: drop 2 is
/// derived from four-way close by lowering the 2nd voice from the top one
/// octave; drop 3 and drop 2 & 4 the same way.
///
/// ```rust
/// use tonal_rs::voicing;
/// let close = ["C4", "E4", "G4", "B4"];
/// assert_eq!(voicing::drop(&close, &[2]), ["G3", "C4", "E4", "B4"]);
/// assert_eq!(voicing::drop(&close, &[3]), ["E3", "C4", "G4", "B4"]);
/// assert_eq!(voicing::drop(&close, &[2, 4]), ["C3", "G3", "E4", "B4"]);
/// assert!(voicing::drop(&close, &[5]).is_empty());
/// ```
pub fn drop(notes: &[&str], voices: &[u32]) -> Vec<String> {
    let Some(list) = pitches(notes) else {
        return vec![];
    };
    let len = list.len();
    if voices.is_empty() || voices.iter().any(|&p| p < 1 || p as usize > len) {
        return vec![];
    }
    let dropped: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if voices.contains(&((len - i) as u32)) {
                note::transpose(p.name.as_str(), "-8P")
            } else {
                p.name.clone()
            }
        })
        .collect();
    let dropped: Vec<&str> = dropped.iter().map(String::as_str).collect();
    pitches(&dropped)
        .map(|list| list.into_iter().map(|p| p.name).collect())
        .unwrap_or_default()
}

/// Get a function that returns the note of a voicing by its position, 0 being
/// the lowest voice, so a note pattern plays over it. Past the top voice, the
/// voicing repeats above itself: each copy moves up the fewest octaves that put
/// its lowest note at or above the top note (one octave for a voicing within an
/// octave, two for `C3 G3 E4`), so the positions keep going up. Negative
/// positions go down the same way: -1 is the top voice of the copy below. The
/// spelling is kept.
///
/// The function returns an empty string for every position if the voicing is
/// empty or has a note without octave.
///
/// ```rust
/// use tonal_rs::voicing;
/// let at = voicing::steps(&["C4", "E4", "G4"]);
/// assert_eq!([0, 1, 2, 3].map(&at), ["C4", "E4", "G4", "C5"]);
/// let wide = voicing::steps(&["C3", "G3", "E4"]);
/// assert_eq!([2, 3, -1].map(&wide), ["E4", "C5", "E2"]);
/// ```
pub fn steps(notes: &[&str]) -> impl Fn(i32) -> String {
    let list = pitches(notes).unwrap_or_default();
    let octaves = list.last().zip(list.first()).map_or(1, |(top, bottom)| {
        ((top.midi - bottom.midi + 11) / 12).max(1)
    });
    let names: Vec<String> = list.into_iter().map(|p| p.name).collect();
    move |step| {
        let n = names.len() as i32;
        if n == 0 {
            return String::new();
        }
        let copy = step.div_euclid(n);
        let name = &names[step.rem_euclid(n) as usize];
        if copy == 0 {
            name.clone()
        } else {
            note::transpose_octaves(name, copy * octaves)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voicing::VoicingSpacing;

    fn pcs(v: &[String]) -> Vec<String> {
        v.iter().map(|n| note::pitch_class(n.as_str())).collect()
    }

    #[test]
    fn analyze_describes_a_voicing() {
        assert_eq!(
            analyze(&["G3", "C4", "E4", "B4"], Some("Cmaj7")).unwrap(),
            VoicingAnalysis {
                notes: ["G3", "C4", "E4", "B4"].map(String::from).to_vec(),
                bass: "G3".to_string(),
                top: "B4".to_string(),
                span: "10M".to_string(),
                steps: vec![2, 1, 2],
                spacing: Some(VoicingSpacing::Drop2),
                degrees: Some(["5", "1", "3", "7"].map(|d| Some(d.to_string())).to_vec()),
            }
        );
    }

    #[test]
    fn analyze_names() {
        assert_eq!(
            analyze(&["E4", "C4", "G4"], None).unwrap().notes,
            ["C4", "E4", "G4"]
        );
        let spacing = |notes: &[&str], chord: Option<&str>| analyze(notes, chord).unwrap().spacing;
        assert_eq!(
            spacing(&["C4", "E4", "G4"], None),
            Some(VoicingSpacing::Close)
        );
        assert_eq!(
            spacing(&["C4", "G4", "E5"], None),
            Some(VoicingSpacing::Open)
        );
        assert_eq!(
            spacing(&["E3", "C4", "G4", "B4"], None),
            Some(VoicingSpacing::Drop3)
        );
        assert_eq!(
            spacing(&["C3", "G3", "E4", "B4"], None),
            Some(VoicingSpacing::Drop24)
        );
        assert_eq!(
            spacing(&["A3", "C4", "E4", "G4", "A4"], None),
            Some(VoicingSpacing::Block)
        );
        assert_eq!(
            spacing(&["C3", "B3", "E4", "A4", "D5"], Some("Cmaj7")),
            Some(VoicingSpacing::Spread)
        );
        // a spread voicing needs the chord, to know the root
        assert_eq!(spacing(&["C3", "B3", "E4", "A4", "D5"], None), None);
    }

    // The degrees of an analysis whose notes are all in the chord
    fn degrees(a: &VoicingAnalysis) -> Option<Vec<&str>> {
        let list = a.degrees.as_ref()?;
        list.iter().map(|d| d.as_deref()).collect()
    }

    #[test]
    fn analyze_degrees_and_edge_cases() {
        let a = analyze(&["C3", "B3", "E4", "A4", "D5"], Some("Cmaj7")).unwrap();
        assert_eq!(a.steps, [4, 3, 1, 3]);
        assert_eq!(a.span, "16M");
        assert_eq!(degrees(&a), Some(vec!["1", "7", "3", "13", "9"]));

        let a = analyze(&["C4", "E4"], Some("x")).unwrap();
        assert_eq!(a.degrees, Some(vec![None, None]));
        assert_eq!(a.spacing, Some(VoicingSpacing::Close));
        assert_eq!(analyze(&["C4", "E4"], Some("")).unwrap().degrees, None);

        let a = analyze(&["Db4", "F4", "Ab4"], Some("Dbmaj")).unwrap();
        assert_eq!(degrees(&a), Some(vec!["1", "3", "5"]));
        assert_eq!(
            degrees(&analyze(&["E#4", "C4"], Some("C")).unwrap()),
            Some(vec!["1", "11"])
        );

        let a = analyze(&["C4", "C4"], None).unwrap();
        assert_eq!((a.steps, a.spacing, a.span.as_str()), (vec![0], None, "1P"));
        let a = analyze(&["C4"], None).unwrap();
        assert_eq!(
            (a.steps, a.spacing, a.bass, a.top),
            (vec![], None, "C4".into(), "C4".into())
        );
    }

    #[test]
    fn analyze_invalid() {
        assert_eq!(analyze(&[], None), None);
        assert_eq!(analyze(&["C", "E"], None), None);
        assert_eq!(analyze(&["C4", "x"], Some("C")), None);
    }

    #[test]
    fn invert_moves_every_voice_along_the_voicing() {
        assert_eq!(invert(&["C4", "E4", "G4"], 1), ["E4", "G4", "C5"]);
        assert_eq!(invert(&["C4", "E4", "G4"], -1), ["G3", "C4", "E4"]);
        assert_eq!(invert(&["C4", "G4", "E5"], 1), ["E4", "C5", "G5"]);
        assert_eq!(
            invert(&["C#4", "E#4", "G#4", "B4"], 1),
            ["E#4", "G#4", "B4", "C#5"]
        );
        assert_eq!(invert(&["C4", "E4"], 0), ["C4", "E4"]);
        assert!(invert(&["C"], 1).is_empty());
        assert!(invert(&[], 1).is_empty());
    }

    #[test]
    fn invert_keeps_the_spelling_and_drops_notes_out_of_range() {
        assert_eq!(invert(&["Db4", "F4", "Ab4"], 2), ["Ab4", "Db5", "F5"]);
        assert_eq!(invert(&["C4", "E4", "G4"], 5), ["G5", "C6", "E6"]);
        assert_eq!(invert(&["C4", "C4", "E4"], 1), ["E4", "E4", "C5"]);
        assert_eq!(invert(&["E4", "C4", "G4"], 1), ["E4", "G4", "C5"]);
        // a voice that leaves the range of octaves has no note
        assert_eq!(invert(&["C-1", "E-1"], -1), ["C-1"]);
        assert!(invert(&["G9", "B9"], 3).is_empty());
    }

    #[test]
    fn invert_keeps_the_spacing_and_goes_back() {
        let voicings: [&[&str]; 3] = [
            &["C4", "E4", "G4"],
            &["G3", "C4", "E4", "B4"],
            &["D3", "A3", "C4", "F4", "E5"],
        ];
        for v in voicings {
            for n in [1, 2, 3, -1, -2] {
                let inverted = invert(v, n);
                let refs: Vec<&str> = inverted.iter().map(String::as_str).collect();
                assert_eq!(
                    analyze(&refs, None).unwrap().steps,
                    analyze(v, None).unwrap().steps
                );
                assert_eq!(invert(&refs, -n), v);
            }
        }
    }

    #[test]
    fn drop_lowers_voices_counted_from_the_top() {
        let close = ["C4", "E4", "G4", "B4"];
        assert_eq!(drop(&close, &[2]), ["G3", "C4", "E4", "B4"]);
        assert_eq!(drop(&close, &[3]), ["E3", "C4", "G4", "B4"]);
        assert_eq!(drop(&close, &[2, 4]), ["C3", "G3", "E4", "B4"]);
        assert!(drop(&close, &[5]).is_empty());
        assert!(drop(&close, &[0]).is_empty());
        assert!(drop(&close, &[]).is_empty());
        assert!(drop(&["C"], &[1]).is_empty());
        // the top voice goes down an octave and is still sorted
        assert_eq!(drop(&close, &[1]), ["B3", "C4", "E4", "G4"]);
        assert_eq!(drop(&close, &[4]), ["C3", "E4", "G4", "B4"]);
        assert_eq!(drop(&close, &[2, 2]), ["G3", "C4", "E4", "B4"]);
        // a dropped voice that leaves the range of octaves has no note
        assert_eq!(drop(&["C0", "E4"], &[2]), ["C-1", "E4"]);
        assert!(drop(&["C-1", "E4"], &[2]).is_empty());
    }

    #[test]
    fn drop_keeps_the_pitch_classes_and_names_its_spacing() {
        let close = ["D4", "F4", "A4", "C5"];
        let sorted = |v: Vec<String>| {
            let mut v = pcs(&v);
            v.sort();
            v
        };
        assert_eq!(
            sorted(drop(&close, &[2])),
            sorted(close.iter().map(|s| s.to_string()).collect())
        );
        let spacing = |voices: &[u32]| {
            let dropped = drop(&close, voices);
            let refs: Vec<&str> = dropped.iter().map(String::as_str).collect();
            analyze(&refs, None).unwrap().spacing
        };
        assert_eq!(spacing(&[2]), Some(VoicingSpacing::Drop2));
        assert_eq!(spacing(&[3]), Some(VoicingSpacing::Drop3));
        assert_eq!(spacing(&[2, 4]), Some(VoicingSpacing::Drop24));
    }

    #[test]
    fn steps_wrap_above_the_top() {
        let at = steps(&["C4", "E4", "G4"]);
        assert_eq!([0, 1, 2, 3, 4].map(&at), ["C4", "E4", "G4", "C5", "E5"]);
        // a voicing wider than an octave moves up two octaves
        let wide = steps(&["C3", "G3", "E4"]);
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(&wide),
            ["C3", "G3", "E4", "C5", "G5", "E6"]
        );
        // exactly an octave: the copy starts on the top note
        let octave = steps(&["C4", "E4", "G4", "C5"]);
        assert_eq!([3, 4].map(&octave), ["C5", "C5"]);
        assert_eq!(
            [-5, -4, -3, -2, -1, 0, 3, 4, 6, 7, -7].map(&octave),
            [
                "C3", "C3", "E3", "G3", "C4", "C4", "C5", "C5", "G5", "C6", "E2"
            ]
        );
    }

    #[test]
    fn steps_negative_positions_go_down() {
        let at = steps(&["C4", "E4", "G4"]);
        assert_eq!([-1, -2, -3, -4].map(&at), ["G3", "E3", "C3", "G2"]);
        let wide = steps(&["C3", "G3", "E4"]);
        assert_eq!(wide(-1), "E2");
        let open = steps(&["C4", "G4", "E5"]);
        assert_eq!(
            [-5, -4, -3, 3, 4, 6, 7, -7].map(&open),
            ["G0", "E1", "C2", "C6", "G6", "C8", "G8", "E-1"]
        );
    }

    #[test]
    fn steps_sorted_from_the_bottom_with_spelling_kept() {
        let at = steps(&["Ab4", "C4", "Eb4"]);
        assert_eq!([0, 1, 2, 3].map(&at), ["C4", "Eb4", "Ab4", "C5"]);
        let single = steps(&["Fb4"]);
        assert_eq!([0, 1].map(&single), ["Fb4", "Fb5"]);
    }

    #[test]
    fn steps_invalid() {
        assert_eq!(steps(&[])(0), "");
        assert_eq!(steps(&["C4", "E"])(0), "");
        assert_eq!(steps(&["C4", "x"])(0), "");
    }
}
