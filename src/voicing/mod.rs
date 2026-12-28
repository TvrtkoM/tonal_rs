//! Generate chord voicings and describe them.
//!
//! A voicing is a list of notes with octave, from the bottom.
//!
//! [`get`] voices any chord tonal can parse by rules, and [`search`]
//! returns every voicing that fits, best first. [`VoicingOptions`] chooses the
//! number of voices, the tensions, who plays the bass, the range, the top
//! note, a spacing or a template, and leads from a previous voicing.
//!
//! [`get_default`], deprecated as in tonal, voices a chord with the default
//! range and [`VoicingDictionary`](crate::voicing_dictionary::VoicingDictionary).
//! [`sequence`] voices a whole progression with a dictionary.
//!
//! Voicings can also be described and reshaped by their spacing:
//!
//! - [`analyze`] tells the notes, the span, the chord steps between neighbour
//!   voices and the named spacing ([`VoicingSpacing`]) of a voicing.
//! - [`invert`] and [`drop`] reshape a voicing without leaving its notes.
//! - [`steps`] reads a voicing by position, so a note pattern plays over it.
//! - [`templates`] lists the names of the voicing templates, such as
//!   `"rootless"` and `"so-what"`, for [`VoicingOptions::template`].

mod dictionary;
mod notes;
mod place;
mod spacing;
mod templates;
mod tones;

#[allow(deprecated)]
pub use dictionary::{DEFAULT_RANGE, get_default, sequence};
pub use notes::{analyze, drop, invert, steps};
pub use templates::templates;

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;

use crate::error::TonalParseError;
use crate::voice_leading::VoiceLeadingMetric;

/// A range of notes, from the lowest to the highest.
///
/// ```rust
/// use tonal_rs::voicing::NoteRange;
/// let range: NoteRange = ("C3".to_string(), "C5".to_string());
/// assert_eq!(range.0, "C3");
/// ```
pub type NoteRange = (String, String);

/// A named spacing of a voicing, or the chord steps between neighbour voices.
///
/// Chord steps are counted along the voicing's own pitch classes.
///
/// - `Close`: each voice one chord step above the one below (`C4 E4 G4 B4`)
/// - `Open`: each voice two chord steps above (`C4 G4 E5`)
/// - `Drop2`, `Drop3`: a close voicing with the 2nd or 3rd voice from the top
///   an octave lower (`G3 C4 E4 B4`, `E3 C4 G4 B4`)
/// - `Drop24`: the 2nd and 4th voices from the top an octave lower
/// - `Spread`: the root at the bottom, then a wide interval (a 5th, 7th or
///   10th, or a 3rd followed by a 4th or more), then intervals from a minor
///   2nd to a major 6th; more than an octave in all
/// - `Block`: close voicing under the top note, with the top note doubled an
///   octave lower at the bottom
/// - `Steps`: the chord steps between each pair of neighbour voices
///
/// The named variants display and parse as tonal's names (`"close"`, `"open"`,
/// `"drop2"`, `"drop3"`, `"drop24"`, `"spread"`, `"block"`). `Steps` displays as
/// its numbers separated by commas, and has no name to parse.
///
/// ```rust
/// use tonal_rs::voicing::VoicingSpacing;
/// assert_eq!("drop24".parse::<VoicingSpacing>(), Ok(VoicingSpacing::Drop24));
/// assert_eq!(VoicingSpacing::Drop2.to_string(), "drop2");
/// assert_eq!(VoicingSpacing::Steps(vec![2, 1, 2]).to_string(), "2,1,2");
/// assert!("wide".parse::<VoicingSpacing>().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingSpacing {
    /// Each voice one chord step above the one below.
    Close,
    /// Each voice two chord steps above the one below.
    Open,
    /// A close voicing with the 2nd voice from the top an octave lower.
    Drop2,
    /// A close voicing with the 3rd voice from the top an octave lower.
    Drop3,
    /// A close voicing with the 2nd and 4th voices from the top an octave lower.
    Drop24,
    /// The root at the bottom, a wide interval, then smaller ones.
    Spread,
    /// Close voicing under the top note, which is doubled an octave lower.
    Block,
    /// The chord steps between each pair of neighbour voices.
    Steps(Vec<u32>),
}

impl fmt::Display for VoicingSpacing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Close => f.write_str("close"),
            Self::Open => f.write_str("open"),
            Self::Drop2 => f.write_str("drop2"),
            Self::Drop3 => f.write_str("drop3"),
            Self::Drop24 => f.write_str("drop24"),
            Self::Spread => f.write_str("spread"),
            Self::Block => f.write_str("block"),
            Self::Steps(steps) => {
                for (i, step) in steps.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{step}")?;
                }
                Ok(())
            }
        }
    }
}

impl FromStr for VoicingSpacing {
    type Err = TonalParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "close" => Ok(Self::Close),
            "open" => Ok(Self::Open),
            "drop2" => Ok(Self::Drop2),
            "drop3" => Ok(Self::Drop3),
            "drop24" => Ok(Self::Drop24),
            "spread" => Ok(Self::Spread),
            "block" => Ok(Self::Block),
            _ => Err(TonalParseError {
                entity: "voicing spacing".to_string(),
                input: s.to_string(),
            }),
        }
    }
}

/// What [`analyze`] tells about a voicing.
///
/// ```rust
/// use tonal_rs::voicing::{self, VoicingSpacing};
/// let a = voicing::analyze(&["G3", "C4", "E4", "B4"], Some("Cmaj7")).unwrap();
/// assert_eq!(a.bass, "G3");
/// assert_eq!(a.spacing, Some(VoicingSpacing::Drop2));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct VoicingAnalysis {
    /// The notes, from the bottom.
    pub notes: Vec<String>,
    /// The lowest note.
    pub bass: String,
    /// The highest note.
    pub top: String,
    /// The interval from the lowest to the highest note.
    pub span: String,
    /// The chord steps between neighbour voices (1 is close position).
    pub steps: Vec<u32>,
    /// The first named spacing that fits (block, close, open, drop2, drop3,
    /// drop24, spread), if any. It is never [`VoicingSpacing::Steps`].
    pub spacing: Option<VoicingSpacing>,
    /// With a chord: the chord degree of each note, from the bottom. An entry
    /// is `None` when the chord gives no degree (an invalid chord symbol, or a
    /// chord without tonic). The whole field is `None` without a chord.
    pub degrees: Option<Vec<Option<String>>>,
}

/// How many voices a voicing has: a number, or a range for each voice from
/// the bottom.
///
/// ```rust
/// use tonal_rs::voicing::{self, Voices, VoicingOptions};
/// let v = voicing::get("C7", VoicingOptions { voices: Some(Voices::Count(3)), ..Default::default() });
/// assert_eq!(v.len(), 3);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Voices {
    /// This many voices. Zero gives no voicing.
    Count(u32),
    /// A range for each voice, from the bottom: as many voices as ranges.
    Ranges(Vec<NoteRange>),
}

/// The tensions a voicing adds beyond the chord symbol.
///
/// ```rust
/// use tonal_rs::voicing::{self, Extensions, VoicingBass, VoicingOptions};
/// let options = VoicingOptions {
///     voices: Some(voicing::Voices::Count(4)),
///     extensions: Some(Extensions::Available),
///     bass: VoicingBass::External,
///     ..Default::default()
/// };
/// assert_eq!(voicing::get("Dm7", options), ["F3", "A3", "C4", "E4"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extensions {
    /// These chord degrees, like `["9", "13"]`.
    Degrees(Vec<String>),
    /// The tensions that suit the chord's family: the 9 that replaces the root
    /// on major, minor and dominant chords, the 13 that replaces the 5th on
    /// dominants, and extra colours (13 on major, 11 on minor) when there are
    /// voices left.
    Available,
}

/// Who plays the chord's bass note (the root, or the bass of a slash chord).
///
/// Its `Display` prints tonal's name (`"none"`, `"root"`, `"external"`).
///
/// ```rust
/// use tonal_rs::voicing::{self, VoicingBass, VoicingOptions};
/// assert_eq!(VoicingBass::default(), VoicingBass::None);
/// assert_eq!(VoicingBass::External.to_string(), "external");
/// let v = voicing::get("C/E", VoicingOptions { bass: VoicingBass::Root, ..Default::default() });
/// assert_eq!(v, ["E2", "G3", "C4"]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VoicingBass {
    /// The voicing plays it: a slash chord has its bass at the bottom.
    #[default]
    None,
    /// A bass part plays it, as the first note of the voicing, in the bass
    /// range.
    Root,
    /// A bass player plays it: the voicing leaves it out.
    External,
}

impl fmt::Display for VoicingBass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "none",
            Self::Root => "root",
            Self::External => "external",
        })
    }
}

/// A fixed top note of a voicing, or a range for it.
///
/// ```rust
/// use tonal_rs::voicing::{self, Top, VoicingOptions};
/// let v = voicing::get("C6", VoicingOptions { top: Some(Top::Note("A4".into())), ..Default::default() });
/// assert_eq!(v.last().map(String::as_str), Some("A4"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Top {
    /// The top note (a melody note): its pitch class is always in the
    /// voicing, doubled below when there are voices left.
    Note(String),
    /// The lowest and highest top note.
    Range(NoteRange),
}

/// How a voicing is placed against an anchor note.
///
/// Its `Display` prints tonal's name (`"below"`, `"above"`, `"duck"`,
/// `"root"`).
///
/// ```rust
/// use tonal_rs::voicing::{self, AnchorMode, VoicingOptions};
/// let options = VoicingOptions { anchor: Some("C5".into()), mode: AnchorMode::Duck, ..Default::default() };
/// assert!(voicing::search("Cmaj7", options).iter().all(|v| !v.contains(&"C5".to_string())));
/// assert_eq!(AnchorMode::default().to_string(), "below");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AnchorMode {
    /// The top note at or below the anchor.
    #[default]
    Below,
    /// The bottom note at or above the anchor.
    Above,
    /// The top note below the anchor, and the anchor not in the voicing.
    Duck,
    /// The root at the bottom, at or above the anchor.
    Root,
}

impl fmt::Display for AnchorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Below => "below",
            Self::Above => "above",
            Self::Duck => "duck",
            Self::Root => "root",
        })
    }
}

/// A voicing template: a name of the catalogue ([`templates`]) or forms of
/// chord degrees.
///
/// A form lists chord degrees from the bottom, with `|` between the hands
/// (`"R | 3-7-9"`). A plain number is the chord's own degree with that number
/// (`3` is the b3 of a minor chord); `R` is the root. Each note is the nearest
/// pitch above the one below; after a `|`, also an octave higher.
///
/// ```rust
/// use tonal_rs::voicing::{self, Template, VoicingOptions};
/// let rootless = VoicingOptions { template: Some(Template::Name("rootless".into())), ..Default::default() };
/// assert_eq!(voicing::get("Dm7", rootless), ["F3", "A3", "C4", "E4"]);
/// let own = VoicingOptions { template: Some(Template::Forms(vec!["3-5-7-9".into()])), ..Default::default() };
/// assert_eq!(voicing::get("Dm7", own), ["F3", "A3", "C4", "E4"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Template {
    /// A name of the catalogue, like `"rootless"`, or a single form, like
    /// `"R | 3-7-9"` (a name with a digit in it).
    Name(String),
    /// The forms themselves, like `["3-5-7-9"]`.
    Forms(Vec<String>),
}

/// How to voice a chord, for [`get`] and [`search`].
///
/// Every field is optional: `VoicingOptions::default()` plays the notes of the
/// symbol, in root position near the middle of `C3`–`C5`, with the slash bass
/// at the bottom.
///
/// ```rust
/// use tonal_rs::voicing::{self, Extensions, Voices, VoicingBass, VoicingOptions};
/// let options = VoicingOptions {
///     voices: Some(Voices::Count(4)),
///     extensions: Some(Extensions::Available),
///     bass: VoicingBass::External,
///     previous: Some(vec!["F3".into(), "A3".into(), "C4".into(), "E4".into()]),
///     ..Default::default()
/// };
/// assert_eq!(voicing::get("G7", options), ["F3", "A3", "B3", "E4"]);
/// ```
#[derive(Debug, Clone)]
pub struct VoicingOptions {
    /// How many voices: a number, or a range for each voice from the bottom.
    /// Default: the chord's notes not played by a bass part.
    pub voices: Option<Voices>,
    /// The tensions to add beyond the symbol. Default: none.
    pub extensions: Option<Extensions>,
    /// Who plays the chord's bass note. Default [`VoicingBass::None`].
    pub bass: VoicingBass,
    /// The range of the voices (all of them with [`VoicingBass::None`]).
    /// Default `("C3", "C5")`.
    pub range: NoteRange,
    /// The range of the bass part, with [`VoicingBass::Root`]. Default
    /// `("C2", "C3")`.
    pub bass_range: NoteRange,
    /// A fixed top note (a melody note) or a range for the top note.
    pub top: Option<Top>,
    /// Exactly these chord degrees, like `["3", "7", "9"]`. A plain number is
    /// the chord's own degree with that number (`"3"` is the b3 of a minor
    /// chord).
    pub degrees: Option<Vec<String>>,
    /// A note to place the voicing against, without context. `Some("")` is
    /// the same as `None`.
    pub anchor: Option<String>,
    /// With `anchor`: how to place the voicing against it. Default
    /// [`AnchorMode::Below`].
    pub mode: AnchorMode,
    /// The voicing before, to lead from. `Some(vec![])` is the same as `None`.
    pub previous: Option<Vec<String>>,
    /// How to measure the voice leading from `previous`. Default
    /// [`VoiceLeadingMetric::L1`].
    pub metric: VoiceLeadingMetric,
    /// Skip voicings below the low interval limits. Default `true`.
    pub low_intervals: bool,
    /// A voicing template. With `voices`, only the forms with that many notes;
    /// otherwise the largest forms that fit in the range. A chord the template
    /// gives nothing for (no form for its family, as a dominant with
    /// `"so-what"`, or none that fits) is voiced by the rules. An unknown
    /// template name gives no voicing.
    pub template: Option<Template>,
    /// Only voicings with this spacing.
    pub spacing: Option<VoicingSpacing>,
}

impl Default for VoicingOptions {
    /// Every option unset, except `low_intervals`, which is `true`, `range`,
    /// which is `("C3", "C5")`, and `bass_range`, which is `("C2", "C3")`.
    ///
    /// ```rust
    /// use tonal_rs::voicing::VoicingOptions;
    /// let options = VoicingOptions::default();
    /// assert!(options.low_intervals);
    /// assert_eq!(options.range, ("C3".to_string(), "C5".to_string()));
    /// assert_eq!(options.bass_range, ("C2".to_string(), "C3".to_string()));
    /// ```
    fn default() -> Self {
        Self {
            voices: None,
            extensions: None,
            bass: VoicingBass::default(),
            range: note_range(DEFAULT_VOICING_RANGE),
            bass_range: note_range(DEFAULT_BASS_RANGE),
            top: None,
            degrees: None,
            anchor: None,
            mode: AnchorMode::default(),
            previous: None,
            metric: VoiceLeadingMetric::default(),
            low_intervals: true,
            template: None,
            spacing: None,
        }
    }
}

const DEFAULT_VOICING_RANGE: (&str, &str) = ("C3", "C5");
const DEFAULT_BASS_RANGE: (&str, &str) = ("C2", "C3");

fn note_range((low, high): (&str, &str)) -> NoteRange {
    (low.to_string(), high.to_string())
}

// The voicings of a chord with their cost, best first
fn rank_voicings(chord: &str, options: VoicingOptions) -> Vec<(Vec<String>, f64)> {
    let Some(info) = tones::chord_info(chord) else {
        return vec![];
    };
    let (voices, ranges) = match options.voices {
        None => (None, None),
        Some(Voices::Count(n)) => (Some(n as usize), None),
        Some(Voices::Ranges(ranges)) => (Some(ranges.len()), Some(ranges)),
    };
    if voices == Some(0) {
        return vec![];
    }
    // an unknown template name is an error, not a reason to use the rules
    if let Some(Template::Name(name)) = &options.template
        && !templates().contains(&name.as_str())
        && !name.bytes().any(|b| b.is_ascii_digit())
    {
        return vec![];
    }
    let lead = match &options.top {
        Some(Top::Note(note)) => Some(note.as_str()),
        _ => None,
    };
    let tones = tones::choose_tones(
        chord,
        tones::ToneOptions {
            voices,
            extensions: options.extensions.as_ref(),
            bass: options.bass,
            degrees: options.degrees.as_deref(),
            lead,
        },
    );
    let bass_note = if info.chord.bass.is_empty() {
        info.chord.tonic.clone()
    } else {
        info.chord.bass.clone()
    };
    let Some(root_chroma) = crate::note::chroma(info.chord.tonic.as_str()) else {
        return vec![];
    };
    let place = place::PlaceOptions {
        range: options.range,
        ranges,
        top: options.top.clone(),
        bass: options.bass,
        bass_range: options.bass_range,
        bass_note: Some(bass_note),
        root_chroma,
        family: info.family.clone(),
        guides: guide_degrees(&info.degrees),
        low_intervals: options.low_intervals,
        previous: options.previous.filter(|p| !p.is_empty()),
        metric: options.metric,
        anchor: options.anchor.filter(|a| !a.is_empty()),
        mode: options.mode,
        spacing: options.spacing,
        gaps: true,
    };
    // a template, or the rules when the template gives nothing for this chord
    let from_template = match &options.template {
        Some(template) => template_arrangements(chord, template, &info.family, voices, &place),
        None => vec![],
    };
    let upper = if from_template.is_empty() {
        tones
            .iter()
            .flat_map(|t| place::arrangements(&t.notes, &t.degrees, &place))
            .collect()
    } else {
        from_template
    };
    let candidates: Vec<place::Candidate> = place::with_bass(upper, &place)
        .into_iter()
        .filter(|c| place::passes_anchor(c, &place))
        .collect();

    struct Ranked {
        notes: Vec<String>,
        cost: f64,
        centroid: f64,
        midis: Vec<i32>,
    }
    let mut ranked: Vec<Ranked> = candidates
        .into_iter()
        .map(|c| {
            let sum: i32 = c.pitches.iter().map(|p| p.midi).sum();
            Ranked {
                cost: place::cost(&c, &place),
                centroid: f64::from(sum) / c.pitches.len() as f64,
                midis: c
                    .notes
                    .iter()
                    .map(|n| crate::note::midi(n.as_str()).unwrap_or(0))
                    .collect(),
                notes: c.notes,
            }
        })
        .collect();
    let by = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
    ranked.sort_by(|a, b| {
        by(a.cost, b.cost)
            .then_with(|| by(a.centroid, b.centroid))
            .then_with(|| a.midis.cmp(&b.midis))
    });
    let mut seen: HashSet<String> = HashSet::new();
    ranked
        .into_iter()
        .filter(|r| seen.insert(r.notes.join(" ")))
        .map(|r| (r.notes, r.cost))
        .collect()
}

// The 3rd (or the 4th, 2nd or 11th that replaces it) and the 7th (or 6th)
fn guide_degrees(degrees: &[String]) -> Vec<String> {
    let find = |nums: &[u64]| {
        nums.iter()
            .find_map(|n| {
                degrees
                    .iter()
                    .find(|d| templates::degree_num(d) == Some(*n))
            })
            .cloned()
    };
    [find(&[3, 4, 2, 11]), find(&[7, 6])]
        .into_iter()
        .flatten()
        .collect()
}

// The arrangements of a voicing template for a chord
fn template_arrangements(
    chord: &str,
    template: &Template,
    family: &str,
    voices: Option<usize>,
    place: &place::PlaceOptions,
) -> Vec<Vec<templates::Placed>> {
    let source = match template {
        Template::Name(name) => templates::TemplateSource::Name(name),
        Template::Forms(forms) => templates::TemplateSource::Forms(forms),
    };
    let forms: Vec<Vec<templates::FormNote>> = templates::template_forms(source, family)
        .iter()
        .filter_map(|form| templates::resolve_form(chord, form))
        .collect();
    if forms.is_empty() {
        return vec![];
    }
    let Some((low, high)) = place.bounds() else {
        return vec![];
    };
    // a template sets its own gaps (a root far below the right hand)
    let rules = place::PlaceOptions {
        gaps: false,
        ..place.clone()
    };
    let placed = |size: usize| -> Vec<Vec<templates::Placed>> {
        forms
            .iter()
            .filter(|f| f.len() == size)
            .flat_map(|f| templates::place_form(f, low, high))
            .filter(|p| place::fits(p, &rules))
            .collect()
    };
    if let Some(voices) = voices {
        return placed(voices);
    }
    // without voices: the largest forms that fit
    let mut sizes: Vec<usize> = forms.iter().map(Vec::len).collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.dedup();
    sizes
        .into_iter()
        .map(placed)
        .find(|result| !result.is_empty())
        .unwrap_or_default()
}

/// Get every voicing of a chord that fits the options, best first. Each
/// voicing is a list of notes with octave, from the bottom. It returns an
/// empty vector if the chord is not valid or no voicing fits.
///
/// The rules, in four steps:
///
/// 1. Tones. By default, the notes of the symbol. With fewer `voices`, the
///    least important go first: the root and the natural 5th, never the 3rd
///    and the 7th ([`chord::degrees_by_importance`](crate::chord::degrees_by_importance)).
///    `extensions` adds tensions (see [`Extensions::Available`]). When the
///    3rd and the 7th, or the root and the 5th, tie for the last voice, both
///    are tried. More voices than tones double the top note (with a fixed
///    `top`), then the root or the 5th: every mix is tried.
/// 2. Placement: every arrangement inside the range (or the range of each
///    voice), with neighbour voices at most an octave apart (a 10th for the
///    lowest two), the top note and the slash bass where asked, and no
///    interval below the low interval limits.
/// 3. Cost, lower first: the voice leading from `previous` (one per
///    semitone); or the distance from the `anchor`; or a quarter per semitone
///    from the centroid to the middle of the range. Twelve when the voicing
///    carries its own bass and the chord's bass isn't at the bottom (not with
///    an anchor). Always: one per chord step beyond close position between
///    neighbour voices, three per minor 9th between two notes (except the
///    root under a b9 on a dominant), two per tension right below a chord
///    tone more than a whole step away, and six when a bass part or a bass
///    player has the root and the lowest voice isn't the 3rd or the 7th (the
///    "A" and "B" forms of rootless voicings).
/// 4. Ties: the lower voicing, then the lower notes.
///
/// Sources: the tensions by family follow John Novello, *The Contemporary
/// Keyboardist* (tension substitutions), Mark Levine, *The Jazz Piano Book*
/// ch. 7, Rawlins & Bahha, *Jazzology* pp. 67-69, and Phil DeGreg, *Jazz
/// Keyboard Harmony* chs. 4-6. Doubling the lead and the root: Levine ch. 19,
/// Tim Richards, *Exploring Jazz Piano* vol. 1 p. 223, Bill Dobbins, *The
/// Contemporary Jazz Pianist* vol. 2 p. 11. The low interval limits and the
/// spread gaps: Gary Lindsay, *Jazz Arranging Techniques* chs. 12 and 16.
/// Spacing in chord steps: Dmitri Tymoczko, *Tonality: An Owner's Manual*,
/// prelude to ch. 2. Extensions not far below chord tones: Dobbins vol. 2
/// p. 11. The 3rd or the 7th at the bottom of rootless voicings: Levine ch. 7,
/// *Jazzology* p. 67, Phil DeGreg chs. 4 and 6.
///
/// ```rust
/// use tonal_rs::voicing::{self, Voices, VoicingBass, VoicingOptions};
/// assert_eq!(voicing::search("C", Default::default())[..2], [["C4", "E4", "G4"], ["C3", "E3", "G3"]]);
/// let three = VoicingOptions { voices: Some(Voices::Count(3)), ..Default::default() };
/// assert_eq!(voicing::search("C7", three)[0], ["C4", "E4", "Bb4"]);
/// let bass = VoicingOptions { voices: Some(Voices::Count(3)), bass: VoicingBass::Root, ..Default::default() };
/// assert_eq!(voicing::search("C7", bass)[0], ["C2", "Bb3", "E4", "G4"]);
/// assert!(voicing::search("xx", Default::default()).is_empty());
/// ```
pub fn search(chord: &str, options: VoicingOptions) -> Vec<Vec<String>> {
    rank_voicings(chord, options)
        .into_iter()
        .map(|(notes, _)| notes)
        .collect()
}

/// Get a voicing of a chord: a list of notes with octave, from the bottom. By
/// default it has the notes of the symbol, in root position, near the middle
/// of the range `C3`–`C5`. [`VoicingOptions`] choose the number of voices,
/// the tensions, who plays the bass, the range, the top note, and lead from a
/// previous voicing. It returns an empty vector if the chord is not valid or
/// no voicing fits.
///
/// It's the first result of [`search`], where the rules are explained.
///
/// ```rust
/// use tonal_rs::voicing::{self, Extensions, Voices, VoicingBass, VoicingOptions};
/// assert_eq!(voicing::get("C7", Default::default()), ["C4", "E4", "G4", "Bb4"]);
/// let rootless = VoicingOptions {
///     voices: Some(Voices::Count(4)),
///     extensions: Some(Extensions::Available),
///     bass: VoicingBass::External,
///     ..Default::default()
/// };
/// assert_eq!(voicing::get("Dm7", rootless), ["F3", "A3", "C4", "E4"]);
/// assert!(voicing::get("xx", Default::default()).is_empty());
/// ```
pub fn get(chord: &str, options: VoicingOptions) -> Vec<String> {
    rank_voicings(chord, options)
        .into_iter()
        .next()
        .map(|(notes, _)| notes)
        .unwrap_or_default()
}

/// Get every voicing of a chord that fits the options, best first. It is
/// [`search`].
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// assert_eq!(
///     voicing::search_with("C7", Default::default()),
///     voicing::search("C7", Default::default())
/// );
/// ```
#[deprecated(note = "use `voicing::search`, which takes the same options")]
pub fn search_with(chord: &str, options: VoicingOptions) -> Vec<Vec<String>> {
    search(chord, options)
}

/// Get a voicing of a chord. It is [`get`].
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voicing;
/// assert_eq!(
///     voicing::get_with("C7", Default::default()),
///     voicing::get("C7", Default::default())
/// );
/// ```
#[deprecated(note = "use `voicing::get`, which takes the same options")]
pub fn get_with(chord: &str, options: VoicingOptions) -> Vec<String> {
    get(chord, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chord, chord_type, note};

    #[test]
    fn spacing_names_round_trip() {
        for name in [
            "close", "open", "drop2", "drop3", "drop24", "spread", "block",
        ] {
            assert_eq!(name.parse::<VoicingSpacing>().unwrap().to_string(), name);
        }
        let err = "Close".parse::<VoicingSpacing>().unwrap_err();
        assert_eq!(err.input, "Close");
        assert!("".parse::<VoicingSpacing>().is_err());
        assert_eq!(VoicingSpacing::Steps(vec![]).to_string(), "");
    }

    #[test]
    fn acceptance() {
        let names = templates();
        for name in ["shell", "guide-tones", "rootless", "so-what"] {
            assert!(names.contains(&name));
        }
        assert_eq!(
            analyze(&["C4", "E4", "G4"], None).unwrap().spacing,
            Some(VoicingSpacing::Close)
        );
    }

    fn s(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_string()).collect()
    }

    fn pc(n: &str) -> String {
        note::pitch_class(n)
    }

    // the distinct pitch classes of a voicing, sorted
    fn pcs(notes: &[String]) -> Vec<String> {
        let mut list: Vec<String> = notes.iter().map(|n| pc(n)).collect();
        list.sort();
        list.dedup();
        list
    }

    // the pitch class of each note, in order
    fn pcs_in_order(notes: &[String]) -> Vec<String> {
        notes.iter().map(|n| pc(n)).collect()
    }

    fn midi(n: &str) -> i32 {
        note::midi(n).unwrap()
    }

    fn midis(notes: &[String]) -> Vec<i32> {
        notes.iter().map(|n| midi(n)).collect()
    }

    fn range(low: &str, high: &str) -> NoteRange {
        (low.to_string(), high.to_string())
    }

    fn voices(n: u32) -> Option<Voices> {
        Some(Voices::Count(n))
    }

    fn template(name: &str) -> Option<Template> {
        Some(Template::Name(name.to_string()))
    }

    fn jazz() -> VoicingOptions {
        VoicingOptions {
            voices: voices(4),
            extensions: Some(Extensions::Available),
            bass: VoicingBass::External,
            ..Default::default()
        }
    }

    // get and search with options

    #[test]
    fn by_default_the_notes_of_the_symbol_in_root_position() {
        assert_eq!(get("C7", Default::default()), ["C4", "E4", "G4", "Bb4"]);
        assert_eq!(get("C", Default::default()), ["C4", "E4", "G4"]);
        assert_eq!(get("Dm7", Default::default()), ["D3", "F3", "A3", "C4"]);
        assert_eq!(get("Co7", Default::default()), ["C4", "Eb4", "Gb4", "Bbb4"]);
    }

    #[test]
    fn every_chord_type_the_symbols_notes_spelled_as_the_chord() {
        for kind in chord_type::all() {
            let symbol = format!("C{}", kind.aliases[0]);
            let mut notes = chord::get(symbol.as_str()).unwrap().notes;
            let voicing = get(&symbol, Default::default());
            assert_eq!(voicing.len(), notes.len(), "{symbol}");
            notes.sort();
            assert_eq!(pcs(&voicing), notes, "{symbol}");
            assert_eq!(pc(&voicing[0]), "C", "{symbol}");
        }
    }

    #[test]
    fn get_is_the_first_result_of_search() {
        for chord in ["C", "Dm7", "G7", "Cmaj7/E", "F#m7b5", "Bb13"] {
            for options in [
                VoicingOptions::default(),
                VoicingOptions {
                    voices: voices(3),
                    ..Default::default()
                },
                jazz(),
                VoicingOptions {
                    voices: voices(3),
                    bass: VoicingBass::Root,
                    ..Default::default()
                },
            ] {
                assert_eq!(
                    get(chord, options.clone()),
                    search(chord, options)
                        .into_iter()
                        .next()
                        .unwrap_or_default(),
                    "{chord}"
                );
            }
        }
    }

    #[test]
    fn fewer_voices_keep_the_3rd_7th_and_the_tension_that_names_the_chord() {
        let get_pcs = |chord: &str, options: VoicingOptions| pcs(&get(chord, options));
        let n = |count: u32| VoicingOptions {
            voices: voices(count),
            ..Default::default()
        };
        assert_eq!(get_pcs("C7", n(3)), ["Bb", "C", "E"]);
        assert_eq!(get_pcs("C13", n(4)), ["A", "Bb", "C", "E"]);
        let external = VoicingOptions {
            bass: VoicingBass::External,
            ..n(4)
        };
        assert_eq!(get_pcs("C13", external), ["A", "Bb", "D", "E"]);
    }

    #[test]
    fn rootless_voicings_in_a_ii_v_i() {
        let ii = get("Dm7", jazz());
        let v = get(
            "G7",
            VoicingOptions {
                previous: Some(ii.clone()),
                ..jazz()
            },
        );
        let i = get(
            "Cmaj7",
            VoicingOptions {
                previous: Some(v.clone()),
                ..jazz()
            },
        );
        assert_eq!(ii, ["F3", "A3", "C4", "E4"]);
        assert_eq!(v, ["F3", "A3", "B3", "E4"]);
        assert_eq!(i, ["E3", "G3", "B3", "D4"]);
    }

    #[test]
    fn a_bass_part() {
        let root = VoicingOptions {
            bass: VoicingBass::Root,
            ..Default::default()
        };
        let voicing = get(
            "C7",
            VoicingOptions {
                voices: voices(3),
                ..root.clone()
            },
        );
        assert_eq!(voicing, ["C2", "Bb3", "E4", "G4"]);
        let all = search("Dm7", root);
        assert!(!all.is_empty());
        for v in all {
            assert_eq!(pc(&v[0]), "D");
            assert!(midi(&v[0]) <= midi("C3"));
        }
    }

    #[test]
    fn a_bass_player_no_root_except_in_m7b5_and_dim7() {
        let external = VoicingOptions {
            bass: VoicingBass::External,
            ..Default::default()
        };
        let all = search("G7", external.clone());
        assert!(!all.is_empty());
        for v in all {
            assert!(!pcs(&v).contains(&"G".to_string()));
        }
        let three = VoicingOptions {
            voices: voices(3),
            ..external
        };
        assert_eq!(get("Cm7b5", three), ["Bb3", "Eb4", "Gb4"]);
    }

    #[test]
    fn slash_chords_have_their_bass_at_the_bottom() {
        assert_eq!(get("C/E", Default::default()), ["E3", "G3", "C4"]);
        assert_eq!(get("C7/E", Default::default()), ["E3", "G3", "Bb3", "C4"]);
        assert_eq!(pc(&get("C/D", Default::default())[0]), "D");
    }

    #[test]
    fn explicit_degrees_a_plain_number_is_the_chords_own_degree() {
        let degrees = |list: &[&str]| VoicingOptions {
            degrees: Some(s(list)),
            ..Default::default()
        };
        assert_eq!(pcs(&get("C7", degrees(&["3", "7", "9"]))), ["Bb", "D", "E"]);
        assert_eq!(pcs(&get("Cm7", degrees(&["3", "7"]))), ["Bb", "Eb"]);
    }

    #[test]
    fn a_fixed_top_note_doubled_below_when_there_are_voices_left() {
        let voicing = get(
            "C6",
            VoicingOptions {
                voices: voices(5),
                top: Some(Top::Note("A4".to_string())),
                ..Default::default()
            },
        );
        assert_eq!(voicing.last().unwrap(), "A4");
        assert_eq!(voicing.iter().filter(|n| pc(n) == "A").count(), 2);
        let dm7 = get(
            "Dm7",
            VoicingOptions {
                top: Some(Top::Note("C5".to_string())),
                ..jazz()
            },
        );
        assert_eq!(dm7.last().unwrap(), "C5");
    }

    #[test]
    fn a_range_for_each_voice() {
        let ranges: Vec<NoteRange> = [("E2", "Bb4"), ("Ab2", "E5"), ("Db3", "Ab5"), ("F#3", "D6")]
            .iter()
            .map(|(l, h)| (l.to_string(), h.to_string()))
            .collect();
        let voicing = get(
            "Dm7",
            VoicingOptions {
                voices: Some(Voices::Ranges(ranges.clone())),
                ..jazz()
            },
        );
        assert_eq!(voicing.len(), 4);
        for (n, (low, high)) in voicing.iter().zip(&ranges) {
            assert!(midi(n) >= midi(low) && midi(n) <= midi(high));
        }
    }

    #[test]
    fn anchor_modes() {
        let anchor = |note: &str, mode: AnchorMode| VoicingOptions {
            anchor: Some(note.to_string()),
            mode,
            ..Default::default()
        };
        let c5 = midi("C5");
        let below = search("Cmaj7", anchor("C5", AnchorMode::Below));
        assert!(!below.is_empty());
        for v in below {
            assert!(*midis(&v).last().unwrap() <= c5);
        }
        let duck = search("Cmaj7", anchor("C5", AnchorMode::Duck));
        assert!(!duck.is_empty());
        for v in duck {
            assert!(*midis(&v).last().unwrap() < c5);
            assert!(!midis(&v).contains(&c5));
        }
        let above = search(
            "Cmaj7",
            VoicingOptions {
                range: range("C3", "C6"),
                ..anchor("C4", AnchorMode::Above)
            },
        );
        assert!(!above.is_empty());
        for v in above {
            assert!(midis(&v)[0] >= midi("C4"));
        }
        let root = search(
            "Cmaj7",
            VoicingOptions {
                range: range("C3", "C6"),
                ..anchor("C3", AnchorMode::Root)
            },
        );
        assert!(!root.is_empty());
        for v in root {
            assert_eq!(pc(&v[0]), "C");
        }
    }

    #[test]
    fn low_interval_limits() {
        let low = search(
            "C",
            VoicingOptions {
                range: range("C2", "B2"),
                ..Default::default()
            },
        );
        assert!(!low.contains(&s(&["C2", "E2", "G2"])));
        let unlimited = search(
            "C",
            VoicingOptions {
                range: range("C2", "B2"),
                low_intervals: false,
                ..Default::default()
            },
        );
        assert!(unlimited.contains(&s(&["C2", "E2", "G2"])));
    }

    #[test]
    fn invalid_input_gives_an_empty_vector() {
        assert!(get("xx", Default::default()).is_empty());
        assert!(get("", Default::default()).is_empty());
        assert!(get("maj7", Default::default()).is_empty());
        let none = VoicingOptions {
            voices: voices(0),
            ..Default::default()
        };
        assert!(get("C", none).is_empty());
        let no_ranges = VoicingOptions {
            voices: Some(Voices::Ranges(vec![])),
            ..Default::default()
        };
        assert!(get("C", no_ranges).is_empty());
        let invalid = VoicingOptions {
            range: range("x", "y"),
            ..Default::default()
        };
        assert!(get("C", invalid).is_empty());
        let narrow = VoicingOptions {
            range: range("C4", "D4"),
            ..Default::default()
        };
        assert!(search("C", narrow).is_empty());
    }

    // a bass part on slash chords

    #[test]
    fn a_bass_part_plays_the_slash_bass_not_the_root() {
        let root = || VoicingOptions {
            bass: VoicingBass::Root,
            ..Default::default()
        };
        assert_eq!(get("C/E", root()), ["E2", "G3", "C4"]);
        assert_eq!(get("Dm7/C", root())[0], "C2");
        assert_eq!(get("C/G", root())[0], "G2");
    }

    #[test]
    fn every_slash_chord_of_the_common_types_has_a_voicing() {
        for kind in ["", "m", "7", "maj7", "m7", "m7b5", "6", "9"] {
            let symbol = format!("C{kind}");
            let notes = chord::get(symbol.as_str()).unwrap().notes;
            for degree in ["3", "5", "b3", "b7"] {
                let note = chord::note_of(symbol.as_str(), degree);
                if note.is_empty() || !notes.contains(&note) {
                    continue;
                }
                let voicing = get(
                    &format!("{symbol}/{note}"),
                    VoicingOptions {
                        voices: voices(4),
                        extensions: Some(Extensions::Available),
                        bass: VoicingBass::Root,
                        ..Default::default()
                    },
                );
                assert_eq!(voicing.len(), 5, "{symbol}/{note}");
                assert_eq!(pc(&voicing[0]), note, "{symbol}/{note}");
            }
        }
    }

    // spacing

    #[test]
    fn named_spacings() {
        let spaced = |chord: &str, spacing: VoicingSpacing| {
            get(
                chord,
                VoicingOptions {
                    spacing: Some(spacing),
                    ..Default::default()
                },
            )
        };
        assert_eq!(
            spaced("Cmaj7", VoicingSpacing::Close),
            ["C4", "E4", "G4", "B4"]
        );
        assert_eq!(spaced("C", VoicingSpacing::Open), ["C3", "G3", "E4"]);
        assert_eq!(
            spaced("Cmaj7", VoicingSpacing::Drop2),
            ["C3", "G3", "B3", "E4"]
        );
        assert_eq!(
            spaced("Cmaj7", VoicingSpacing::Drop3),
            ["C3", "B3", "E4", "G4"]
        );
        assert_eq!(
            spaced("Cmaj7", VoicingSpacing::Drop24),
            ["C3", "G3", "E4", "B4"]
        );
        let block = get(
            "C6",
            VoicingOptions {
                spacing: Some(VoicingSpacing::Block),
                voices: voices(5),
                top: Some(Top::Note("A4".to_string())),
                ..Default::default()
            },
        );
        assert_eq!(block, ["A3", "C4", "E4", "G4", "A4"]);
        assert_eq!(
            spaced("Dm7", VoicingSpacing::Steps(vec![2, 1, 2])),
            ["D3", "A3", "C4", "F4"]
        );
    }

    #[test]
    fn every_voicing_of_a_spacing_has_it() {
        let names = [
            VoicingSpacing::Close,
            VoicingSpacing::Open,
            VoicingSpacing::Drop2,
            VoicingSpacing::Drop3,
            VoicingSpacing::Drop24,
        ];
        for chord in ["Cmaj7", "Dm7", "G7", "F#m7b5", "Bb6"] {
            for spacing in &names {
                let options = VoicingOptions {
                    spacing: Some(spacing.clone()),
                    range: range("C3", "C6"),
                    ..Default::default()
                };
                for v in search(chord, options) {
                    let notes: Vec<&str> = v.iter().map(String::as_str).collect();
                    let analysis = analyze(&notes, Some(chord)).unwrap();
                    if *spacing == VoicingSpacing::Close {
                        assert!(analysis.steps.iter().all(|&s| s == 1));
                    }
                    if *spacing == VoicingSpacing::Drop2 {
                        // undo the drop: the lowest voice up an octave gives a
                        // close voicing
                        let up = note::transpose(notes[0], "8P");
                        let mut undone = vec![up.as_str()];
                        undone.extend(&notes[1..]);
                        let up = analyze(&undone, None).unwrap();
                        assert!(up.steps.iter().all(|&s| s == 1), "{v:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn spread_the_root_at_the_bottom_wide_at_the_bottom() {
        let options = VoicingOptions {
            spacing: Some(VoicingSpacing::Spread),
            voices: voices(5),
            extensions: Some(Extensions::Available),
            range: range("C3", "D5"),
            ..Default::default()
        };
        let v = get("Cmaj7", options.clone());
        assert_eq!(v, ["C3", "G3", "B3", "D4", "E4"]);
        // also a drop 3 of five voices, the name analyze gives first
        let notes: Vec<&str> = v.iter().map(String::as_str).collect();
        assert_eq!(
            analyze(&notes, Some("Cmaj7")).unwrap().spacing,
            Some(VoicingSpacing::Drop3)
        );
        let all = search("Cmaj7", options);
        assert!(!all.is_empty());
        for w in all {
            assert_eq!(pc(&w[0]), "C");
            assert!(midi(w.last().unwrap()) - midi(&w[0]) > 12);
        }
    }

    #[test]
    fn steps_with_note_patterns() {
        let voicing = get("Dm7", Default::default());
        assert_eq!(voicing, ["D3", "F3", "A3", "C4"]);
        let notes: Vec<&str> = voicing.iter().map(String::as_str).collect();
        assert_eq!(
            [0, 1, 2, 3, 2, 1].map(steps(&notes)),
            ["D3", "F3", "A3", "C4", "A3", "F3"]
        );
    }

    // templates

    #[test]
    fn templates_rootless_3rd_or_7th_at_the_bottom_by_family() {
        let rootless = || VoicingOptions {
            template: template("rootless"),
            ..Default::default()
        };
        assert_eq!(get("Dm7", rootless()), ["F3", "A3", "C4", "E4"]);
        assert_eq!(pcs(&get("C6", rootless())), ["A", "D", "E", "G"]);
        assert_eq!(pcs(&get("Cm7b5", rootless())), ["Bb", "C", "Eb", "Gb"]);
        let three: Vec<Vec<String>> = search(
            "G7",
            VoicingOptions {
                voices: voices(3),
                ..rootless()
            },
        )
        .iter()
        .map(|v| pcs_in_order(v))
        .collect();
        assert!(three.contains(&s(&["F", "B", "E"])));
        assert!(three.contains(&s(&["B", "F", "A"])));
        // a triad has no 7th: the template doesn't apply, and the rules voice
        // it
        assert_eq!(get("C", rootless()), get("C", Default::default()));
    }

    #[test]
    fn templates_so_what_fourths_shells_guide_tones() {
        let with = |name: &str| VoicingOptions {
            template: template(name),
            ..Default::default()
        };
        assert_eq!(get("Dm7", with("so-what")), ["D3", "G3", "C4", "F4", "A4"]);
        assert_eq!(get("C6/9", with("fourths")), ["E3", "A3", "D4", "G4", "C5"]);
        assert_eq!(pcs_in_order(&get("C7", with("shell"))), ["C", "E", "Bb"]);
        let guide_tones = search(
            "Cmaj7",
            VoicingOptions {
                range: range("C2", "C5"),
                ..with("guide-tones")
            },
        );
        assert!(guide_tones.contains(&s(&["C3", "B3", "E4"])));
    }

    #[test]
    fn templates_upper_structures_only_on_dominants() {
        let v = get(
            "C7",
            VoicingOptions {
                template: template("upper-structure-bVI"),
                range: range("C3", "C6"),
                ..Default::default()
            },
        );
        let names = pcs_in_order(&v);
        assert_eq!(names[..3], ["C", "E", "Bb"]);
        let mut upper = names[3..].to_vec();
        upper.sort();
        assert_eq!(upper, ["Ab", "C", "D#"]);
        // not a dominant: the rules voice it
        let upper_structure = VoicingOptions {
            template: template("upper-structure"),
            ..Default::default()
        };
        assert_eq!(
            get("Cmaj7", upper_structure),
            get("Cmaj7", Default::default())
        );
    }

    #[test]
    fn templates_custom_degrees_with_a_bar_between_the_hands() {
        let one = VoicingOptions {
            template: template("R | 3-7-9"),
            range: range("C2", "C5"),
            ..Default::default()
        };
        assert_eq!(get("Dm7", one), ["D3", "F3", "C4", "E4"]);
        let forms = VoicingOptions {
            template: Some(Template::Forms(s(&["3-5-7-9"]))),
            range: range("C3", "C5"),
            ..Default::default()
        };
        assert_eq!(get("Dm7", forms), ["F3", "A3", "C4", "E4"]);
    }

    #[test]
    fn templates_every_note_is_the_nearest_above_the_one_below() {
        for chord in ["Cmaj7", "Dm7", "G7", "Bbm7b5", "Ebo7", "F7sus4"] {
            let options = VoicingOptions {
                template: template("rootless"),
                ..Default::default()
            };
            for v in search(chord, options) {
                for w in midis(&v).windows(2) {
                    assert!(w[1] - w[0] < 12, "{chord} {v:?}");
                }
            }
        }
    }

    #[test]
    fn templates_unknown_names_give_an_empty_vector() {
        for name in ["nope", ""] {
            let options = VoicingOptions {
                template: template(name),
                ..Default::default()
            };
            assert!(get("C7", options).is_empty());
        }
    }

    #[test]
    fn templates_fall_back_to_the_rules() {
        let with = |name: &str| VoicingOptions {
            template: template(name),
            ..Default::default()
        };
        assert_eq!(get("G7", with("so-what")), get("G7", Default::default()));
        assert_eq!(get("C", with("rootless")), get("C", Default::default()));
    }

    // doubling

    #[test]
    fn a_triad_in_four_voices_can_double_the_5th() {
        let four = || VoicingOptions {
            voices: voices(4),
            ..Default::default()
        };
        let fifths = |v: &Vec<String>| v.iter().filter(|n| pc(n) == "A").count();
        assert!(search("D", four()).iter().any(|v| fifths(v) == 2));
        // drop 2 in C3-C5 needs the 5th doubled: F#3 A3 D4 A4
        let drop2 = VoicingOptions {
            spacing: Some(VoicingSpacing::Drop2),
            ..four()
        };
        assert!(search("D", drop2).contains(&s(&["F#3", "A3", "D4", "A4"])));
    }

    #[test]
    fn the_3rd_is_never_doubled_to_fill_voices() {
        let options = VoicingOptions {
            voices: voices(5),
            range: range("C3", "C6"),
            ..Default::default()
        };
        let all = search("C", options);
        assert!(!all.is_empty());
        for v in all {
            assert_eq!(v.iter().filter(|n| pc(n) == "E").count(), 1);
        }
    }
}
