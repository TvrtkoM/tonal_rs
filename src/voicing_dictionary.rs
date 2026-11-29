//! Dictionaries of chord voicings, keyed by chord symbol.
//!
//! A voicing dictionary maps a chord symbol to a list of interval sets that
//! spell usable voicings. [`TRIADS`] and [`LEFTHAND`] are built-in
//! dictionaries; [`all`] combines them. [`lookup`] resolves a symbol (via chord
//! aliases if needed) to its voicings.

use std::sync::LazyLock;

use crate::chord;

/// A voicing dictionary: chord symbols paired with their interval-set voicings.
pub type VoicingDictionary = [(&'static str, &'static [&'static str])];

/// Root-position and inverted voicings of the four triad qualities.
#[rustfmt::skip]
pub const TRIADS: &VoicingDictionary = &[
    ("M",   &["1P 3M 5P", "3M 5P 8P", "5P 8P 10M"]),
    ("m",   &["1P 3m 5P", "3m 5P 8P", "5P 8P 10m"]),
    ("o",   &["1P 3m 5d", "3m 5d 8P", "5d 8P 10m"]),
    ("aug", &["1P 3M 5A", "3M 5A 8P", "5A 8P 10M"]),
];

/// Jazz "left-hand" (rootless) voicings for common seventh chords.
#[rustfmt::skip]
pub const LEFTHAND: &VoicingDictionary = &[
    ("m7",   &["3m 5P 7m 9M", "7m 9M 10m 12P"]),
    ("7",    &["3M 6M 7m 9M", "7m 9M 10M 13M"]),
    ("^7",   &["3M 5P 7M 9M", "7M 9M 10M 12P"]),
    ("69",   &["3M 5P 6M 9M"]),
    ("m7b5", &["3m 5d 7m 8P", "7m 8P 10m 12d"]),
    ("7b9",  &["3M 6m 7m 9m", "7m 9m 10M 13m"]),
    ("7b13", &["3M 6m 7m 9m", "7m 9m 10M 13m"]),
    ("o7",   &["1P 3m 5d 7d", "5d 7d 8P 10m"]),
    ("7#11", &["7m 9M 11A 13M"]),
    ("7#9",  &["3M 7m 9A"]),
    ("mM7",  &["3m 5P 7M 9M", "7M 9M 10m 12P"]),
    ("m6",   &["3m 5P 6M 9M", "6M 9M 10m 12P"]),
];

static ALL: LazyLock<Vec<(&'static str, &'static [&'static str])>> =
    LazyLock::new(|| TRIADS.iter().chain(LEFTHAND.iter()).copied().collect());

/// The combined dictionary of [`TRIADS`] and [`LEFTHAND`] voicings.
pub fn all() -> &'static VoicingDictionary {
    &ALL
}

/// The default voicing dictionary ([`LEFTHAND`]).
pub const DEFAULT_DICTIONARY: &VoicingDictionary = LEFTHAND;

/// Look up the voicings for a chord symbol in a dictionary.
///
/// Matches the symbol directly, or via the chord's aliases. Returns `None` if
/// the symbol is not in the dictionary.
///
/// ```rust
/// use tonal_rs::voicing_dictionary::{self, TRIADS};
/// let voicings = voicing_dictionary::lookup("M", TRIADS).unwrap();
/// assert_eq!(voicings[0], "1P 3M 5P");
/// assert!(voicing_dictionary::lookup("nope", TRIADS).is_none());
/// ```
pub fn lookup(symbol: &str, dictionary: &VoicingDictionary) -> Option<Vec<String>> {
    if let Some((_, voicings)) = dictionary.iter().find(|(sym, _)| *sym == symbol) {
        return Some(voicings.iter().map(|s| s.to_string()).collect());
    }

    let name = format!("C{symbol}");
    let aliases = chord::get(name.as_str())?.aliases;

    dictionary
        .iter()
        .find(|(sym, _)| aliases.iter().any(|a| a.as_str() == *sym))
        .map(|(_, voicings)| voicings.iter().map(|s| s.to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lookup() {
        assert_eq!(
            lookup("M", TRIADS),
            Some(vec![
                "1P 3M 5P".to_string(),
                "3M 5P 8P".to_string(),
                "5P 8P 10M".to_string(),
            ])
        );

        assert_eq!(
            lookup("", TRIADS),
            Some(vec![
                "1P 3M 5P".to_string(),
                "3M 5P 8P".to_string(),
                "5P 8P 10M".to_string(),
            ])
        );

        const CUSTOM: &VoicingDictionary = &[("minor", &["1P 3m 5P"])];
        assert_eq!(lookup("minor", CUSTOM), Some(vec!["1P 3m 5P".to_string()]));
    }

    // "10m" -> "3m", "13M" -> "6M", "8P" -> "1P"
    fn simple(interval: &str) -> String {
        let at = interval.find(|c: char| !c.is_ascii_digit()).unwrap();
        let num: u32 = interval[..at].parse().unwrap();
        format!("{}{}", (num - 1) % 7 + 1, &interval[at..])
    }

    fn chroma_of(interval: &str) -> Option<i32> {
        crate::note::chroma(crate::pitch_distance::transpose("C", interval).as_str())
    }

    #[test]
    fn test_every_note_is_a_chord_tone_or_a_tension_spelled_as_in_the_chord() {
        // ninths, elevenths and thirteenths, natural or altered
        const TENSIONS: [&str; 7] = ["2m", "2M", "2A", "4P", "4A", "6m", "6M"];
        for (symbol, voicings) in all() {
            let chord = chord::get(format!("C{symbol}").as_str())
                .unwrap_or_else(|| panic!("no chord C{symbol}"));
            let intervals = chord.parts().intervals;
            let chord_tones: Vec<String> = intervals.iter().map(|i| simple(i)).collect();
            let chord_chromas: Vec<Option<i32>> = intervals.iter().map(|i| chroma_of(i)).collect();
            for voicing in *voicings {
                for ivl in voicing.split(' ').map(simple) {
                    let at = format!("{symbol}: {voicing}");
                    if chord_tones.contains(&ivl) {
                        continue;
                    }
                    assert!(TENSIONS.contains(&ivl.as_str()), "{at}");
                    // a tension that sounds like a chord tone is spelled as the chord tone
                    assert!(!chord_chromas.contains(&chroma_of(&ivl)), "{at}");
                }
            }
        }
    }

    #[test]
    fn test_fixed_voicings() {
        assert_eq!(
            lookup("69", LEFTHAND),
            Some(vec!["3M 5P 6M 9M".to_string()])
        );
        assert_eq!(
            lookup("7#11", LEFTHAND),
            Some(vec!["7m 9M 11A 13M".to_string()])
        );
        assert_eq!(
            lookup("o7", LEFTHAND),
            Some(vec!["1P 3m 5d 7d".to_string(), "5d 7d 8P 10m".to_string()])
        );
    }
}
