//! The deprecated voicing from a dictionary, [`get_default`].

use crate::{chord, interval, note, range, voicing_dictionary};

// The range of the voicings, from the lowest to the highest note
const RANGE: [&str; 2] = ["C3", "C5"];

/// Get a voicing of a chord from the built-in dictionaries
/// ([`voicing_dictionary::all`]), between `C3` and `C5`.
///
/// Returns an empty vector if the chord is not in the dictionaries.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// assert_eq!(voicing::get_default("Dm7"), ["F3", "A3", "C4", "E4"]);
/// ```
#[deprecated(note = "use voicing::get(chord, Default::default())")]
#[allow(deprecated)]
pub fn get_default(chord: &str) -> Vec<String> {
    let (tonic, symbol, _) = chord::tokenize(chord);
    let sets = voicing_dictionary::lookup(&symbol, voicing_dictionary::all()).unwrap_or_default();
    let notes_in_range = range::chromatic(&RANGE, Default::default());

    sets.iter()
        .find_map(|set| {
            let voicing: Vec<&str> = set.split(' ').collect();
            let relative = relative_intervals(&voicing);
            let bottom_pc = note::transpose(tonic.as_str(), voicing[0]);
            let start = start_note(&notes_in_range, &bottom_pc, &relative)?;
            Some(render_voicing(&start, &relative))
        })
        .unwrap_or_default()
}

fn relative_intervals(voicing: &[&str]) -> Vec<String> {
    voicing
        .iter()
        .map(|&ivl| interval::subtract(ivl, voicing[0]).unwrap_or_default())
        .collect()
}

// The lowest bottom note that keeps the whole voicing in the range
fn start_note(notes_in_range: &[String], bottom_pc: &str, relative: &[String]) -> Option<String> {
    let bottom_chroma = note::chroma(bottom_pc);
    let last_interval = relative.last().map(String::as_str).unwrap_or("");
    let top_midi = note::midi(RANGE[1]).unwrap_or(0);

    notes_in_range
        .iter()
        .filter(|n| note::chroma(n.as_str()) == bottom_chroma)
        .find(|n| {
            let top_note = note::transpose(n.as_str(), last_interval);
            note::midi(top_note.as_str()).unwrap_or(0) <= top_midi
        })
        .map(|n| note::enharmonic(n.as_str(), Some(bottom_pc)))
}

fn render_voicing(start: &str, relative: &[String]) -> Vec<String> {
    relative
        .iter()
        .map(|ivl| note::transpose(start, ivl.as_str()))
        .collect()
}

#[cfg(test)]
#[allow(deprecated)]
mod tests {
    use super::*;

    #[test]
    fn test_get_default_c69_uses_a_natural() {
        assert_eq!(get_default("C69"), ["E3", "G3", "A3", "D4"]);
    }

    #[test]
    fn test_get_default_diminished_seventh_has_a_double_flat_seventh() {
        assert_eq!(get_default("Co7"), ["C3", "Eb3", "Gb3", "Bbb3"]);
    }

    #[test]
    fn test_get_default() {
        assert_eq!(get_default("Dm7"), ["F3", "A3", "C4", "E4"]);
    }

    #[test]
    fn legacy_get_default_uses_the_default_dictionary() {
        for (symbol, sets) in voicing_dictionary::all() {
            let chord = format!("C{symbol}");
            let pcs: Vec<String> = get_default(&chord)
                .iter()
                .map(|n| note::pitch_class(n.as_str()))
                .collect();
            let in_dictionary = sets.iter().any(|set| {
                set.split(' ')
                    .map(|ivl| note::transpose("C", ivl))
                    .eq(pcs.iter().cloned())
            });
            assert!(in_dictionary, "{chord} {pcs:?}");
        }
    }

    #[test]
    fn legacy_get_default_finds_seventh_chords() {
        assert_eq!(get_default("Cmaj7"), ["E3", "G3", "B3", "D4"]);
    }

    #[test]
    fn legacy_no_voicing_gives_an_empty_vector() {
        assert!(get_default("C13").is_empty());
        assert!(get_default("nope").is_empty());
    }
}
