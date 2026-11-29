//! The chord dictionary — a table of known chord types.
//!
//! Look up a [`ChordType`] by name, alias/symbol, chroma or set number with
//! [`get`], or enumerate the dictionary with [`names`], [`symbols`] and
//! [`all`]. This is the abstract counterpart to the [`chord`](crate::chord)
//! module, which pairs a chord type with a tonic.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use crate::{pcset, pitch_interval::interval};

/// The broad quality of a chord, derived from its intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChordQuality {
    /// Contains a major third.
    Major,
    /// Contains a minor third (but no augmented fifth).
    Minor,
    /// Contains an augmented fifth.
    Augmented,
    /// Contains a diminished fifth (with a minor third, no major third).
    Diminished,
    /// None of the above.
    Unknown,
}

/// The family of a chord, from its third, fifth and seventh.
///
/// `Display` prints tonal's names: `major`, `minor`, `dominant`,
/// `half-diminished`, `diminished`, `augmented`, `suspended` and `power`.
///
/// ```rust
/// use tonal_rs::chord_type::ChordFamily;
/// assert_eq!(ChordFamily::HalfDiminished.to_string(), "half-diminished");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordFamily {
    /// A major third, and no minor seventh or augmented fifth.
    Major,
    /// A minor third and a fifth that isn't diminished.
    Minor,
    /// A minor seventh over a major third, or over no third at all.
    Dominant,
    /// A minor third, a diminished fifth and a minor seventh.
    HalfDiminished,
    /// A diminished fifth, with a minor third (and no minor seventh) or with no third.
    Diminished,
    /// An augmented fifth over a major third (no minor seventh), or over no third.
    Augmented,
    /// No third, but a second, fourth or eleventh.
    Suspended,
    /// None of the above, such as a root with a perfect fifth.
    Power,
}

impl std::fmt::Display for ChordFamily {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ChordFamily::Major => "major",
            ChordFamily::Minor => "minor",
            ChordFamily::Dominant => "dominant",
            ChordFamily::HalfDiminished => "half-diminished",
            ChordFamily::Diminished => "diminished",
            ChordFamily::Augmented => "augmented",
            ChordFamily::Suspended => "suspended",
            ChordFamily::Power => "power",
        })
    }
}

/// A chord type: an abstract chord (its intervals) without a tonic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordType {
    /// The full name, e.g. `"major seventh"` (may be empty for symbol-only
    /// entries).
    pub name: String,
    /// The broad quality.
    pub quality: ChordQuality,
    /// The set number (a 12-bit chroma read as an integer).
    pub set_num: i32,
    /// The 12-character chroma bitmap.
    pub chroma: String,
    /// The rotation-invariant chroma.
    pub normalized: String,
    /// The intervals from the tonic, e.g. `["1P", "3M", "5P", "7M"]`.
    pub intervals: Vec<String>,
    /// The chord symbols/abbreviations, e.g. `["maj7", "Δ", …]`.
    pub aliases: Vec<String>,
}

impl ChordType {
    /// The chord family, computed from [`intervals`](ChordType::intervals) with
    /// [`family`]. A type without intervals (not a dictionary entry) is
    /// [`ChordFamily::Power`].
    ///
    /// ```rust
    /// use tonal_rs::chord_type::{self, ChordFamily};
    /// assert_eq!(chord_type::get("m7b5").unwrap().family(), ChordFamily::HalfDiminished);
    /// assert_eq!(chord_type::get("7").unwrap().family(), ChordFamily::Dominant);
    /// ```
    pub fn family(&self) -> ChordFamily {
        let ivls: Vec<&str> = self.intervals.iter().map(String::as_str).collect();
        family(&ivls).unwrap_or(ChordFamily::Power)
    }

    /// How far the chord is from a plain triad, computed from
    /// [`intervals`](ChordType::intervals) with [`complexity`].
    ///
    /// ```rust
    /// use tonal_rs::chord_type;
    /// assert_eq!(chord_type::get("m").unwrap().complexity(), 0);
    /// assert_eq!(chord_type::get("7b9").unwrap().complexity(), 4);
    /// ```
    pub fn complexity(&self) -> u32 {
        let ivls: Vec<&str> = self.intervals.iter().map(String::as_str).collect();
        complexity(&ivls)
    }
}

struct Dictionary {
    chords: Vec<ChordType>,
    index: HashMap<String, usize>,
}

static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(build_dictionary);

// The broad quality of a list of intervals, as the dictionary computes it.
pub(crate) fn get_quality(intervals: &[&str]) -> ChordQuality {
    let has = |i: &str| intervals.contains(&i);
    if has("5A") {
        ChordQuality::Augmented
    } else if has("3M") {
        ChordQuality::Major
    } else if has("5d") {
        ChordQuality::Diminished
    } else if has("3m") {
        ChordQuality::Minor
    } else {
        ChordQuality::Unknown
    }
}

fn build_dictionary() -> Dictionary {
    let mut chords: Vec<ChordType> = Vec::with_capacity(DATA.len());

    for &(ivls, name, aliases) in DATA {
        let refs: Vec<&str> = ivls.split(' ').collect();

        let Some(pcs) = pcset::get(&refs[..]) else {
            continue;
        };

        chords.push(ChordType {
            name: name.to_string(),
            quality: get_quality(&refs),
            set_num: pcs.set_num,
            chroma: pcs.chroma,
            normalized: pcs.normalized,
            intervals: refs.iter().map(|s| s.to_string()).collect(),
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
        });
    }

    let mut order: Vec<usize> = (0..chords.len()).collect();
    order.sort_by_key(|&i| chords[i].set_num);

    let mut sorted_pos = vec![0usize; chords.len()];
    for (pos, &orig) in order.iter().enumerate() {
        sorted_pos[orig] = pos;
    }

    let sorted: Vec<ChordType> = order.iter().map(|&i| chords[i].clone()).collect();

    let mut index: HashMap<String, usize> = HashMap::new();
    for (orig, chord) in chords.iter().enumerate() {
        let pos = sorted_pos[orig];
        if !chord.name.is_empty() {
            let _ = index.insert(chord.name.clone(), pos);
        }
        let _ = index.insert(chord.set_num.to_string(), pos);
        let _ = index.insert(chord.chroma.clone(), pos);
        for alias in &chord.aliases {
            let _ = index.insert(alias.clone(), pos);
        }
    }

    Dictionary {
        chords: sorted,
        index,
    }
}

/// The chord family of a list of intervals, or `None` for an empty list.
///
/// Only the third (`3` or `10`), the fifth, the seventh and the suspended
/// intervals (`2`, `4`, `11`) count.
///
/// ```rust
/// use tonal_rs::chord_type::{family, ChordFamily};
/// assert_eq!(family(&["1P", "3M", "5P", "7m"]), Some(ChordFamily::Dominant));
/// assert_eq!(family(&["1P", "3m", "5d", "7m"]), Some(ChordFamily::HalfDiminished));
/// assert_eq!(family(&["1P", "5P"]), Some(ChordFamily::Power));
/// assert_eq!(family(&[]), None);
/// ```
pub fn family(intervals: &[&str]) -> Option<ChordFamily> {
    if intervals.is_empty() {
        return None;
    }
    // the quality letter of the first interval whose number is one of `nums`
    let find = |nums: &[i32]| {
        intervals
            .iter()
            .find(|ivl| leading_int(ivl).is_some_and(|n| nums.contains(&n)))
            .and_then(|ivl| ivl.chars().last())
    };
    let third = find(&[3, 10]);
    let fifth = find(&[5]);
    let seventh = find(&[7]);
    Some(match third {
        Some('M') => {
            if seventh == Some('m') {
                ChordFamily::Dominant
            } else if fifth == Some('A') {
                ChordFamily::Augmented
            } else {
                ChordFamily::Major
            }
        }
        Some('m') => {
            if fifth != Some('d') {
                ChordFamily::Minor
            } else if seventh == Some('m') {
                ChordFamily::HalfDiminished
            } else {
                ChordFamily::Diminished
            }
        }
        _ if find(&[2, 4, 11]).is_some() => ChordFamily::Suspended,
        _ if seventh == Some('m') => ChordFamily::Dominant,
        _ if seventh == Some('M') => ChordFamily::Major,
        _ if fifth == Some('d') => ChordFamily::Diminished,
        _ if fifth == Some('A') => ChordFamily::Augmented,
        _ => ChordFamily::Power,
    })
}

// The integer a string starts with (an optional sign, then digits), like
// JavaScript's `parseInt`.
fn leading_int(s: &str) -> Option<i32> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    let len = digits.bytes().take_while(u8::is_ascii_digit).count();
    if len == 0 {
        return None;
    }
    let n: i32 = digits[..len].parse().ok()?;
    Some(if s.starts_with('-') { -n } else { n })
}

/// How far a set of intervals is from a plain triad.
///
/// Each distinct pitch class beyond three adds 1, and each interval spelled
/// outside the seven-step window of the line of fifths that holds most of
/// them adds 2. The spelling matters: `1P 3M 5d` is 2, `1P 3M 4A` is 0.
/// Names that aren't intervals are ignored.
///
/// ```rust
/// use tonal_rs::chord_type::complexity;
/// assert_eq!(complexity(&["1P", "3M", "5P"]), 0);
/// assert_eq!(complexity(&["1P", "3M", "5P", "7M", "9M"]), 2);
/// assert_eq!(complexity(&["1P", "3m", "5d", "7d"]), 3);
/// assert_eq!(complexity(&["1P", "x"]), 0);
/// ```
pub fn complexity(intervals: &[&str]) -> u32 {
    let ivls: Vec<_> = intervals.iter().filter_map(|name| interval(name)).collect();
    let chromas: HashSet<i32> = ivls.iter().map(|i| i.chroma).collect();
    let added = chromas.len().saturating_sub(3) as u32;
    let mut fifths: Vec<i32> = ivls.iter().map(|i| i.coord.0).collect();
    fifths.sort_unstable();
    fifths.dedup();
    added + 2 * outside_major_scale(&fifths)
}

// How many positions on the line of fifths fall outside the seven-position
// window that holds the most of them.
fn outside_major_scale(fifths: &[i32]) -> u32 {
    let inside = fifths
        .iter()
        .map(|&low| {
            fifths
                .iter()
                .filter(|&&f| f >= low && f as i64 <= low as i64 + 6)
                .count()
        })
        .max()
        .unwrap_or(0);
    (fifths.len() - inside) as u32
}

/// Look up a chord type by name, alias/symbol, chroma or set number (as a
/// string).
///
/// Returns `None` for an unknown chord type.
///
/// ```rust
/// use tonal_rs::chord_type;
/// assert_eq!(chord_type::get("maj7").unwrap().name, "major seventh");
/// assert!(chord_type::get("unknown chord").is_none());
/// ```
pub fn get(name: &str) -> Option<&'static ChordType> {
    let i = *DICTIONARY.index.get(name)?;
    Some(&DICTIONARY.chords[i])
}

/// All chord types, ordered by set number.
pub fn all() -> &'static [ChordType] {
    &DICTIONARY.chords
}

/// All chord-type names (excluding symbol-only entries with empty names).
pub fn names() -> Vec<&'static str> {
    DICTIONARY
        .chords
        .iter()
        .map(|c| c.name.as_str())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The primary symbol (first alias) of each chord type.
pub fn symbols() -> Vec<&'static str> {
    DICTIONARY
        .chords
        .iter()
        .filter_map(|c| c.aliases.first())
        .map(|a| a.as_str())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Every key the dictionary is indexed by (names, aliases, chromas,
/// set-numbers). Order is unspecified.
pub fn keys() -> Vec<&'static str> {
    DICTIONARY.index.keys().map(|k| k.as_str()).collect()
}

#[rustfmt::skip]
const DATA: &[(&str, &str, &[&str])] = &[
    // ==Major==
    ("1P 3M 5P", "major", &["M", "^", "", "maj"]),
    ("1P 3M 5P 7M", "major seventh", &["maj7", "Δ", "ma7", "M7", "Maj7", "^7"]),
    ("1P 3M 5P 7M 9M", "major ninth", &["maj9", "Δ9", "^9"]),
    ("1P 3M 5P 7M 9M 11P", "major eleventh", &["maj11", "Maj11", "M11", "Δ11", "^11"]),
    ("1P 3M 5P 7M 9M 13M", "major thirteenth", &["maj13", "Maj13", "^13"]),
    ("1P 3M 5P 6M", "sixth", &["6", "add6", "add13", "M6"]),
    ("1P 3M 5P 6M 9M", "sixth added ninth", &["6add9", "6/9", "69", "M69"]),
    ("1P 3M 6m 7M", "major seventh flat sixth", &["M7b6", "^7b6"]),
    ("1P 3M 5P 7M 11A", "major seventh sharp eleventh", &["maj#4", "Δ#4", "Δ#11", "M7#11", "^7#11", "maj7#11"]),
    ("1P 3M 5P 7M 9A", "major seventh sharp ninth", &["maj7#9", "M7#9", "Δ#9", "^7#9"]),
    // ==Minor==
    // '''Normal'''
    ("1P 3m 5P", "minor", &["m", "min", "-"]),
    ("1P 3m 5P 7m", "minor seventh", &["m7", "min7", "mi7", "-7"]),
    ("1P 3m 5P 7M", "minor/major seventh", &["mMaj7", "m/ma7", "m/maj7", "mM7", "m/M7", "-Δ7", "mΔ", "-^7", "-maj7"]),
    ("1P 3m 5P 6M", "minor sixth", &["m6", "-6"]),
    ("1P 3m 5P 7m 9M", "minor ninth", &["m9", "-9"]),
    ("1P 3m 5P 7M 9M", "minor/major ninth", &["mM9", "mMaj9", "-^9"]),
    ("1P 3m 5P 7m 9M 11P", "minor eleventh", &["m11", "-11"]),
    ("1P 3m 5P 7m 9M 13M", "minor thirteenth", &["m13", "-13"]),
    ("1P 3m 5P 7M 9M 11P", "minor/major eleventh", &["mMaj11", "mM11", "-^11"]),
    ("1P 3m 5P 7M 9M 13M", "minor/major thirteenth", &["mMaj13", "mM13", "-^13"]),
    ("1P 3m 5P 6m", "minor flat sixth", &["mb6", "-b6"]),
    ("1P 3m 5P 6m 7m", "minor seventh flat sixth", &["m7b6", "-7b6"]),
    ("1P 3m 5P 6m 7m 9M", "minor ninth flat sixth", &["m9b6", "-9b6"]),
    // '''Diminished'''
    ("1P 3m 5d", "diminished", &["dim", "°", "o"]),
    ("1P 3m 5d 7d", "diminished seventh", &["dim7", "°7", "o7"]),
    ("1P 3m 5d 7m", "half-diminished", &["m7b5", "ø", "-7b5", "h7", "h"]),
    // ==Dominant/Seventh==
    // '''Normal'''
    ("1P 3M 5P 7m", "dominant seventh", &["7", "dom"]),
    ("1P 3M 5P 7m 9M", "dominant ninth", &["9"]),
    ("1P 3M 5P 7m 9M 13M", "dominant thirteenth", &["13"]),
    ("1P 3M 5P 7m 11A", "lydian dominant seventh", &["7#11", "7#4"]),
    // '''Altered'''
    ("1P 3M 5P 7m 9m", "dominant flat ninth", &["7b9"]),
    ("1P 3M 5P 7m 9A", "dominant sharp ninth", &["7#9"]),
    ("1P 3M 7m 9m", "altered", &["alt7"]),
    // '''Suspended'''
    ("1P 4P 5P", "suspended fourth", &["sus4", "sus"]),
    ("1P 2M 5P", "suspended second", &["sus2"]),
    ("1P 4P 5P 7m", "suspended fourth seventh", &["7sus4", "7sus"]),
    ("1P 5P 7m 9M 11P", "eleventh", &["11"]),
    ("1P 4P 5P 7m 9m", "suspended fourth flat ninth", &["7b9sus4", "b9sus", "phryg", "7b9sus", "7susb9"]),
    // ==Other==
    ("1P 5P", "fifth", &["5"]),
    ("1P 3M 5A", "augmented", &["aug", "+", "+5", "^#5"]),
    ("1P 3m 5A", "minor augmented", &["m#5", "-#5", "m+"]),
    ("1P 3M 5A 7M", "augmented seventh", &["maj7#5", "maj7+5", "+maj7", "^7#5"]),
    ("1P 3M 5P 7M 9M 11A", "major sharp eleventh (lydian)", &["maj9#11", "Δ9#11", "^9#11"]),
    // ==Types without a long name==
    ("1P 2M 4P 5P", "", &["sus24", "sus4add9"]),
    ("1P 3M 5A 7M 9M", "", &["maj9#5", "Maj9#5"]),
    ("1P 3M 5A 7m", "seventh augmented fifth", &["7#5", "+7", "7+", "7aug", "aug7"]),
    ("1P 3M 5A 7m 9A", "", &["7#5#9", "7#9#5", "7alt"]),
    ("1P 3M 5A 7m 9M", "", &["9#5", "9+"]),
    ("1P 3M 5A 7m 9M 11A", "", &["9#5#11"]),
    ("1P 3M 5A 7m 9m", "", &["7#5b9", "7b9#5"]),
    ("1P 3M 5A 7m 9m 11A", "", &["7#5b9#11"]),
    ("1P 3M 5A 9A", "", &["+add#9"]),
    ("1P 3M 5A 9M", "", &["M#5add9", "+add9"]),
    ("1P 3M 5P 6M 11A", "", &["M6#11", "6#11"]),
    ("1P 3M 5P 6M 7M 9M", "", &["M7add13"]),
    ("1P 3M 5P 6M 9M 11A", "", &["69#11"]),
    ("1P 3m 5P 6M 9M", "", &["m69", "-69"]),
    ("1P 3M 5P 6m 7m", "", &["7b6"]),
    ("1P 3M 5P 7M 9A 11A", "", &["maj7#9#11"]),
    ("1P 3M 5P 7M 9M 11A 13M", "", &["M13#11", "maj13#11", "M13+4", "M13#4", "^13#11"]),
    ("1P 3M 5P 7M 9m", "", &["M7b9"]),
    ("1P 3M 5P 7m 11A 13m", "", &["7#11b13"]),
    ("1P 3M 5P 7m 13M", "", &["7add6", "67", "7add13"]),
    ("1P 3M 5P 7m 9A 11A", "", &["7#9#11"]),
    ("1P 3M 5P 7m 9A 11A 13M", "", &["13#9#11"]),
    ("1P 3M 5P 7m 9A 11A 13m", "", &["7#9#11b13"]),
    ("1P 3M 5P 7m 9A 13M", "", &["13#9"]),
    ("1P 3M 5P 7m 9A 13m", "", &["7#9b13"]),
    ("1P 3M 5P 7m 9M 11A", "", &["9#11", "9+4", "9#4"]),
    ("1P 3M 5P 7m 9M 11A 13M", "", &["13#11", "13+4", "13#4"]),
    ("1P 3M 5P 7m 9M 11A 13m", "", &["9#11b13"]),
    ("1P 3M 5P 7m 9m 11A", "", &["7b9#11"]),
    ("1P 3M 5P 7m 9m 11A 13M", "", &["13b9#11"]),
    ("1P 3M 5P 7m 9m 11A 13m", "", &["7b9b13#11", "7b9#11b13"]),
    ("1P 3M 5P 7m 9m 13M", "", &["13b9"]),
    ("1P 3M 5P 7m 9m 13m", "", &["7b9b13"]),
    ("1P 3M 5P 7m 9m 9A", "", &["7b9#9"]),
    ("1P 3M 5P 9M", "", &["Madd9", "2", "add9", "add2"]),
    ("1P 3M 4P 5P", "", &["Madd4", "add4"]),
    ("1P 3M 4P 5P 7m", "", &["7susadd3", "7sus4add3"]),
    ("1P 3M 5P 9m", "", &["Maddb9"]),
    ("1P 3M 5d", "", &["Mb5"]),
    ("1P 3M 5d 6M 7m 9M", "", &["13b5"]),
    ("1P 3M 5d 7M", "", &["M7b5", "maj7b5", "^7b5"]),
    ("1P 3M 5d 7M 9M", "", &["M9b5"]),
    ("1P 3M 5d 7m", "", &["7b5"]),
    ("1P 3M 5d 7m 9M", "", &["9b5"]),
    ("1P 3M 7m", "", &["7no5"]),
    ("1P 3M 7m 13m", "", &["7b13"]),
    ("1P 3M 7m 9M", "", &["9no5"]),
    ("1P 3M 7m 9M 13M", "", &["13no5"]),
    ("1P 3M 7m 9M 13m", "", &["9b13"]),
    ("1P 3m 4P 5P", "", &["madd4", "-add4"]),
    ("1P 3m 5P 6m 7M", "", &["mMaj7b6"]),
    ("1P 3m 5P 6m 7M 9M", "", &["mMaj9b6"]),
    ("1P 3m 5P 7m 11P", "", &["m7add11", "m7add4"]),
    ("1P 3m 5P 9M", "", &["madd9", "madd2", "-add9", "-add2"]),
    ("1P 3m 5d 6M 7M", "", &["o7M7"]),
    ("1P 3m 5d 7M", "", &["oM7", "o^7"]),
    ("1P 3m 6m 7M", "", &["mb6M7"]),
    ("1P 3m 6m 7m", "", &["m7#5"]),
    ("1P 3m 6m 7m 9M", "", &["m9#5"]),
    ("1P 3m 5A 7m 9M 11P", "", &["m11A"]),
    ("1P 3m 6m 9m", "", &["mb6b9"]),
    ("1P 3m 5d 7m 9M", "", &["m9b5", "h9", "ø9"]),
    ("1P 4P 5A 7M", "", &["M7#5sus4"]),
    ("1P 4P 5A 7M 9M", "", &["M9#5sus4"]),
    ("1P 4P 5A 7m", "", &["7#5sus4"]),
    ("1P 4P 5P 7M", "", &["M7sus4"]),
    ("1P 4P 5P 7M 9M", "", &["M9sus4"]),
    ("1P 4P 5P 7m 9M", "", &["9sus4", "9sus"]),
    ("1P 4P 5P 7m 9M 13M", "", &["13sus4", "13sus"]),
    ("1P 4P 5P 7m 9m 13m", "", &["7sus4b9b13", "7b9b13sus4", "7susb9b13"]),
    ("1P 4P 7m 10m", "", &["quartal", "4"]),
    ("1P 5P 7m 9m 11P", "", &["11b9"]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch_interval::interval;

    #[test]
    fn test_names() {
        assert_eq!(
            &names()[..5],
            [
                "fifth",
                "suspended fourth",
                "suspended fourth seventh",
                "augmented",
                "major seventh flat sixth",
            ]
        );
    }

    #[test]
    fn test_symbols() {
        assert_eq!(&symbols()[..3], ["5", "M7#5sus4", "7#5sus4"]);
    }

    #[test]
    fn test_all_length() {
        assert_eq!(all().len(), 115);
    }

    #[test]
    fn test_get_major() {
        let c = get("major").unwrap();
        assert_eq!(c.name, "major");
        assert_eq!(c.set_num, 2192);
        assert_eq!(c.quality, ChordQuality::Major);
        assert_eq!(c.intervals, ["1P", "3M", "5P"]);
        assert_eq!(c.aliases, ["M", "^", "", "maj"]);
        assert_eq!(c.chroma, "100010010000");
        assert_eq!(c.normalized, "100001000100");
    }

    #[test]
    fn test_get_by_alias_chroma_and_set_num() {
        let num = get("major").unwrap().set_num;
        assert_eq!(get("M").unwrap().set_num, num);
        assert_eq!(get("100010010000").unwrap().set_num, num);
        assert_eq!(get("2192").unwrap().set_num, num);
    }

    #[test]
    fn test_unknown_is_none() {
        assert!(get("unknown chord").is_none());
    }

    #[test]
    fn test_no_repeated_intervals() {
        let mut ivls: Vec<&str> = DATA.iter().map(|&(i, _, _)| i).collect();
        ivls.sort();
        for w in ivls.windows(2) {
            assert_ne!(w[0], w[1]);
        }
    }

    #[test]
    fn test_all_have_abbreviatures() {
        for &(_, _, aliases) in DATA {
            assert!(!aliases.is_empty());
            assert!(aliases.iter().any(|a| !a.trim().is_empty()));
        }
    }

    #[test]
    fn test_intervals_ascending() {
        for &(ivls, _, _) in DATA {
            let semis: Vec<i32> = ivls
                .split(' ')
                .map(|i| interval(i).map(|iv| iv.semitones).unwrap_or(0))
                .collect();
            for w in semis.windows(2) {
                assert!(w[0] < w[1], "intervals not ascending in {ivls:?}");
            }
        }
    }

    fn families(symbols: &str) -> Vec<ChordFamily> {
        symbols
            .split(' ')
            .map(|s| {
                get(s)
                    .unwrap_or_else(|| panic!("no chord type {s}"))
                    .family()
            })
            .collect()
    }

    fn complexities(symbols: &str) -> Vec<u32> {
        symbols
            .split(' ')
            .map(|s| {
                get(s)
                    .unwrap_or_else(|| panic!("no chord type {s}"))
                    .complexity()
            })
            .collect()
    }

    #[test]
    fn test_family() {
        let all_are = |family: ChordFamily, symbols: &str| {
            let n = symbols.split(' ').count();
            assert_eq!(families(symbols), vec![family; n], "{symbols}");
        };
        all_are(
            ChordFamily::Major,
            "M maj7 6 69 add9 maj9 maj13 maj#4 M7b5 Mb5 Madd4 M7b6",
        );
        all_are(
            ChordFamily::Minor,
            "m m7 m6 mMaj7 m9 m11 m13 madd9 m#5 m7#5 mb6",
        );
        all_are(
            ChordFamily::Dominant,
            "7 9 13 7b9 7#9 7#11 7b5 7#5 aug7 7alt alt7 7no5 7susadd3",
        );
        all_are(ChordFamily::HalfDiminished, "m7b5 m9b5");
        all_are(ChordFamily::Diminished, "dim dim7 oM7 o7M7");
        all_are(ChordFamily::Augmented, "aug maj7#5 maj9#5 +add9");
        all_are(
            ChordFamily::Suspended,
            "sus4 sus2 sus24 7sus4 9sus4 13sus4 7b9sus 11 11b9",
        );
        all_are(ChordFamily::Power, "5");
        // spelled with a minor third (10m)
        assert_eq!(get("quartal").unwrap().family(), ChordFamily::Minor);
    }

    #[test]
    fn test_m9b5_is_half_diminished_with_a_ninth() {
        // the symbol used to be a minor seventh flat five with a second
        let m9b5 = get("m9b5").unwrap();
        assert_eq!(m9b5.intervals, ["1P", "3m", "5d", "7m", "9M"]);
        assert_eq!(m9b5.family(), ChordFamily::HalfDiminished);
        assert_eq!(m9b5.aliases, ["m9b5", "h9", "ø9"]);
        assert_eq!(get("h9"), Some(m9b5));
        assert_eq!(get("ø9"), Some(m9b5));
    }

    #[test]
    fn test_family_from_intervals() {
        assert_eq!(family(&[]), None);
        assert_eq!(family(&["1P", "5P"]), Some(ChordFamily::Power));
        assert_eq!(family(&["1P", "3M", "5A"]), Some(ChordFamily::Augmented));
        assert_eq!(family(&["1P", "5d", "7m"]), Some(ChordFamily::Dominant));
        assert_eq!(family(&["1P", "5d", "7M"]), Some(ChordFamily::Major));
        assert_eq!(family(&["1P", "5d"]), Some(ChordFamily::Diminished));
        assert_eq!(family(&["1P", "5A"]), Some(ChordFamily::Augmented));
        assert_eq!(family(&["1P", "7m"]), Some(ChordFamily::Dominant));
        assert_eq!(family(&["1P", "7M"]), Some(ChordFamily::Major));
    }

    #[test]
    fn test_family_display() {
        let shown: Vec<String> = [
            ChordFamily::Major,
            ChordFamily::Minor,
            ChordFamily::Dominant,
            ChordFamily::HalfDiminished,
            ChordFamily::Diminished,
            ChordFamily::Augmented,
            ChordFamily::Suspended,
            ChordFamily::Power,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(
            shown,
            [
                "major",
                "minor",
                "dominant",
                "half-diminished",
                "diminished",
                "augmented",
                "suspended",
                "power",
            ]
        );
    }

    #[test]
    fn test_family_of_a_type_without_intervals_is_power() {
        let mut t = get("major").unwrap().clone();
        t.intervals.clear();
        assert_eq!(t.family(), ChordFamily::Power);
        assert_eq!(t.complexity(), 0);
    }

    #[test]
    fn test_every_chord_type_has_a_family() {
        for t in all() {
            let ivls: Vec<&str> = t.intervals.iter().map(String::as_str).collect();
            assert_eq!(family(&ivls), Some(t.family()), "{}", t.name);
        }
    }

    #[test]
    fn test_complexity_triads_and_sevenths() {
        assert_eq!(complexities("M m dim sus4 sus2 5"), [0; 6]);
        assert_eq!(complexities("maj7 7 m7 m7b5 6 m6 add9 7sus4"), [1; 8]);
    }

    #[test]
    fn test_complexity_chromatic_notes_count_2() {
        let table: &[(&str, u32)] = &[
            ("aug", 2),
            ("Mb5", 2),
            ("m#5", 2),
            ("dim7", 3),
            ("mMaj7", 3),
            ("maj7#5", 3),
            ("7#5", 3),
            ("7b9", 4),
            ("7#9", 4),
            ("7#11", 4),
            ("7#5#9", 6),
            ("7b9#11", 7),
            ("13b9#11", 8),
            ("7#9#11b13", 10),
        ];
        for &(symbol, expected) in table {
            assert_eq!(get(symbol).unwrap().complexity(), expected, "{symbol}");
        }
    }

    #[test]
    fn test_complexity_diatonic_extensions_count_1() {
        assert_eq!(
            complexities("maj9 9 m9 69 maj#4 13 maj13 m11"),
            [2, 2, 2, 2, 2, 3, 3, 3]
        );
    }

    #[test]
    fn test_complexity_from_intervals() {
        // the spelling matters, not only the pitch classes:
        // C E Gb has a chromatic note, C E F# is in G major
        assert_eq!(complexity(&["1P", "3M", "5d"]), 2);
        assert_eq!(complexity(&["1P", "3M", "4A"]), 0);
        assert_eq!(complexity(&["1P", "3M", "5P", "7M", "9M"]), 2);
        assert_eq!(complexity(&["1P", "3m", "5d", "7d"]), 3);
        assert_eq!(complexity(&["1P", "3M", "5P", "8P"]), 0);
        assert_eq!(complexity(&["1P", "x"]), 0);
        assert_eq!(complexity(&[]), 0);
    }

    #[test]
    fn test_complexity_sort() {
        let mut sorted: Vec<&ChordType> = all().iter().collect();
        sorted.sort_by_key(|t| t.complexity());
        let of = |c: u32| -> Vec<&str> {
            sorted
                .iter()
                .filter(|t| t.complexity() == c)
                .map(|t| t.aliases[0].as_str())
                .collect()
        };
        for s in ["M", "m", "dim", "sus4", "sus2", "5"] {
            assert!(of(0).contains(&s), "{s}");
        }
        for s in ["maj7", "7", "m7", "m7b5", "6", "m6"] {
            assert!(of(1).contains(&s), "{s}");
        }
        // the seven types with complexity 0 come first
        let first: Vec<&str> = sorted[..7].iter().map(|t| t.aliases[0].as_str()).collect();
        assert_eq!(first, of(0));
        // the most complex type is the only one with complexity 10
        assert_eq!(sorted.last().unwrap().complexity(), 10);
        assert_eq!(of(10), ["7#9#11b13"]);
    }

    #[test]
    fn test_chart_qualities() {
        let intervals = |name: &str| get(name).unwrap().intervals.join(" ");
        let table: &[(&str, &str)] = &[
            ("-b6", "1P 3m 5P 6m"),
            ("-7b6", "1P 3m 5P 6m 7m"),
            ("-9b6", "1P 3m 5P 6m 7m 9M"),
            ("-^11", "1P 3m 5P 7M 9M 11P"),
            ("-^13", "1P 3m 5P 7M 9M 13M"),
            ("-add2", "1P 3m 5P 9M"),
            ("-add4", "1P 3m 4P 5P"),
            ("add4", "1P 3M 4P 5P"),
            ("7susadd3", "1P 3M 4P 5P 7m"),
            ("7susb9", "1P 4P 5P 7m 9m"),
            ("7susb9b13", "1P 4P 5P 7m 9m 13m"),
            ("^7#9", "1P 3M 5P 7M 9A"),
            ("^7b5", "1P 3M 5d 7M"),
            ("^13#11", "1P 3M 5P 7M 9M 11A 13M"),
            ("h9", "1P 3m 5d 7m 9M"),
            ("o^7", "1P 3m 5d 7M"),
        ];
        for &(symbol, expected) in table {
            assert_eq!(intervals(symbol), expected, "{symbol}");
        }
    }

    #[test]
    fn test_a_b5_in_a_symbol_is_a_diminished_fifth() {
        // "7b5b9" isn't "7b9#11": a b5 replaces the fifth, a #11 is added to it
        for &(ivls, _, aliases) in DATA {
            if aliases.iter().any(|a| a.contains("b5")) {
                assert!(ivls.split(' ').any(|i| i == "5d"), "{ivls}");
            }
        }
        assert!(get("7b5b9").is_none());
        assert!(get("7b9b5").is_none());
        assert!(get("7b5b13").is_none());
        assert!(get("M6b5").is_none());
        assert_eq!(
            get("7b9#11").unwrap().intervals.join(" "),
            "1P 3M 5P 7m 9m 11A"
        );
    }

    #[test]
    fn test_new_types_and_first_aliases() {
        assert_eq!(get("maj11").unwrap().name, "major eleventh");
        assert_eq!(get("maj7#9").unwrap().name, "major seventh sharp ninth");
        assert_eq!(get("mMaj11").unwrap().name, "minor/major eleventh");
        assert_eq!(get("mMaj13").unwrap().name, "minor/major thirteenth");
        assert_eq!(get("mb6").unwrap().name, "minor flat sixth");
        assert_eq!(get("m7b6").unwrap().name, "minor seventh flat sixth");
        assert_eq!(get("m9b6").unwrap().name, "minor ninth flat sixth");
        assert_eq!(get("7#5").unwrap().name, "seventh augmented fifth");
        // the first alias is the printed symbol
        assert_eq!(get("m/ma7").unwrap().aliases[0], "mMaj7");
        assert_eq!(get("b9sus").unwrap().aliases[0], "7b9sus4");
        assert_eq!(get("4").unwrap().aliases[0], "quartal");
    }
}
