//! The deprecated voicings from a dictionary.
//!
//! [`search`] returns every voicing of a chord that fits within a note range,
//! using a [`VoicingDictionary`]. [`get`] picks one voicing (optionally via
//! voice leading from a previous voicing) and [`sequence`] voices a whole
//! progression. [`get_default`] uses sensible defaults.

#[allow(deprecated)]
use crate::voice_leading::{VoiceLeadingFunction, top_note_diff};
#[allow(deprecated)]
use crate::voicing_dictionary::{self, VoicingDictionary};
use crate::{chord, interval, note, range};

/// The default note range for voicings (`C3` to `C5`).
pub const DEFAULT_RANGE: &[&str] = &["C3", "C5"];

/// Find all voicings of a chord that fit within a note range.
///
/// Returns an empty vector if the chord is not in the dictionary.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// use tonal_rs::voicing_dictionary::TRIADS;
/// let voicings = voicing::search("C", &["C3", "C5"], TRIADS);
/// assert_eq!(voicings[0], ["C3", "E3", "G3"]);
/// ```
#[deprecated(
    note = "Use the options form: voicing::get_with(chord, VoicingOptions { range, previous, .. })"
)]
#[allow(deprecated)]
pub fn search(chord: &str, range: &[&str], dictionary: &VoicingDictionary) -> Vec<Vec<String>> {
    let (tonic, symbol, _) = chord::tokenize(chord);

    let Some(sets) = voicing_dictionary::lookup(&symbol, dictionary) else {
        return vec![];
    };

    let notes_in_range = range::chromatic(range, None);
    let top = range.get(1).copied().unwrap_or("");

    let mut voiced: Vec<Vec<String>> = vec![];
    for set in &sets {
        let voicing: Vec<String> = set.split(' ').map(String::from).collect();
        let relative = relative_intervals(&voicing);
        let bottom_pc = note::transpose(tonic.as_str(), voicing[0].as_str());

        for start in start_notes(&notes_in_range, &bottom_pc, top, &relative) {
            voiced.push(render_voicing(&start, &relative));
        }
    }
    voiced
}

fn relative_intervals(voicing: &[String]) -> Vec<String> {
    voicing
        .iter()
        .map(|ivl| interval::subtract(ivl.as_str(), voicing[0].as_str()).unwrap_or_default())
        .collect()
}

fn start_notes(
    notes_in_range: &[String],
    bottom_pc: &str,
    top: &str,
    relative: &[String],
) -> Vec<String> {
    let bottom_chroma = note::chroma(bottom_pc);
    let last_interval = relative.last().map(String::as_str).unwrap_or("");
    let top_midi = note::midi(top).unwrap_or(0);

    notes_in_range
        .iter()
        .filter(|n| note::chroma(n.as_str()) == bottom_chroma)
        .filter(|n| {
            let top_note = note::transpose(n.as_str(), last_interval);
            note::midi(top_note.as_str()).unwrap_or(0) <= top_midi
        })
        .map(|n| note::enharmonic(n.as_str(), Some(bottom_pc)))
        .collect()
}

fn render_voicing(start: &str, relative: &[String]) -> Vec<String> {
    relative
        .iter()
        .map(|ivl| note::transpose(start, ivl.as_str()))
        .collect()
}

/// Get a single voicing of a chord.
///
/// If `last_voicing` is given, `voice_leading` chooses the voicing closest to
/// it; otherwise the first voicing found is returned. Returns an empty vector
/// if the chord is not in the dictionary.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// use tonal_rs::voicing_dictionary::LEFTHAND;
/// use tonal_rs::voice_leading::top_note_diff;
/// let v = voicing::get("Dm7", &["F3", "A4"], LEFTHAND, top_note_diff, None);
/// assert_eq!(v, ["F3", "A3", "C4", "E4"]);
/// ```
#[deprecated(
    note = "Use the options form: voicing::get_with(chord, VoicingOptions { range, previous, .. })"
)]
#[allow(deprecated)]
pub fn get(
    chord: &str,
    range: &[&str],
    dictionary: &VoicingDictionary,
    voice_leading: VoiceLeadingFunction,
    last_voicing: Option<&[String]>,
) -> Vec<String> {
    let voicings = search(chord, range, dictionary);

    match last_voicing {
        Some(last) if !last.is_empty() => voice_leading(&voicings, last),
        _ => voicings.into_iter().next().unwrap_or_default(),
    }
}

/// Get a voicing of a chord using the default range, dictionary and voice
/// leading.
///
/// Returns an empty vector if the chord is not in the dictionary.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// assert_eq!(voicing::get_default("Dm7"), ["F3", "A3", "C4", "E4"]);
/// ```
#[deprecated(note = "use voicing::get_with(chord, Default::default())")]
#[allow(deprecated)]
pub fn get_default(chord: &str) -> Vec<String> {
    get(
        chord,
        DEFAULT_RANGE,
        voicing_dictionary::all(),
        top_note_diff,
        None,
    )
}

/// Voice a whole chord progression, applying voice leading between successive
/// chords.
///
/// Returns one voicing per chord, each led from the previous one.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// use tonal_rs::voicing_dictionary::TRIADS;
/// use tonal_rs::voice_leading::top_note_diff;
/// let seq = voicing::sequence(&["C", "F", "G"], &["F3", "A4"], TRIADS, top_note_diff, None);
/// assert_eq!(seq[0], ["C4", "E4", "G4"]);
/// ```
#[deprecated(note = "Use the options form: voicing::sequence_with(chords, SequenceOptions { .. })")]
#[allow(deprecated)]
pub fn sequence(
    chords: &[&str],
    range: &[&str],
    dictionary: &VoicingDictionary,
    voice_leading: VoiceLeadingFunction,
    last_voicing: Option<&[String]>,
) -> Vec<Vec<String>> {
    let mut voicings: Vec<Vec<String>> = vec![];
    let mut last: Option<Vec<String>> = last_voicing.map(<[String]>::to_vec);

    for chord in chords {
        let voicing = get(chord, range, dictionary, voice_leading, last.as_deref());
        last = Some(voicing.clone());
        voicings.push(voicing);
    }
    voicings
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::*;
    use crate::voicing_dictionary::{LEFTHAND, TRIADS};

    fn s(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn test_search_c_major_triad_inversions() {
        assert_eq!(
            search("C", &["C3", "C5"], TRIADS),
            [
                ["C3", "E3", "G3"],
                ["C4", "E4", "G4"],
                ["E3", "G3", "C4"],
                ["E4", "G4", "C5"],
                ["G3", "C4", "E4"],
            ]
        );
    }

    #[test]
    fn test_search_c_maj7_lefthand() {
        assert_eq!(
            search("C^7", &["E3", "D5"], LEFTHAND),
            [
                ["E3", "G3", "B3", "D4"],
                ["E4", "G4", "B4", "D5"],
                ["B3", "D4", "E4", "G4"],
            ]
        );
    }

    #[test]
    fn test_search_cminor7_custom() {
        const CUSTOM: &VoicingDictionary = &[("minor7", &["3m 5P 7m 9M", "7m 9M 10m 12P"])];
        assert_eq!(
            search("Cminor7", &["Eb3", "D5"], CUSTOM),
            [
                ["Eb3", "G3", "Bb3", "D4"],
                ["Eb4", "G4", "Bb4", "D5"],
                ["Bb3", "D4", "Eb4", "G4"],
            ]
        );
    }

    #[test]
    fn test_get() {
        assert_eq!(get_default("Dm7"), ["F3", "A3", "C4", "E4"]);

        assert_eq!(
            get("Dm7", &["F3", "A4"], LEFTHAND, top_note_diff, None),
            ["F3", "A3", "C4", "E4"]
        );

        let last: Vec<String> = ["C4", "E4", "G4", "B4"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            get("Dm7", &["F3", "A4"], LEFTHAND, top_note_diff, Some(&last)),
            ["C4", "E4", "F4", "A4"]
        );
    }

    #[test]
    fn test_sequence() {
        assert_eq!(
            sequence(&["C", "F", "G"], &["F3", "A4"], TRIADS, top_note_diff, None),
            [["C4", "E4", "G4"], ["A3", "C4", "F4"], ["B3", "D4", "G4"],]
        );
    }

    #[test]
    fn legacy_sequence_all_chords_without_voicing() {
        let all = voicing_dictionary::all();
        assert_eq!(
            sequence(&["C13", "nope"], DEFAULT_RANGE, all, top_note_diff, None),
            [s(&[]), s(&[])]
        );
        assert!(sequence(&[], DEFAULT_RANGE, all, top_note_diff, None).is_empty());
    }

    #[test]
    fn legacy_sequence_leading_empty_voicing() {
        assert_eq!(
            sequence(&["C13", "C"], &["F3", "A4"], TRIADS, top_note_diff, None),
            // the same as the first chord of a sequence
            [s(&[]), s(&["C4", "E4", "G4"])]
        );
    }

    #[test]
    fn legacy_search_and_get_use_the_same_dictionary() {
        let all = voicing_dictionary::all();
        for (symbol, _) in all {
            let chord = format!("C{symbol}");
            let voicings = search(&chord, &["C3", "C5"], all);
            assert!(!voicings.is_empty(), "{chord}");
            assert_eq!(
                get(&chord, &["C3", "C5"], all, top_note_diff, None),
                voicings[0]
            );
        }
    }

    #[test]
    fn legacy_search_finds_seventh_chords() {
        assert_eq!(
            search("Cmaj7", &["C3", "C5"], voicing_dictionary::all()),
            [["E3", "G3", "B3", "D4"], ["B3", "D4", "E4", "G4"]]
        );
    }

    #[test]
    fn legacy_no_voicing_gives_an_empty_vector() {
        let all = voicing_dictionary::all();
        assert!(search("C13", &["C3", "C5"], all).is_empty());
        assert!(get("C13", &["C3", "C5"], all, top_note_diff, None).is_empty());
        let last = s(&["C4", "E4", "G4"]);
        assert!(get("C13", DEFAULT_RANGE, all, top_note_diff, Some(&last)).is_empty());
        assert!(get("nope", &["C3", "C5"], all, top_note_diff, None).is_empty());
        assert!(get("C", &["C3", "C5"], &[], top_note_diff, None).is_empty());
        assert!(get("C", &["C4", "D4"], all, top_note_diff, None).is_empty());
    }
}
