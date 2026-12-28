//! Chord steps and named spacings of a voicing, from its midi numbers.

use super::VoicingSpacing;

fn mod12(n: i32) -> i32 {
    n.rem_euclid(12)
}

/// The chord steps between neighbour voices: how many notes of the voicing's
/// own pitch classes there are from one voice up to the next (1 in close
/// position, 2 in open position).
///
/// After Dmitri Tymoczko, *Tonality: An Owner's Manual* (2023), prelude to
/// ch. 2: a voicing is "the pattern of registral spacing measured in steps
/// along the chord itself".
pub(crate) fn steps_of(midis: &[i32]) -> Vec<u32> {
    let mut chromas: Vec<i32> = midis.iter().map(|&m| mod12(m)).collect();
    chromas.sort_unstable();
    chromas.dedup();
    midis
        .windows(2)
        .map(|w| {
            ((w[0] + 1)..=w[1])
                .filter(|&m| chromas.contains(&mod12(m)))
                .count() as u32
        })
        .collect()
}

fn is_close(midis: &[i32]) -> bool {
    midis.len() > 1 && steps_of(midis).iter().all(|&s| s == 1)
}

/// Raise the `lowest` bottom voices an octave: is it a close voicing with
/// those voices at the given positions, counted from the top (1 is the top)?
fn undrop(midis: &[i32], lowest: usize, positions: &[usize]) -> bool {
    let max = positions.iter().copied().max().unwrap_or(0);
    if midis.len() < max || midis.len() < 3 {
        return false;
    }
    let mut sorted: Vec<i32> = midis
        .iter()
        .enumerate()
        .map(|(i, &m)| if i < lowest { m + 12 } else { m })
        .collect();
    sorted.sort_unstable();
    let len = sorted.len();
    sorted.dedup();
    if sorted.len() != len || !is_close(&sorted) {
        return false;
    }
    let mut from_top: Vec<usize> = midis
        .iter()
        .take(lowest)
        .filter_map(|&m| sorted.iter().position(|&s| s == m + 12))
        .map(|index| len - index)
        .collect();
    from_top.sort_unstable();
    positions
        .iter()
        .enumerate()
        .all(|(i, &p)| from_top.get(i) == Some(&p))
}

/// A 5th, a 7th or a 10th.
const SPREAD_BOTTOM: [i32; 5] = [7, 10, 11, 15, 16];

/// Does a voicing (midi numbers, from the bottom) have a spacing?
///
/// - Close, open and steps along the chord: Dmitri Tymoczko, *Tonality: An
///   Owner's Manual* (2023), prelude to ch. 2.
/// - Drop 2, drop 3 and drop 2 & 4: Gary Lindsay, *Jazz Arranging Techniques*
///   (2005), ch. 11.
/// - Spread: Lindsay, ch. 16 (the root at the bottom; then a 10th, 7th, 5th
///   or 3rd; then intervals from a minor 2nd to a major 6th). A 3rd at the
///   bottom has to be followed by a 4th or more, so a spread voicing is wide at
///   the bottom.
/// - Block chords: Mark Levine, *The Jazz Piano Book* (1989), ch. 19 (four-way
///   close under the melody, the melody doubled an octave below).
pub(crate) fn has_spacing(
    midis: &[i32],
    spacing: &VoicingSpacing,
    root_chroma: Option<i32>,
) -> bool {
    let steps = steps_of(midis);
    match spacing {
        VoicingSpacing::Steps(wanted) => *wanted == steps,
        VoicingSpacing::Close => is_close(midis),
        VoicingSpacing::Open => midis.len() > 1 && steps.iter().all(|&s| s == 2),
        VoicingSpacing::Drop2 => undrop(midis, 1, &[2]),
        VoicingSpacing::Drop3 => midis.len() >= 4 && undrop(midis, 1, &[3]),
        VoicingSpacing::Drop24 => midis.len() >= 4 && undrop(midis, 2, &[2, 4]),
        VoicingSpacing::Spread => {
            let Some(root) = root_chroma else {
                return false;
            };
            if midis.len() < 3 || mod12(midis[0]) != root {
                return false;
            }
            let gaps: Vec<i32> = midis.windows(2).map(|w| w[1] - w[0]).collect();
            // a wide interval at the bottom: a 5th, 7th or 10th, or a 3rd
            // followed by a 4th or more
            let wide =
                SPREAD_BOTTOM.contains(&gaps[0]) || ([3, 4].contains(&gaps[0]) && gaps[1] >= 5);
            wide && midis[midis.len() - 1] - midis[0] > 12
                && gaps[1..].iter().all(|g| (1..=9).contains(g))
        }
        VoicingSpacing::Block => {
            let n = midis.len();
            n >= 4 && midis[n - 1] - midis[0] == 12 && is_close(&midis[1..])
        }
    }
}

/// The first named spacing a voicing has.
pub(crate) fn spacing_name(midis: &[i32], root_chroma: Option<i32>) -> Option<VoicingSpacing> {
    // the more specific names first: a block voicing is also close, and an
    // open triad is also a drop 2
    [
        VoicingSpacing::Block,
        VoicingSpacing::Close,
        VoicingSpacing::Open,
        VoicingSpacing::Drop2,
        VoicingSpacing::Drop3,
        VoicingSpacing::Drop24,
        VoicingSpacing::Spread,
    ]
    .into_iter()
    .find(|name| has_spacing(midis, name, root_chroma))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midis(notes: &[&str]) -> Vec<i32> {
        notes
            .iter()
            .map(|n| crate::note::midi(*n).unwrap())
            .collect()
    }

    #[test]
    fn steps_along_the_voicing() {
        assert_eq!(steps_of(&midis(&["C4", "E4", "G4"])), [1, 1]);
        assert_eq!(steps_of(&midis(&["C4", "G4", "E5"])), [2, 2]);
        assert_eq!(steps_of(&midis(&["G3", "C4", "E4", "B4"])), [2, 1, 2]);
        assert_eq!(steps_of(&midis(&["C4"])), Vec::<u32>::new());
    }

    #[test]
    fn named_spacings() {
        let name = |notes: &[&str], root: Option<i32>| spacing_name(&midis(notes), root);
        assert_eq!(name(&["C4", "E4", "G4"], None), Some(VoicingSpacing::Close));
        assert_eq!(name(&["C4", "G4", "E5"], None), Some(VoicingSpacing::Open));
        assert_eq!(
            name(&["G3", "C4", "E4", "B4"], None),
            Some(VoicingSpacing::Drop2)
        );
        assert_eq!(
            name(&["E3", "C4", "G4", "B4"], None),
            Some(VoicingSpacing::Drop3)
        );
        assert_eq!(
            name(&["C3", "G3", "E4", "B4"], None),
            Some(VoicingSpacing::Drop24)
        );
        assert_eq!(
            name(&["A3", "C4", "E4", "G4", "A4"], None),
            Some(VoicingSpacing::Block)
        );
        assert_eq!(
            name(&["C3", "B3", "E4", "A4", "D5"], Some(0)),
            Some(VoicingSpacing::Spread)
        );
        // spread needs the root at the bottom
        assert_eq!(name(&["C3", "B3", "E4", "A4", "D5"], None), None);
        assert_eq!(name(&["C3", "B3", "E4", "A4", "D5"], Some(2)), None);
        assert_eq!(name(&["C4"], None), None);
    }

    #[test]
    fn explicit_steps() {
        let v = midis(&["D3", "A3", "C4", "F4"]);
        assert!(has_spacing(&v, &VoicingSpacing::Steps(vec![2, 1, 2]), None));
        assert!(!has_spacing(
            &v,
            &VoicingSpacing::Steps(vec![1, 1, 1]),
            None
        ));
        assert!(!has_spacing(&v, &VoicingSpacing::Steps(vec![2, 1]), None));
    }
}
