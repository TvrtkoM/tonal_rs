//! Roman-numeral analysis of a chord in a key: every reading of what the
//! chord does there, ranked.

use crate::chord::{ChordScaleOptions, chord_scale, chord_scales, get as get_chord, tokenize};
use crate::chord_type::{ChordFamily, ChordQuality};
use crate::note::transpose;
use crate::pitch_distance::distance;
use crate::pitch_interval::interval;
use crate::pitch_note::note;
use crate::progression::from_roman_numerals;
use crate::roman_numeral::get as roman;
use crate::scale_type::get as scale_type;

use super::{KeyScale, harmonic_scale, major_scale, melodic_scale, natural_scale};

/// Where a reading of a chord in a key comes from, as returned in
/// [`ChordReading::source`].
///
/// Its `Display` prints tonal's name: `"diatonic"`, `"secondary dominant"`,
/// `"tritone substitute"`, `"related ii"`, `"borrowed"`, `"backdoor"`,
/// `"passing diminished"`, `"common-tone diminished"` and `"chromatic"`.
///
/// ```rust
/// use tonal_rs::key::ChordSource;
/// assert_eq!(ChordSource::CommonToneDiminished.to_string(), "common-tone diminished");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordSource {
    /// Every note in a scale of the key, the root on a degree: `Dm7` in C.
    Diatonic,
    /// A dominant or major triad a 5th above a degree whose chord is major or
    /// minor, not the tonic: `A7` in C is `V7/ii`.
    SecondaryDominant,
    /// A dominant a half step above one of those degrees or the tonic: `Db7`
    /// in C is `subV7/I`.
    TritoneSubstitute,
    /// An m7 or m7b5 a 5th above a next chord that is a secondary dominant:
    /// `Am7` before `D7` in C is `ii7/V`.
    RelatedTwo,
    /// From the parallel key, or from a parallel mode when nothing else reads
    /// the chord: `Fm7` in C is `iv7`.
    Borrowed,
    /// A dominant a whole step below the tonic, before the tonic: `Bb7 C`.
    Backdoor,
    /// A dim7 a half step below a next chord on a degree (`C#o7 Dm7`), or
    /// between two chords a whole step apart going down (`Em7 Ebo7 Dm7`).
    PassingDiminished,
    /// A dim7 on the root of the chord before or after it: `C Co7 C`.
    CommonToneDiminished,
    /// None of the above.
    Chromatic,
}

impl ChordSource {
    // The order of the readings, after the confirmed ones
    fn rank(self) -> usize {
        match self {
            ChordSource::Diatonic => 0,
            ChordSource::SecondaryDominant => 1,
            ChordSource::RelatedTwo => 2,
            ChordSource::Borrowed => 3,
            ChordSource::TritoneSubstitute => 4,
            ChordSource::Backdoor => 5,
            ChordSource::PassingDiminished => 6,
            ChordSource::CommonToneDiminished => 7,
            ChordSource::Chromatic => 8,
        }
    }

    // A reading the neighbouring chords confirm
    fn needs_neighbour(self) -> bool {
        matches!(
            self,
            ChordSource::RelatedTwo
                | ChordSource::Backdoor
                | ChordSource::PassingDiminished
                | ChordSource::CommonToneDiminished
        )
    }
}

impl std::fmt::Display for ChordSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ChordSource::Diatonic => "diatonic",
            ChordSource::SecondaryDominant => "secondary dominant",
            ChordSource::TritoneSubstitute => "tritone substitute",
            ChordSource::RelatedTwo => "related ii",
            ChordSource::Borrowed => "borrowed",
            ChordSource::Backdoor => "backdoor",
            ChordSource::PassingDiminished => "passing diminished",
            ChordSource::CommonToneDiminished => "common-tone diminished",
            ChordSource::Chromatic => "chromatic",
        })
    }
}

/// The harmonic function of a chord in a key, as in
/// [`ChordReading::function`]. Its `Display` prints `"T"`, `"SD"` or `"D"`.
///
/// ```rust
/// use tonal_rs::key::HarmonicFunction;
/// assert_eq!(HarmonicFunction::SD.to_string(), "SD");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HarmonicFunction {
    /// Tonic.
    T,
    /// Subdominant.
    SD,
    /// Dominant.
    D,
}

impl HarmonicFunction {
    // From a key's chords harmonic function: "T", "SD", "D" or ""
    pub(super) fn from_name(name: &str) -> Option<HarmonicFunction> {
        match name {
            "T" => Some(HarmonicFunction::T),
            "SD" => Some(HarmonicFunction::SD),
            "D" => Some(HarmonicFunction::D),
            _ => None,
        }
    }
}

impl std::fmt::Display for HarmonicFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            HarmonicFunction::T => "T",
            HarmonicFunction::SD => "SD",
            HarmonicFunction::D => "D",
        })
    }
}

/// Whether the next chord goes where a reading leads, as in
/// [`ChordReading::resolution`]. Its `Display` prints `"functioning"` or
/// `"non-functioning"`.
///
/// ```rust
/// use tonal_rs::key::Resolution;
/// assert_eq!(Resolution::NonFunctioning.to_string(), "non-functioning");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Resolution {
    /// The next chord is on the target.
    Functioning,
    /// The next chord is not on the target.
    NonFunctioning,
}

impl std::fmt::Display for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Resolution::Functioning => "functioning",
            Resolution::NonFunctioning => "non-functioning",
        })
    }
}

/// One reading of a chord in a key, as returned by
/// [`analyze_chord`](super::analyze_chord).
///
/// ```rust
/// use tonal_rs::key::{self, ChordSource, HarmonicFunction};
/// let reading = &key::analyze_chord("C major", "Cmaj7", Default::default())[0];
/// assert_eq!(reading.numeral, "Imaj7");
/// assert_eq!(reading.source, ChordSource::Diatonic);
/// assert_eq!(reading.function, Some(HarmonicFunction::T));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordReading {
    /// The chord as given, like `"A7"`.
    pub chord: String,
    /// The reading as the books write it: `"ii7"`, `"V7/ii"`, `"subV7/I"`,
    /// `"ii7/V"`, `"bVIImaj7"`.
    pub numeral: String,
    /// The chord's numeral on the key's tonic, like `"VI7"` for `"A7"` in C.
    pub degree: String,
    /// Where the reading comes from.
    pub source: ChordSource,
    /// The harmonic function, if any.
    pub function: Option<HarmonicFunction>,
    /// The scale the chord comes from, like `"C harmonic minor"` or
    /// `"C mixolydian"`; `""` if none.
    pub scale: String,
    /// The numeral the chord leads to, like `"ii"` for `"V7/ii"`; `""` if
    /// none.
    pub target: String,
    /// With a target and a next chord: whether the next chord is on the
    /// target. `None` otherwise.
    pub resolution: Option<Resolution>,
    /// The chord scale for this reading, like `"A mixolydian b6"`.
    pub chord_scale: String,
}

/// Options of [`analyze_chord`](super::analyze_chord): the chords around the
/// chord.
///
/// ```rust
/// use tonal_rs::key::{self, AnalyzeChordOptions};
/// let options = AnalyzeChordOptions { next: Some("Dm7".into()), ..Default::default() };
/// assert_eq!(key::analyze_chord("C major", "A7", options)[0].numeral, "V7/ii");
/// ```
#[derive(Debug, Clone, Default)]
pub struct AnalyzeChordOptions {
    /// The chord before, like `"Em7"`.
    pub previous: Option<String>,
    /// The chord after, like `"Dm7"`.
    pub next: Option<String>,
}

// A scale a chord can come from
pub(super) struct Source {
    pub(super) name: String,
    pub(super) notes: Vec<String>,
    pub(super) functions: Vec<String>,
    // A mode, not a key: only a source when nothing else reads the chord
    pub(super) mode: bool,
}

// A key and the scales its chords can come from
pub(super) struct KeyForms {
    pub(super) tonic: String,
    pub(super) minor: bool,
    // The key's own scales: major, or natural, harmonic and melodic minor
    pub(super) own: Vec<Source>,
    // Parallel scales a chord can be borrowed from, in order
    pub(super) parallel: Vec<Source>,
    // The key's chord on each degree, for the case of a target
    pub(super) triads: [&'static str; 7],
    pub(super) grades: Vec<String>,
    pub(super) scale: Vec<String>,
}

// A chord read for analysis: its root and type as written, and its parts
pub(super) struct Parsed {
    pub(super) root: String,
    pub(super) kind: String,
    quality: ChordQuality,
    family: Option<ChordFamily>,
    pub(super) intervals: Vec<String>,
    pub(super) notes: Vec<String>,
    chromas: Vec<i32>,
    pub(super) symbol: String,
}

const MODES: [&str; 5] = ["dorian", "phrygian", "lydian", "mixolydian", "locrian"];

fn chroma(name: &str) -> Option<i32> {
    note(name).map(|n| n.chroma)
}

fn mod12(n: i32) -> i32 {
    n.rem_euclid(12)
}

// The same pitch class
fn same_pc(a: &str, b: &str) -> bool {
    matches!((chroma(a), chroma(b)), (Some(x), Some(y)) if x == y)
}

// A pitch class `semitones` away from another
fn shifted_pc(from: &str, semitones: i32, to: &str) -> bool {
    matches!((chroma(from), chroma(to)), (Some(x), Some(y)) if mod12(x + semitones) == y)
}

/// A chord with a root and notes, read without its slash bass.
pub(super) fn parse(name: &str) -> Option<Parsed> {
    let (root, kind, _) = tokenize(name);
    if root.is_empty() {
        return None;
    }
    let symbol = format!("{root}{kind}");
    let chord = get_chord(symbol.as_str())?;
    if chord.notes.is_empty() {
        return None;
    }
    let root = if chord.tonic.is_empty() {
        root
    } else {
        chord.tonic.clone()
    };
    Some(Parsed {
        root,
        kind,
        quality: chord.quality,
        family: chord.family,
        chromas: chord.notes.iter().filter_map(|n| chroma(n)).collect(),
        intervals: chord.intervals,
        notes: chord.notes,
        symbol,
    })
}

fn scale_notes(tonic: &str, kind: &str) -> Vec<String> {
    scale_type(kind).map_or(vec![], |t| {
        t.intervals
            .iter()
            .map(|ivl| transpose(tonic, ivl.as_str()))
            .collect()
    })
}

fn from_key(tonic: &str, name: &str, scale: KeyScale) -> Source {
    Source {
        name: format!("{tonic} {name}"),
        notes: scale.scale,
        functions: scale.chords_harmonic_function,
        mode: false,
    }
}

/// A key name, like `"C major"`, `"A minor"` or `"C"` (major), read with its
/// scales. `None` for an invalid key.
pub(super) fn key_forms(key: &str) -> Option<KeyForms> {
    let mut words = key.split_whitespace();
    let tonic_name = words.next().unwrap_or("");
    let kind = words.next().unwrap_or("major");
    if words.next().is_some() || (kind != "major" && kind != "minor") {
        return None;
    }
    let tonic = note(tonic_name)?.pc;
    if tonic.is_empty() {
        return None;
    }
    let major = major_scale(&tonic);
    let natural = natural_scale(&tonic);
    let is_major = kind == "major";

    // the modes closest to the key first (fewest notes outside it), and among
    // them the flatter one: mixolydian before lydian in a major key
    let main = if is_major {
        major.scale.clone()
    } else {
        natural.scale.clone()
    };
    let outside = |notes: &[String]| notes.iter().filter(|n| !main.contains(n)).count();
    let flats =
        |notes: &[String]| -> i32 { notes.iter().filter_map(|n| note(n)).map(|n| n.alt).sum() };
    let mut modes: Vec<Source> = MODES
        .iter()
        .map(|mode| Source {
            name: format!("{tonic} {mode}"),
            notes: scale_notes(&tonic, mode),
            functions: vec![],
            mode: true,
        })
        .collect();
    modes.sort_by_key(|m| (outside(&m.notes), flats(&m.notes)));

    let grades = if is_major {
        major.grades.clone()
    } else {
        natural.grades.clone()
    };
    let scale = if is_major {
        major.scale.clone()
    } else {
        natural.scale.clone()
    };
    let major_source = from_key(&tonic, "major", major);
    let minor_sources = vec![
        from_key(&tonic, "minor", natural),
        from_key(&tonic, "harmonic minor", harmonic_scale(&tonic)),
        from_key(&tonic, "melodic minor", melodic_scale(&tonic)),
    ];

    if is_major {
        let mut parallel = minor_sources;
        parallel.extend(modes);
        return Some(KeyForms {
            tonic,
            minor: false,
            own: vec![major_source],
            parallel,
            triads: ["", "m", "m", "", "", "m", "dim"],
            grades,
            scale,
        });
    }
    let mut parallel = vec![major_source];
    parallel.extend(modes);
    Some(KeyForms {
        tonic,
        minor: true,
        own: minor_sources,
        parallel,
        // natural minor triads, with the major V of the harmonic form
        triads: ["m", "dim", "", "m", "", "", ""],
        grades,
        scale,
    })
}

// The roman numeral of a root on the tonic: "bVII", "#IV"
fn degree_of(tonic: &str, root: &str) -> String {
    interval(&distance(tonic, root))
        .and_then(|ivl| roman(&ivl))
        .map_or(String::new(), |r| r.name)
}

fn is_lower(chord: &Parsed) -> bool {
    matches!(
        chord.quality,
        ChordQuality::Minor | ChordQuality::Diminished
    )
}

fn is_ascii(s: &str) -> bool {
    s.chars().all(|c| (' '..='~').contains(&c))
}

// Without a leading "m" (not "maj") or "-"
fn strip_minor(s: &str) -> &str {
    if let Some(rest) = s.strip_prefix('m')
        && !rest.starts_with("aj")
    {
        return rest;
    }
    s.strip_prefix('-').unwrap_or(s)
}

// The chord type written after a numeral: as written after an uppercase
// numeral, and after a lowercase one the spelling that gives the chord back
// with `progression::from_roman_numerals`: the written type without its
// leading "m", or an alias without it, or the shortest alias
pub(super) fn type_after(chord: &Parsed) -> String {
    if !is_lower(chord) {
        return chord.kind.clone();
    }
    let Some(on_c) = get_chord(format!("C{}", chord.kind).as_str()) else {
        return chord.kind.clone();
    };
    let target = on_c.chroma.as_str();
    let works = |suffix: &str| {
        let back = from_roman_numerals("C", &[format!("i{suffix}").as_str()]).remove(0);
        !back.is_empty() && get_chord(back.as_str()).is_some_and(|c| c.chroma == target)
    };
    let aliases: Vec<&str> = on_c
        .aliases
        .iter()
        .map(|a| a.as_str())
        .filter(|a| is_ascii(a))
        .collect();
    let written = strip_minor(&chord.kind);
    if written != chord.kind && works(written) {
        return written.to_string();
    }
    let first = aliases
        .iter()
        .filter(|a| strip_minor(a) != **a)
        .map(|a| strip_minor(a))
        .find(|a| works(a));
    if let Some(first) = first {
        return first.to_string();
    }
    let mut shortest = aliases.clone();
    shortest.sort_by_key(|a| a.len());
    match shortest.into_iter().find(|a| works(a)) {
        Some(a) => a.to_string(),
        None => chord.kind.clone(),
    }
}

/// The numeral of a chord on a tonic, as the books write it: `bVIImaj7`,
/// `iv7`.
pub(super) fn numeral_of(tonic: &str, chord: &Parsed) -> String {
    let degree = degree_of(tonic, &chord.root);
    if degree.is_empty() {
        return String::new();
    }
    let degree = if is_lower(chord) {
        degree.to_lowercase()
    } else {
        degree
    };
    format!("{degree}{}", type_after(chord))
}

fn in_scale(chord: &Parsed, notes: &[String]) -> bool {
    chord.notes.iter().all(|n| notes.contains(n))
}

// Every note in the scale, the root on a degree
fn of_scale(chord: &Parsed, source: &Source) -> bool {
    in_scale(chord, &source.notes) && source.notes.contains(&chord.root)
}

fn is_dominant(chord: &Parsed) -> bool {
    chord.family == Some(ChordFamily::Dominant)
}

fn has_intervals(chord: &Parsed, intervals: &[&str]) -> bool {
    intervals
        .iter()
        .all(|i| chord.intervals.iter().any(|x| x == i))
}

fn is_major_triad(chord: &Parsed) -> bool {
    chord.intervals.len() == 3 && has_intervals(chord, &["3M", "5P"])
}

fn is_dim7(chord: &Parsed) -> bool {
    chord.intervals.len() == 4 && has_intervals(chord, &["3m", "5d", "7d"])
}

fn is_two(chord: &Parsed) -> bool {
    has_intervals(chord, &["3m", "7m"])
}

struct Target {
    root: String,
    numeral: String,
    minor: bool,
}

// The targets of secondary dominants: every degree but the tonic whose chord
// in the key is a major or minor triad
fn targets(key: &KeyForms) -> Vec<Target> {
    key.scale
        .iter()
        .enumerate()
        .filter(|&(i, _)| i > 0 && key.triads[i] != "dim")
        .map(|(i, root)| {
            let minor = key.triads[i] == "m";
            let grade = &key.grades[i];
            Target {
                root: root.clone(),
                numeral: if minor {
                    grade.to_lowercase()
                } else {
                    grade.clone()
                },
                minor,
            }
        })
        .collect()
}

fn tonic_target(key: &KeyForms) -> Target {
    Target {
        root: key.tonic.clone(),
        numeral: (if key.minor { "i" } else { "I" }).to_string(),
        minor: key.minor,
    }
}

// The numeral of a degree of the key, with the case of the chord on it
fn target_on(key: &KeyForms, chord: &Parsed) -> String {
    let Some(index) = key.scale.iter().position(|n| same_pc(n, &chord.root)) else {
        return String::new();
    };
    let grade = &key.grades[index];
    if is_lower(chord) {
        grade.to_lowercase()
    } else {
        grade.clone()
    }
}

fn resolution(target_root: &str, next: Option<&Parsed>) -> Option<Resolution> {
    let next = next?;
    Some(if same_pc(&next.root, target_root) {
        Resolution::Functioning
    } else {
        Resolution::NonFunctioning
    })
}

fn in_key(key: &str) -> ChordScaleOptions {
    ChordScaleOptions {
        key: Some(key.to_string()),
        ..Default::default()
    }
}

fn lydian_dominant(chord: &Parsed, key: &str) -> String {
    if chord_scales(&chord.symbol, ChordScaleOptions::default())
        .iter()
        .any(|s| s == "lydian dominant")
    {
        format!("{} lydian dominant", chord.root)
    } else {
        chord_scale(&chord.symbol, in_key(key))
    }
}

fn secondary_dominants(key: &KeyForms, chord: &Parsed) -> Vec<Target> {
    if !is_dominant(chord) && !is_major_triad(chord) {
        return vec![];
    }
    targets(key)
        .into_iter()
        .filter(|t| transpose(t.root.as_str(), "5P") == chord.root)
        .collect()
}

/// Every reading of a chord in a key, ranked.
pub(super) fn analyze(
    key: &KeyForms,
    chord_name: &str,
    options: &AnalyzeChordOptions,
) -> Vec<ChordReading> {
    let Some(chord) = parse(chord_name) else {
        return vec![];
    };
    let next = options.next.as_deref().and_then(parse);
    let previous = options.previous.as_deref().and_then(parse);
    let next = next.as_ref();
    let previous = previous.as_ref();
    let key_name = format!(
        "{} {}",
        key.tonic,
        if key.minor { "minor" } else { "major" }
    );
    let degree = numeral_of(&key.tonic, &chord);
    // the chord scale in the key, for the readings without their own
    let key_chord_scale = || chord_scale(&chord.symbol, in_key(&key_name));
    let reading = |source: ChordSource| ChordReading {
        chord: chord_name.to_string(),
        numeral: degree.clone(),
        degree: degree.clone(),
        source,
        function: None,
        scale: String::new(),
        target: String::new(),
        resolution: None,
        chord_scale: String::new(),
    };
    let mut readings: Vec<ChordReading> = vec![];

    // 1. diatonic
    let own = key.own.iter().find(|s| of_scale(&chord, s));
    if let Some(own) = own {
        let index = own.notes.iter().position(|n| *n == chord.root);
        let mut function = index
            .and_then(|i| own.functions.get(i))
            .and_then(|f| HarmonicFunction::from_name(f));
        // vi before V (vi V I) leans to the subdominant
        if !key.minor && index == Some(5) && next.is_some_and(|n| same_pc(&n.root, &key.scale[4])) {
            function = Some(HarmonicFunction::SD);
        }
        readings.push(ChordReading {
            function,
            scale: own.name.clone(),
            chord_scale: chord_scale(&chord.symbol, in_key(&own.name)),
            ..reading(ChordSource::Diatonic)
        });
    }

    if own.is_none() {
        // 2. secondary dominants
        for t in secondary_dominants(key, &chord) {
            readings.push(ChordReading {
                numeral: format!("V{}/{}", chord.kind, t.numeral),
                function: Some(HarmonicFunction::D),
                resolution: resolution(&t.root, next),
                target: t.numeral,
                chord_scale: key_chord_scale(),
                ..reading(ChordSource::SecondaryDominant)
            });
        }

        // 3. tritone substitutes
        if is_dominant(&chord) {
            for t in std::iter::once(tonic_target(key)).chain(targets(key)) {
                if !shifted_pc(&t.root, 1, &chord.root) {
                    continue;
                }
                readings.push(ChordReading {
                    numeral: format!("subV{}/{}", chord.kind, t.numeral),
                    function: Some(HarmonicFunction::D),
                    resolution: resolution(&t.root, next),
                    target: t.numeral,
                    chord_scale: lydian_dominant(&chord, &key_name),
                    ..reading(ChordSource::TritoneSubstitute)
                });
            }
        }
    }

    // 4. related ii: before a secondary dominant
    if let Some(next) =
        next.filter(|n| is_two(&chord) && transpose(n.root.as_str(), "5P") == chord.root)
    {
        let next_targets = if key.own.iter().any(|s| of_scale(next, s)) {
            vec![]
        } else {
            secondary_dominants(key, next)
        };
        for t in next_targets {
            let target_key = format!("{} {}", t.root, if t.minor { "minor" } else { "major" });
            readings.push(ChordReading {
                numeral: format!("ii{}/{}", type_after(&chord), t.numeral),
                function: Some(HarmonicFunction::SD),
                target: t.numeral,
                resolution: Some(Resolution::Functioning),
                chord_scale: chord_scale(&chord.symbol, in_key(&target_key)),
                ..reading(ChordSource::RelatedTwo)
            });
        }
    }

    // 5. backdoor: a dominant a whole step below the tonic, before the tonic
    if next.is_some_and(|n| same_pc(&n.root, &key.tonic))
        && is_dominant(&chord)
        && shifted_pc(&key.tonic, -2, &chord.root)
    {
        readings.push(ChordReading {
            function: Some(HarmonicFunction::D),
            target: (if key.minor { "i" } else { "I" }).to_string(),
            resolution: Some(Resolution::Functioning),
            chord_scale: lydian_dominant(&chord, &key_name),
            ..reading(ChordSource::Backdoor)
        });
    }

    if is_dim7(&chord) {
        let on_degree = |c: &Parsed| {
            key.own
                .iter()
                .any(|s| s.notes.iter().any(|n| same_pc(n, &c.root)))
        };
        let own_scale = chord_scale(&chord.symbol, Default::default());

        // 6. passing diminished: up a half step to a degree of the key, a
        // rootless dominant 7b9 of it (C#o7 Dm7)
        if let Some(next) = next.filter(|n| {
            on_degree(n) && chroma(&n.root).is_some_and(|c| chord.chromas.contains(&mod12(c - 1)))
        }) {
            let target = target_on(key, next);
            let numeral = if same_pc(&next.root, &key.tonic) {
                format!("vii{}", type_after(&chord))
            } else {
                format!("vii{}/{target}", type_after(&chord))
            };
            readings.push(ChordReading {
                numeral,
                function: Some(HarmonicFunction::D),
                target,
                resolution: Some(Resolution::Functioning),
                chord_scale: own_scale.clone(),
                ..reading(ChordSource::PassingDiminished)
            });
        }

        // 6b. passing diminished between two chords a whole step apart, going
        // down (Em7 Ebo7 Dm7)
        if let (Some(previous), Some(next)) = (previous, next)
            && on_degree(next)
            && shifted_pc(&chord.root, 1, &previous.root)
            && shifted_pc(&chord.root, -1, &next.root)
        {
            readings.push(ChordReading {
                target: target_on(key, next),
                resolution: Some(Resolution::Functioning),
                chord_scale: own_scale.clone(),
                ..reading(ChordSource::PassingDiminished)
            });
        }

        // 7. common-tone diminished: on the root of the chord next to it
        // (C Co7 C)
        let embellished = [next, previous]
            .into_iter()
            .flatten()
            .find(|c| on_degree(c) && same_pc(&c.root, &chord.root));
        if let Some(embellished) = embellished {
            readings.push(ChordReading {
                target: target_on(key, embellished),
                resolution: next.map(|n| {
                    if same_pc(&n.root, &chord.root) {
                        Resolution::Functioning
                    } else {
                        Resolution::NonFunctioning
                    }
                }),
                chord_scale: own_scale,
                ..reading(ChordSource::CommonToneDiminished)
            });
        }
    }

    if own.is_none() {
        // 8. borrowed: from the parallel key, or from a parallel mode when
        // nothing else reads the chord
        let source = key
            .parallel
            .iter()
            .find(|s| (!s.mode || readings.is_empty()) && of_scale(&chord, s));
        if let Some(source) = source {
            let function = source
                .notes
                .iter()
                .position(|n| *n == chord.root)
                .and_then(|i| source.functions.get(i))
                .and_then(|f| HarmonicFunction::from_name(f));
            readings.push(ChordReading {
                function,
                scale: source.name.clone(),
                chord_scale: chord_scale(&chord.symbol, in_key(&source.name)),
                ..reading(ChordSource::Borrowed)
            });
        }
    }

    // 9. chromatic
    if readings.is_empty() {
        readings.push(ChordReading {
            chord_scale: key_chord_scale(),
            ..reading(ChordSource::Chromatic)
        });
    }

    // a secondary dominant after its related ii is confirmed (Em7b5 A7)
    let after_two =
        previous.is_some_and(|p| is_two(p) && transpose(chord.root.as_str(), "5P") == p.root);
    let confirmed = |r: &ChordReading| {
        r.resolution == Some(Resolution::Functioning)
            || r.source.needs_neighbour()
            || (after_two && r.source == ChordSource::SecondaryDominant)
    };
    // a stable sort keeps the order they were found in
    readings.sort_by_key(|r| (!confirmed(r), r.source.rank()));
    readings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{analyze_chord, major_key, minor_key};

    fn options(next: Option<&str>, previous: Option<&str>) -> AnalyzeChordOptions {
        AnalyzeChordOptions {
            next: next.map(Into::into),
            previous: previous.map(Into::into),
        }
    }

    // "numeral source function [scale] [-> target resolution]" for each reading
    fn readings(key: &str, name: &str, next: Option<&str>, previous: Option<&str>) -> Vec<String> {
        analyze_chord(key, name, options(next, previous))
            .iter()
            .map(|r| {
                [
                    r.numeral.clone(),
                    r.source.to_string(),
                    r.function.map_or(String::new(), |f| f.to_string()),
                    if r.scale.is_empty() {
                        String::new()
                    } else {
                        format!("({})", r.scale)
                    },
                    if r.target.is_empty() {
                        String::new()
                    } else {
                        format!("-> {}", r.target)
                    },
                    r.resolution.map_or(String::new(), |r| r.to_string()),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<String>>()
                .join(" ")
            })
            .collect()
    }

    fn read(key: &str, name: &str) -> Vec<String> {
        readings(key, name, None, None)
    }

    // The readings without their numeral: a lowercase numeral is spelled for
    // `progression::from_roman_numerals`, which reads it as written ("iim7")
    fn unnumbered(
        key: &str,
        name: &str,
        next: Option<&str>,
        previous: Option<&str>,
    ) -> Vec<String> {
        let numerals: Vec<String> = analyze_chord(key, name, options(next, previous))
            .into_iter()
            .map(|r| r.numeral)
            .collect();
        readings(key, name, next, previous)
            .into_iter()
            .zip(numerals)
            .map(|(r, n)| r[n.len()..].trim_start().to_string())
            .collect()
    }

    #[test]
    fn test_diatonic_chords() {
        assert_eq!(
            analyze_chord("C major", "Cmaj7", Default::default()),
            [ChordReading {
                chord: "Cmaj7".into(),
                numeral: "Imaj7".into(),
                degree: "Imaj7".into(),
                source: ChordSource::Diatonic,
                function: Some(HarmonicFunction::T),
                scale: "C major".into(),
                target: "".into(),
                resolution: None,
                chord_scale: "C major".into(),
            }]
        );
        assert_eq!(
            unnumbered("C major", "Dm9", None, None),
            ["diatonic SD (C major)"]
        );
        assert_eq!(read("C major", "Bdim"), ["viio diatonic D (C major)"]);
        assert_eq!(read("C major", "G7"), ["V7 diatonic D (C major)"]);
        assert_eq!(
            unnumbered("C", "Dm7", None, None),
            ["diatonic SD (C major)"]
        );
    }

    #[test]
    fn test_vi_before_v_is_subdominant() {
        assert_eq!(
            unnumbered("C major", "Am7", Some("G7"), None),
            ["diatonic SD (C major)"]
        );
        assert_eq!(
            unnumbered("C major", "Am7", Some("Dm7"), None),
            ["diatonic T (C major)"]
        );
    }

    #[test]
    fn test_minor_keys() {
        assert_eq!(
            unnumbered("A minor", "Am7", None, None),
            ["diatonic T (A minor)"]
        );
        assert_eq!(
            unnumbered("A minor", "Bm7b5", None, None),
            ["diatonic SD (A minor)"]
        );
        assert_eq!(read("A minor", "E7"), ["V7 diatonic D (A harmonic minor)"]);
        assert_eq!(
            read("A minor", "G#o7"),
            ["viio7 diatonic D (A harmonic minor)"]
        );
        assert_eq!(
            unnumbered("A minor", "AmMaj7", None, None),
            ["diatonic T (A harmonic minor)"]
        );
        assert_eq!(read("A minor", "D7"), ["IV7 diatonic SD (A melodic minor)"]);
    }

    #[test]
    fn test_secondary_dominants() {
        let next = |n: &str| options(Some(n), None);
        assert_eq!(
            analyze_chord("C major", "A7", next("Dm7")),
            [ChordReading {
                chord: "A7".into(),
                numeral: "V7/ii".into(),
                degree: "VI7".into(),
                source: ChordSource::SecondaryDominant,
                function: Some(HarmonicFunction::D),
                scale: "".into(),
                target: "ii".into(),
                resolution: Some(Resolution::Functioning),
                chord_scale: "A mixolydian b6".into(),
            }]
        );
        assert_eq!(
            readings("C major", "A7", Some("D7"), None),
            ["V7/ii secondary dominant D -> ii functioning"]
        );
        assert_eq!(
            readings("C major", "A7", Some("G7"), None),
            ["V7/ii secondary dominant D -> ii non-functioning"]
        );
        assert_eq!(
            read("C major", "A7b9"),
            ["V7b9/ii secondary dominant D -> ii"]
        );
        assert_eq!(read("C major", "E"), ["V/vi secondary dominant D -> vi"]);
        assert_eq!(read("C major", "C7"), ["V7/IV secondary dominant D -> IV"]);
        assert_eq!(
            readings("A minor", "B7", Some("E7"), None),
            ["V7/V secondary dominant D -> V functioning"]
        );
        assert_eq!(
            readings("A minor", "A7", Some("Dm7"), None),
            ["V7/iv secondary dominant D -> iv functioning"]
        );
    }

    #[test]
    fn test_after_its_related_ii_a_secondary_dominant_ranks_first() {
        assert_eq!(
            readings("C major", "D7", None, Some("Am7")),
            ["V7/V secondary dominant D -> V"]
        );
    }

    #[test]
    fn test_tritone_substitutes() {
        assert_eq!(
            readings("C major", "Db7", Some("C"), None),
            ["subV7/I tritone substitute D -> I functioning"]
        );
        assert_eq!(
            readings("C major", "Eb7", Some("Dm7"), None),
            ["subV7/ii tritone substitute D -> ii functioning"]
        );
        assert_eq!(
            analyze_chord("C major", "Db7", Default::default())[0].chord_scale,
            "Db lydian dominant"
        );
        assert_eq!(
            readings("A minor", "F7", Some("E7"), None),
            ["subV7/V tritone substitute D -> V functioning"]
        );
    }

    #[test]
    fn test_related_two() {
        assert_eq!(
            unnumbered("C major", "Am7", Some("D7"), None),
            ["related ii SD -> V functioning", "diatonic T (C major)"]
        );
        assert_eq!(
            unnumbered("C major", "Em7b5", Some("A7"), None),
            ["related ii SD -> ii functioning"]
        );
        assert_eq!(
            analyze_chord("C major", "Am7", options(Some("D7"), None))[0].chord_scale,
            "A dorian"
        );
        // before the key's own V the ii is diatonic (or borrowed)
        assert_eq!(
            unnumbered("C major", "Dm7", Some("G7"), None),
            ["diatonic SD (C major)"]
        );
        assert_eq!(
            unnumbered("C major", "Dm7b5", Some("G7"), None),
            ["borrowed SD (C minor)"]
        );
    }

    #[test]
    fn test_borrowed_chords() {
        assert_eq!(
            unnumbered("C major", "Fm7", None, None),
            ["borrowed SD (C minor)"]
        );
        assert_eq!(read("C major", "Abmaj7"), ["bVImaj7 borrowed SD (C minor)"]);
        assert_eq!(
            read("C major", "F7"),
            [
                "IV7 borrowed SD (C melodic minor)",
                "subV7/iii tritone substitute D -> iii"
            ]
        );
        // from a mode only when nothing else reads the chord
        assert_eq!(
            read("C major", "Bbmaj7"),
            ["bVIImaj7 borrowed (C mixolydian)"]
        );
        assert_eq!(read("A minor", "Amaj7"), ["Imaj7 borrowed T (A major)"]);
    }

    #[test]
    fn test_backdoor_dominant() {
        assert_eq!(
            readings("C major", "Bb7", Some("C"), None),
            [
                "bVII7 backdoor D -> I functioning",
                "bVII7 borrowed SD (C minor)",
                "subV7/vi tritone substitute D -> vi non-functioning"
            ]
        );
        assert_eq!(
            read("C major", "Bb7"),
            [
                "bVII7 borrowed SD (C minor)",
                "subV7/vi tritone substitute D -> vi"
            ]
        );
    }

    #[test]
    fn test_diminished_chords() {
        assert_eq!(
            readings("C major", "C#o7", Some("Dm7"), None),
            ["viio7/ii passing diminished D -> ii functioning"]
        );
        assert_eq!(
            readings("C major", "Dbo7", Some("Dm7"), None),
            ["viio7/ii passing diminished D -> ii functioning"]
        );
        assert_eq!(
            readings("C major", "F#o7", Some("G7"), None),
            ["viio7/V passing diminished D -> V functioning"]
        );
        // down between two chords a whole step apart
        assert_eq!(
            readings("C major", "Ebo7", Some("Dm7"), Some("Em7")),
            ["biiio7 passing diminished -> ii functioning"]
        );
        assert_eq!(
            readings("C major", "Co7", Some("C"), None),
            ["io7 common-tone diminished -> I functioning"]
        );
        assert_eq!(
            readings("C major", "Co7", Some("Dm7"), Some("C")),
            ["io7 common-tone diminished -> I non-functioning"]
        );
        assert_eq!(read("C major", "Co7"), ["io7 chromatic"]);
    }

    #[test]
    fn test_chromatic_chords() {
        assert_eq!(read("C major", "F#maj7"), ["#IVmaj7 chromatic"]);
        assert_eq!(
            analyze_chord("C major", "F#maj7", Default::default())[0].chord_scale,
            "F# major"
        );
    }

    #[test]
    fn test_slash_chords_read_like_their_chord() {
        let list = analyze_chord("C major", "C/E", Default::default());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].chord, "C/E");
        assert_eq!(list[0].numeral, "I");
        assert_eq!(list[0].source, ChordSource::Diatonic);
    }

    #[test]
    fn test_invalid_input() {
        for (key, chord) in [
            ("C dorian", "C"),
            ("X", "C"),
            ("C major", "Xyz"),
            ("C major", ""),
            ("", "C"),
        ] {
            assert!(
                analyze_chord(key, chord, Default::default()).is_empty(),
                "{key} {chord}"
            );
        }
        // an invalid neighbour is ignored
        assert_eq!(
            readings("C major", "A7", Some("Xyz"), None),
            ["V7/ii secondary dominant D -> ii"]
        );
    }

    const TONICS: [&str; 12] = [
        "C", "G", "D", "A", "E", "B", "F#", "Db", "Ab", "Eb", "Bb", "F",
    ];

    #[test]
    fn test_every_diatonic_chord_reads_as_diatonic() {
        for tonic in TONICS {
            let major = major_key(tonic).unwrap();
            let minor = minor_key(tonic).unwrap();
            let forms = [
                (
                    format!("{tonic} major"),
                    format!("{tonic} major"),
                    &major.scale,
                ),
                (
                    format!("{tonic} minor"),
                    format!("{tonic} minor"),
                    &minor.natural,
                ),
                (
                    format!("{tonic} minor"),
                    format!("{tonic} harmonic minor"),
                    &minor.harmonic,
                ),
                (
                    format!("{tonic} minor"),
                    format!("{tonic} melodic minor"),
                    &minor.melodic,
                ),
            ];
            for (key, scale, form) in forms {
                for (i, name) in form.chords.iter().chain(&form.triads).enumerate() {
                    let first = analyze_chord(&key, name, Default::default()).remove(0);
                    assert_eq!(first.source, ChordSource::Diatonic, "{name} in {key}");
                    // a chord in an earlier minor form takes that form
                    if first.scale != scale {
                        continue;
                    }
                    assert_eq!(
                        first.function,
                        HarmonicFunction::from_name(&form.chords_harmonic_function[i % 7]),
                        "{name} in {key}"
                    );
                    if i < 7 {
                        assert_eq!(first.chord_scale, form.chord_scales[i], "{name} in {key}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_numerals_give_the_chord_back() {
        let mut cases: Vec<(String, String, Option<&str>, Option<&str>)> = [
            ("C major", "Dm7b5", Some("G7"), None),
            ("C major", "Em7b5", Some("A7"), None),
            ("C major", "Am7", Some("D7"), None),
            ("C major", "A7b9", Some("Dm7"), None),
            ("C major", "C#o7", Some("Dm7"), None),
            ("C major", "Bb7", Some("C"), None),
            ("C major", "Bbmaj7", None, None),
            ("C major", "Co7", Some("C"), None),
            ("C major", "Ebo7", Some("Dm7"), Some("Em7")),
            ("A minor", "B7", Some("E7"), None),
            ("A minor", "G#o7", None, None),
            ("A minor", "AmMaj7", None, None),
            ("Eb major", "Gm7", Some("C7"), None),
            ("F# minor", "C#7", Some("F#m"), None),
        ]
        .into_iter()
        .map(|(k, n, next, prev)| (k.to_string(), n.to_string(), next, prev))
        .collect();
        for tonic in TONICS {
            let major = major_key(tonic).unwrap();
            let minor = minor_key(tonic).unwrap();
            for name in major.scale.chords.iter().chain(&minor.harmonic.chords) {
                cases.push((format!("{tonic} major"), name.clone(), None, None));
                cases.push((format!("{tonic} minor"), name.clone(), None, None));
            }
        }
        let pcs = |name: &str| get_chord(name).map(|c| c.chroma);
        for (key, name, next, previous) in cases {
            let tonic = key.split(' ').next().unwrap();
            for r in analyze_chord(&key, &name, options(next, previous)) {
                if r.numeral.starts_with("subV") {
                    continue;
                }
                let back = from_roman_numerals(tonic, &[r.numeral.as_str()]).remove(0);
                assert_eq!(pcs(&back), pcs(&name), "{} ({name} in {key})", r.numeral);
                let plain = from_roman_numerals(tonic, &[r.degree.as_str()]).remove(0);
                assert_eq!(pcs(&plain), pcs(&name), "{} ({name} in {key})", r.degree);
            }
        }
    }

    #[test]
    fn test_display() {
        let sources: Vec<String> = [
            ChordSource::Diatonic,
            ChordSource::SecondaryDominant,
            ChordSource::TritoneSubstitute,
            ChordSource::RelatedTwo,
            ChordSource::Borrowed,
            ChordSource::Backdoor,
            ChordSource::PassingDiminished,
            ChordSource::CommonToneDiminished,
            ChordSource::Chromatic,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            sources,
            [
                "diatonic",
                "secondary dominant",
                "tritone substitute",
                "related ii",
                "borrowed",
                "backdoor",
                "passing diminished",
                "common-tone diminished",
                "chromatic"
            ]
        );
        assert_eq!(HarmonicFunction::T.to_string(), "T");
        assert_eq!(HarmonicFunction::D.to_string(), "D");
        assert_eq!(Resolution::Functioning.to_string(), "functioning");
    }
}
