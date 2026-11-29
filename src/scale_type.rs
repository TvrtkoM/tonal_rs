//! The scale dictionary — a table of known scale types.
//!
//! Look up a [`ScaleType`] by name, alias, chroma or set number with [`get`],
//! or enumerate the dictionary with [`names`] and [`all`]. This is the
//! abstract counterpart to the [`scale`](crate::scale) module, which pairs a
//! scale type with a tonic to yield actual notes.

use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

use crate::{pcset, pitch::Named};

/// A scale type: an abstract scale (its intervals) without a tonic.
#[derive(Debug, Clone)]
pub struct ScaleType {
    /// The canonical name, e.g. `"major"`.
    pub name: String,
    /// The set number (a 12-bit chroma read as an integer).
    pub set_num: i32,
    /// The 12-character chroma bitmap, e.g. `"101011010101"`.
    pub chroma: String,
    /// The chroma rotated so the lowest bit is set (rotation-invariant form).
    pub normalized: String,
    /// The intervals from the tonic, e.g. `["1P", "2M", "3M", …]`.
    pub intervals: Vec<String>,
    /// Alternative names, e.g. `["ionian"]` for `"major"`.
    pub aliases: Vec<String>,
}

impl ScaleType {
    /// The name of the scale family this scale type is a mode of, such as
    /// `"harmonic major"` for `dorian b5`. It is `Some` exactly when
    /// [`degree`](ScaleType::degree) is.
    ///
    /// The family is the parent scale's name, found from the pitch classes
    /// alone, so it is `None` for a scale that isn't a mode of a listed
    /// family (`chromatic`).
    ///
    /// ```rust
    /// use tonal_rs::scale_type;
    /// assert_eq!(scale_type::get("dorian").unwrap().family(), Some("major"));
    /// assert_eq!(scale_type::get("chromatic").unwrap().family(), None);
    /// ```
    pub fn family(&self) -> Option<&'static str> {
        FAMILY_INDEX.get(&self.chroma).map(|&(family, _)| family)
    }

    /// The 1-based position of this scale type among the modes of its
    /// [`family`](ScaleType::family): 1 for the parent scale itself, 2 for its
    /// second mode, and so on. It is `Some` exactly when `family` is.
    ///
    /// ```rust
    /// use tonal_rs::scale_type;
    /// assert_eq!(scale_type::get("major").unwrap().degree(), Some(1));
    /// assert_eq!(scale_type::get("minor").unwrap().degree(), Some(6));
    /// assert_eq!(scale_type::get("chromatic").unwrap().degree(), None);
    /// ```
    pub fn degree(&self) -> Option<u32> {
        FAMILY_INDEX.get(&self.chroma).map(|&(_, degree)| degree)
    }
}

impl Named for ScaleType {
    fn name(&self) -> std::borrow::Cow<'_, str> {
        Cow::from(self.name.as_str())
    }
}

impl std::fmt::Display for ScaleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

// The scale dictionary is a fixed, read-only table built once from `DATA`.
struct Dictionary {
    scales: Vec<ScaleType>,
    // name / alias / chroma / set-num (stringified) -> index into `scales`
    index: HashMap<String, usize>,
}

static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(build_dictionary);

fn build_dictionary() -> Dictionary {
    let mut scales: Vec<ScaleType> = Vec::with_capacity(DATA.len());
    let mut index: HashMap<String, usize> = HashMap::new();

    for &(ivls, name, aliases) in DATA {
        let intervals: Vec<String> = ivls.split(' ').map(String::from).collect();
        let refs: Vec<&str> = ivls.split(' ').collect();

        // every entry in DATA is a valid pitch class set, so this never fails
        let Some(pcs) = pcset::get(&refs[..]) else {
            continue;
        };

        // NOTE: keep the *declared* intervals, not the pcset-derived ones —
        // the pcset intervals are canonicalised from the chroma and would lose
        // the scale's intended enharmonic spelling (e.g. augmented's "2A").
        let scale = ScaleType {
            name: name.to_string(),
            set_num: pcs.set_num,
            chroma: pcs.chroma,
            normalized: pcs.normalized,
            intervals,
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
        };

        let i = scales.len();
        let _ = index.insert(scale.name.clone(), i);
        let _ = index.insert(scale.chroma.clone(), i);
        let _ = index.insert(scale.set_num.to_string(), i);
        for alias in &scale.aliases {
            let _ = index.insert(alias.clone(), i);
        }
        scales.push(scale);
    }

    Dictionary { scales, index }
}

/// Look up a scale type by name, alias, chroma, or set-number (as a string).
///
/// Returns `None` for an unknown scale type.
///
/// ```rust
/// use tonal_rs::scale_type;
/// assert_eq!(scale_type::get("major").unwrap().aliases, ["ionian"]);
/// assert!(scale_type::get("unknown").is_none());
/// ```
pub fn get(name: &str) -> Option<&'static ScaleType> {
    let i = *DICTIONARY.index.get(name)?;
    Some(&DICTIONARY.scales[i])
}

/// All scale-type names, in dictionary order.
pub fn names() -> Vec<&'static str> {
    DICTIONARY.scales.iter().map(|s| s.name.as_str()).collect()
}

/// All scale types, in dictionary order.
pub fn all() -> &'static [ScaleType] {
    &DICTIONARY.scales
}

/// Every key the dictionary is indexed by (names, aliases, chromas, set-nums).
/// Order is unspecified.
pub fn keys() -> Vec<&'static str> {
    DICTIONARY.index.keys().map(|k| k.as_str()).collect()
}

// The parent scale of each family of modes: (intervals, name).
const FAMILIES: &[(&str, &str)] = &[
    ("1P 2M 3M 4P 5P 6M 7M", "major"),
    ("1P 2M 3m 4P 5P 6M 7M", "melodic minor"),
    ("1P 2M 3m 4P 5P 6m 7M", "harmonic minor"),
    ("1P 2M 3M 4P 5P 6m 7M", "harmonic major"),
    ("1P 2m 3m 4P 5P 6M 7M", "neapolitan major"),
    ("1P 2m 3m 4P 5P 6m 7M", "neapolitan minor"),
    ("1P 2m 3M 4P 5P 6m 7M", "double harmonic major"),
    ("1P 2M 3M 5P 6M", "major pentatonic"),
];

// chroma -> (family name, 1-based degree), for every rotation of every family
// parent. Looked up by chroma, so a mode the dictionary lacks matches nothing.
static FAMILY_INDEX: LazyLock<HashMap<String, (&'static str, u32)>> = LazyLock::new(|| {
    let mut index = HashMap::new();
    for &(ivls, family) in FAMILIES {
        let refs: Vec<&str> = ivls.split(' ').collect();
        for (i, chroma) in pcset::modes(&refs[..], true).into_iter().enumerate() {
            let _ = index.insert(chroma, (family, i as u32 + 1));
        }
    }
    index
});

// Format: (intervals, name, aliases)
#[rustfmt::skip]
const DATA: &[(&str, &str, &[&str])] = &[
    // Basic scales
    ("1P 2M 3M 5P 6M", "major pentatonic", &["pentatonic"]),
    ("1P 2M 3M 4P 5P 6M 7M", "major", &["ionian"]),
    ("1P 2M 3m 4P 5P 6m 7m", "minor", &["aeolian"]),

    // Jazz common scales
    ("1P 2M 3m 3M 5P 6M", "major blues", &[]),
    ("1P 3m 4P 5d 5P 7m", "minor blues", &["blues"]),
    ("1P 2M 3m 4P 5P 6M 7M", "melodic minor", &[]),
    ("1P 2M 3m 4P 5P 6m 7M", "harmonic minor", &[]),
    ("1P 2M 3M 4P 5P 6M 7m 7M", "bebop", &[]),
    ("1P 2M 3m 4P 5d 6m 6M 7M", "diminished", &["whole-half diminished"]),

    // Modes
    ("1P 2M 3m 4P 5P 6M 7m", "dorian", &[]),
    ("1P 2M 3M 4A 5P 6M 7M", "lydian", &[]),
    ("1P 2M 3M 4P 5P 6M 7m", "mixolydian", &["dominant"]),
    ("1P 2m 3m 4P 5P 6m 7m", "phrygian", &[]),
    ("1P 2m 3m 4P 5d 6m 7m", "locrian", &[]),

    // 5-note scales
    ("1P 3M 4P 5P 7M", "ionian pentatonic", &[]),
    ("1P 3M 4P 5P 7m", "mixolydian pentatonic", &["indian"]),
    ("1P 2M 4P 5P 6M", "ritusen", &[]),
    ("1P 2M 4P 5P 7m", "egyptian", &[]),
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    ("1P 3M 4P 5d 7m", "neapolitan major pentatonic", &[]),
    ("1P 3m 4P 5P 6m", "vietnamese 1", &[]),
    ("1P 2m 3m 5P 6m", "pelog", &[]),
    ("1P 2m 4P 5P 6m", "kumoijoshi", &[]),
    ("1P 2M 3m 5P 6m", "hirajoshi", &[]),
    ("1P 2m 4P 5d 7m", "iwato", &[]),
    ("1P 2m 4P 5P 7m", "in-sen", &[]),
    ("1P 3M 4A 5P 7M", "lydian pentatonic", &["chinese"]),
    ("1P 3m 4P 6m 7m", "malkos raga", &[]),
    ("1P 3m 4P 5d 7m", "locrian pentatonic", &["minor seven flat five pentatonic"]),
    ("1P 3m 4P 5P 7m", "minor pentatonic", &["vietnamese 2"]),
    ("1P 3m 4P 5P 6M", "minor six pentatonic", &[]),
    ("1P 2M 3m 5P 6M", "flat three pentatonic", &["kumoi"]),
    ("1P 2M 3M 5P 6m", "flat six pentatonic", &[]),
    ("1P 2m 3M 5P 6M", "scriabin", &[]),
    ("1P 3M 5d 6m 7m", "whole tone pentatonic", &[]),
    ("1P 3M 4A 5A 7M", "lydian #5p pentatonic", &[]),
    ("1P 3M 4A 5P 7m", "lydian dominant pentatonic", &[]),
    ("1P 3m 4P 5P 7M", "minor #7m pentatonic", &[]),
    ("1P 3m 4d 5d 7m", "super locrian pentatonic", &[]),

    // 6-note scales
    ("1P 2M 3m 4P 5P 7M", "minor hexatonic", &[]),
    ("1P 2A 3M 5P 5A 7M", "augmented", &[]),
    ("1P 2M 4P 5P 6M 7m", "piongio", &[]),
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    ("1P 2m 3M 4A 6M 7m", "prometheus neapolitan", &[]),
    ("1P 2M 3M 4A 6M 7m", "prometheus", &[]),
    ("1P 2m 3M 5d 6m 7m", "mystery #1", &[]),
    ("1P 2m 3M 4P 5A 6M", "six tone symmetric", &[]),
    ("1P 2M 3M 4A 5A 6A", "whole tone", &["messiaen's mode #1"]),
    ("1P 2m 4P 4A 5P 7M", "messiaen's mode #5", &[]),

    // 7-note scales
    ("1P 2M 3M 4P 5d 6m 7m", "locrian major", &["arabian"]),
    ("1P 2m 3M 4A 5P 6m 7M", "double harmonic lydian", &[]),
    ("1P 2m 2A 3M 4A 6m 7m", "altered", &["super locrian", "diminished whole tone", "pomeroy"]),
    ("1P 2M 3m 4P 5d 6m 7m", "locrian #2", &["half-diminished", "aeolian b5"]),
    ("1P 2M 3M 4P 5P 6m 7m", "mixolydian b6", &["melodic minor fifth mode", "hindu"]),
    ("1P 2M 3M 4A 5P 6M 7m", "lydian dominant", &["lydian b7", "overtone"]),
    ("1P 2M 3M 4A 5A 6M 7M", "lydian augmented", &[]),
    ("1P 2m 3m 4P 5P 6M 7m", "dorian b2", &["phrygian #6", "melodic minor second mode"]),
    ("1P 2m 3m 4d 5d 6m 7d", "ultralocrian", &["superlocrian bb7", "superlocrian diminished"]),
    ("1P 2m 3m 4P 5d 6M 7m", "locrian 6", &["locrian natural 6", "locrian sharp 6"]),
    ("1P 2A 3M 4P 5P 5A 7M", "augmented heptatonic", &[]),
    // Source https://en.wikipedia.org/wiki/Ukrainian_Dorian_scale
    ("1P 2M 3m 4A 5P 6M 7m", "dorian #4", &["ukrainian dorian", "romanian minor", "altered dorian"]),
    ("1P 2M 3m 4A 5P 6M 7M", "lydian diminished", &["lydian b3"]),
    ("1P 2M 3M 4A 5A 7m 7M", "leading whole tone", &["lydian augmented #6"]),
    ("1P 2M 3M 4A 5P 6m 7m", "lydian minor", &[]),
    ("1P 2m 3M 4P 5P 6m 7m", "phrygian dominant", &["spanish", "phrygian major", "freygish", "spanish gypsy"]),
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    ("1P 2m 3m 4P 5P 6m 7M", "neapolitan minor", &["balinese"]),
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    ("1P 2m 3m 4P 5P 6M 7M", "neapolitan major", &[]),
    ("1P 2M 3M 4P 5P 6m 7M", "harmonic major", &[]),
    ("1P 2m 3M 4P 5P 6m 7M", "double harmonic major", &["gypsy", "byzantine", "gypsy major"]),
    ("1P 2M 3m 4A 5P 6m 7M", "hungarian minor", &[]),
    ("1P 2A 3M 4A 5P 6M 7m", "hungarian major", &[]),
    ("1P 2m 3M 4P 5d 6M 7m", "oriental", &[]),
    ("1P 2m 3m 3M 4A 5P 7m", "flamenco", &[]),
    ("1P 2m 3m 4A 5P 6m 7M", "todi raga", &[]),
    ("1P 2m 3M 4P 5d 6m 7M", "persian", &[]),
    ("1P 2m 3M 5d 6m 7m 7M", "enigmatic", &[]),
    ("1P 2M 3M 4P 5A 6M 7M", "major augmented", &["major #5", "ionian augmented", "ionian #5"]),
    ("1P 2A 3M 4A 5P 6M 7M", "lydian #9", &[]),

    // Modes of harmonic major (2, 3, 5, 6 and 7; 4 is lydian diminished)
    // Source: https://en.wikipedia.org/wiki/Harmonic_major_scale
    ("1P 2M 3m 4P 5d 6M 7m", "dorian b5", &[]),
    ("1P 2m 3m 4d 5P 6m 7m", "phrygian b4", &[]),
    ("1P 2m 3M 4P 5P 6M 7m", "mixolydian b2", &["mixolydian b9"]),
    ("1P 2A 3M 4A 5A 6M 7M", "lydian augmented #2", &["lydian #2 #5"]),
    ("1P 2m 3m 4P 5d 6m 7d", "locrian bb7", &[]),

    // Modes of neapolitan major (3, 6 and 7; 2 is leading whole tone, 4 lydian
    // minor and 5 locrian major)
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    ("1P 2M 3M 4A 5A 6M 7m", "lydian augmented dominant", &["lydian #5 b7", "mixolydian #4 #5"]),
    ("1P 2M 3m 4d 5d 6m 7m", "locrian #2 b4", &["half-diminished b4", "semilocrian b4"]),
    ("1P 2m 3d 4d 5d 6m 7m", "altered bb3", &["superlocrian bb3"]),

    // Modes of neapolitan minor (2 to 7)
    // Source: https://en.wikipedia.org/wiki/Neapolitan_scale
    // Mode 4 is also called "hungarian gypsy", "gypsy" or "romani minor", but
    // those names also name hungarian minor and double harmonic major.
    ("1P 2M 3M 4A 5P 6A 7M", "lydian #6", &[]),
    ("1P 2M 3M 4P 5A 6M 7m", "mixolydian augmented", &["mixolydian #5"]),
    ("1P 2M 3m 4A 5P 6m 7m", "aeolian #4", &[]),
    ("1P 2m 3M 4P 5d 6m 7m", "locrian dominant", &["locrian natural 3"]),
    ("1P 2A 3M 4P 5P 6M 7M", "ionian #2", &["major #2"]),
    ("1P 2m 3d 4d 5d 6m 7d", "ultralocrian bb3", &["superlocrian bb3 bb7"]),

    // Modes of double harmonic major (2, 3, 6 and 7; 4 is hungarian minor and 5
    // oriental)
    // Source: https://en.wikipedia.org/wiki/Double_harmonic_scale
    ("1P 2A 3M 4A 5P 6A 7M", "lydian #2 #6", &[]),
    ("1P 2m 3m 4d 5P 6m 7d", "ultraphrygian", &["phrygian b4 bb7"]),
    ("1P 2A 3M 4P 5A 6M 7M", "ionian augmented #2", &["ionian #2 #5"]),
    ("1P 2m 3d 4P 5d 6m 7d", "locrian bb3 bb7", &[]),

    // 8-note scales
    ("1P 2m 2M 4P 4A 5P 6m 7M", "messiaen's mode #4", &[]),
    ("1P 2m 3M 4P 4A 5P 6m 7M", "purvi raga", &[]),
    ("1P 2m 3m 3M 4P 5P 6m 7m", "spanish heptatonic", &[]),
    ("1P 2M 3m 3M 4P 5P 6M 7m", "bebop minor", &[]),
    ("1P 2M 3M 4P 5P 5A 6M 7M", "bebop major", &[]),
    ("1P 2m 3m 4P 5d 5P 6m 7m", "bebop locrian", &[]),
    ("1P 2M 3m 4P 5P 6m 7m 7M", "minor bebop", &[]),
    ("1P 2M 3M 4P 5d 5P 6M 7M", "ichikosucho", &[]),
    ("1P 2M 3m 4P 5P 6m 6M 7M", "minor six diminished", &[]),
    ("1P 2m 3m 3M 4A 5P 6M 7m", "half-whole diminished", &["dominant diminished", "messiaen's mode #2"]),
    ("1P 3m 3M 4P 5P 6M 7m 7M", "kafi raga", &[]),
    ("1P 2M 3M 4P 4A 5A 6A 7M", "messiaen's mode #6", &[]),

    // 9-note scales
    ("1P 2M 3m 3M 4P 5d 5P 6M 7m", "composite blues", &[]),
    ("1P 2M 3m 3M 4A 5P 6m 7m 7M", "messiaen's mode #3", &[]),

    // 10-note scales
    ("1P 2m 2M 3m 4P 4A 5P 6m 6M 7M", "messiaen's mode #7", &[]),

    // 12-note scales
    ("1P 2m 2M 3m 3M 4P 5d 5P 6m 6M 7m 7M", "chromatic", &[]),
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    // mode names of a scale: the normalized-rotation chromas mapped back to
    // their dictionary names (mirrors tonal's `modes(...).map(get(...).name)`).
    fn mode_names(scale: &str) -> Vec<&'static str> {
        let base = get(scale).unwrap();
        let ivls: Vec<&str> = base.intervals.iter().map(|s| s.as_str()).collect();
        pcset::modes(&ivls[..], true)
            .iter()
            .map(|chroma| get(chroma).unwrap().name.as_str())
            .collect()
    }

    #[test]
    fn test_all_length_and_order() {
        assert_eq!(all().len(), 110);
        // dictionary order — first entry in DATA
        assert_eq!(all()[0].name, "major pentatonic");
    }

    #[test]
    fn test_get_major() {
        let major = get("major").unwrap();
        assert_eq!(major.name, "major");
        assert_eq!(major.set_num, 2773);
        assert_eq!(major.chroma, "101011010101");
        assert_eq!(major.normalized, "101010110101");
        assert_eq!(major.intervals, ["1P", "2M", "3M", "4P", "5P", "6M", "7M"]);
        assert_eq!(major.aliases, ["ionian"]);
    }

    #[test]
    fn test_get_by_alias_chroma_and_set_num() {
        let major_num = get("major").unwrap().set_num;
        // alias
        assert_eq!(get("ionian").unwrap().set_num, major_num);
        // chroma
        assert_eq!(get("101011010101").unwrap().set_num, major_num);
        // set-number as string
        assert_eq!(get("2773").unwrap().set_num, major_num);
    }

    #[test]
    fn test_unknown_is_none() {
        assert!(get("unknown").is_none());
    }

    #[test]
    fn test_major_modes() {
        assert_eq!(
            mode_names("major"),
            [
                "major",
                "dorian",
                "phrygian",
                "lydian",
                "mixolydian",
                "minor",
                "locrian",
            ]
        );
    }

    #[test]
    fn test_harmonic_minor_modes() {
        assert_eq!(
            mode_names("harmonic minor"),
            [
                "harmonic minor",
                "locrian 6",
                "major augmented",
                "dorian #4",
                "phrygian dominant",
                "lydian #9",
                "ultralocrian",
            ]
        );
    }

    #[test]
    fn test_melodic_minor_modes() {
        assert_eq!(
            mode_names("melodic minor"),
            [
                "melodic minor",
                "dorian b2",
                "lydian augmented",
                "lydian dominant",
                "mixolydian b6",
                "locrian #2",
                "altered",
            ]
        );
    }

    #[test]
    fn test_family_and_degree() {
        let ritusen = get("ritusen").unwrap();
        assert_eq!(ritusen.family(), Some("major pentatonic"));
        assert_eq!(ritusen.degree(), Some(4));
        let dorian_b5 = get("dorian b5").unwrap();
        assert_eq!(dorian_b5.family(), Some("harmonic major"));
        assert_eq!(dorian_b5.degree(), Some(2));
        // balinese is an alias of the neapolitan minor scale
        let balinese = get("balinese").unwrap();
        assert_eq!(balinese.name, "neapolitan minor");
        assert_eq!(balinese.family(), Some("neapolitan minor"));
        assert_eq!(balinese.degree(), Some(1));
        let chromatic = get("chromatic").unwrap();
        assert_eq!(chromatic.family(), None);
        assert_eq!(chromatic.degree(), None);
    }

    #[test]
    fn test_harmonic_major_modes() {
        assert_eq!(
            mode_names("harmonic major"),
            [
                "harmonic major",
                "dorian b5",
                "phrygian b4",
                "lydian diminished",
                "mixolydian b2",
                "lydian augmented #2",
                "locrian bb7",
            ]
        );
    }

    #[test]
    fn test_neapolitan_major_modes() {
        assert_eq!(
            mode_names("neapolitan major"),
            [
                "neapolitan major",
                "leading whole tone",
                "lydian augmented dominant",
                "lydian minor",
                "locrian major",
                "locrian #2 b4",
                "altered bb3",
            ]
        );
    }

    #[test]
    fn test_neapolitan_minor_modes() {
        assert_eq!(
            mode_names("neapolitan minor"),
            [
                "neapolitan minor",
                "lydian #6",
                "mixolydian augmented",
                "aeolian #4",
                "locrian dominant",
                "ionian #2",
                "ultralocrian bb3",
            ]
        );
    }

    #[test]
    fn test_double_harmonic_major_modes() {
        assert_eq!(
            mode_names("double harmonic major"),
            [
                "double harmonic major",
                "lydian #2 #6",
                "ultraphrygian",
                "hungarian minor",
                "oriental",
                "ionian augmented #2",
                "locrian bb3 bb7",
            ]
        );
    }

    #[test]
    fn test_every_mode_of_a_family_has_a_name_in_degree_order() {
        let mut families: HashMap<&str, Vec<Option<&str>>> = HashMap::new();
        for scale in all() {
            if let (Some(family), Some(degree)) = (scale.family(), scale.degree()) {
                let modes = families.entry(family).or_default();
                let at = degree as usize - 1;
                if modes.len() <= at {
                    modes.resize(at + 1, None);
                }
                assert_eq!(modes[at], None, "two {family} modes at degree {degree}");
                modes[at] = Some(scale.name.as_str());
            }
        }
        let expected: &[(&str, &[&str])] = &[
            (
                "major",
                &[
                    "major",
                    "dorian",
                    "phrygian",
                    "lydian",
                    "mixolydian",
                    "minor",
                    "locrian",
                ],
            ),
            (
                "melodic minor",
                &[
                    "melodic minor",
                    "dorian b2",
                    "lydian augmented",
                    "lydian dominant",
                    "mixolydian b6",
                    "locrian #2",
                    "altered",
                ],
            ),
            (
                "harmonic minor",
                &[
                    "harmonic minor",
                    "locrian 6",
                    "major augmented",
                    "dorian #4",
                    "phrygian dominant",
                    "lydian #9",
                    "ultralocrian",
                ],
            ),
            (
                "harmonic major",
                &[
                    "harmonic major",
                    "dorian b5",
                    "phrygian b4",
                    "lydian diminished",
                    "mixolydian b2",
                    "lydian augmented #2",
                    "locrian bb7",
                ],
            ),
            (
                "neapolitan major",
                &[
                    "neapolitan major",
                    "leading whole tone",
                    "lydian augmented dominant",
                    "lydian minor",
                    "locrian major",
                    "locrian #2 b4",
                    "altered bb3",
                ],
            ),
            (
                "neapolitan minor",
                &[
                    "neapolitan minor",
                    "lydian #6",
                    "mixolydian augmented",
                    "aeolian #4",
                    "locrian dominant",
                    "ionian #2",
                    "ultralocrian bb3",
                ],
            ),
            (
                "double harmonic major",
                &[
                    "double harmonic major",
                    "lydian #2 #6",
                    "ultraphrygian",
                    "hungarian minor",
                    "oriental",
                    "ionian augmented #2",
                    "locrian bb3 bb7",
                ],
            ),
            (
                "major pentatonic",
                &[
                    "major pentatonic",
                    "egyptian",
                    "malkos raga",
                    "ritusen",
                    "minor pentatonic",
                ],
            ),
        ];
        assert_eq!(families.len(), expected.len());
        for &(family, names) in expected {
            let got: Vec<Option<&str>> = names.iter().map(|&n| Some(n)).collect();
            assert_eq!(families[family], got, "{family}");
        }
    }

    #[test]
    fn test_family_is_the_name_of_its_first_mode() {
        for scale in all() {
            let Some(family) = scale.family() else {
                continue;
            };
            let parent = get(family).unwrap_or_else(|| panic!("no scale type {family}"));
            assert_eq!(parent.name, family);
            assert_eq!(parent.family(), Some(family));
            assert_eq!(parent.degree(), Some(1));
        }
    }

    #[test]
    fn test_family_matches_by_pitch_classes() {
        // a dorian b5 spelled out matches whatever the dictionary calls it
        let ivls = ["1P", "2M", "3m", "4P", "5d", "6M", "7m"];
        let chroma = pcset::get(&ivls[..]).unwrap().chroma;
        assert_eq!(FAMILY_INDEX.get(&chroma), Some(&("harmonic major", 2)));
    }

    #[test]
    fn test_every_name_and_alias_belongs_to_one_scale() {
        let mut seen: HashSet<&str> = HashSet::new();
        for &(_, name, aliases) in DATA {
            for n in std::iter::once(&name).chain(aliases) {
                assert!(seen.insert(n), "{n} names two scale types");
            }
            for alias in aliases {
                assert_eq!(get(alias).unwrap().name, name);
            }
        }
    }

    #[test]
    fn test_every_pitch_class_set_is_one_scale() {
        let chromas: HashSet<&str> = all().iter().map(|s| s.chroma.as_str()).collect();
        assert_eq!(chromas.len(), all().len());
        assert_eq!(all().len(), DATA.len());
    }
}
