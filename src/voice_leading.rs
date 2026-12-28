//! Measure voice leading between voicings, and choose voicings for a
//! progression.
//!
//! Following Dmitri Tymoczko, *A Geometry of Music* (2011):
//!
//! - [`get`] finds the smallest voice leading between two voicings (lists of
//!   notes with octave): its size and where each voice goes. [`distance`] gives
//!   only the size.
//! - [`pc_distance`] measures the smallest voice leading between two sets of
//!   pitch classes, where each voice moves the shortest way around the octave.
//! - [`path`] picks one voicing per chord from lists of candidates, so that the
//!   total voice leading of the progression is the smallest possible.
//!
//! A [`VoiceLeadingMetric`] says how the motion of the voices adds up: the sum
//! of the moves (the default), their Euclidean size or the largest move.
//!
//! [`top_note_diff`], a [`VoiceLeadingFunction`], only compares top notes. It
//! is deprecated, as in tonal: [`path`] measures every voice, and
//! [`voicing::get`](crate::voicing::get) leads from a previous
//! voicing with `previous`.

use crate::note;

/// A function that selects one voicing from candidates, given the previous
/// voicing.
pub type VoiceLeadingFunction = fn(&[Vec<String>], &[String]) -> Vec<String>;

/// Voice-leading by minimizing the movement of the top note.
///
/// Returns the candidate voicing whose highest note is closest (in MIDI
/// distance) to the top note of `last_voicing`.
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::voice_leading::top_note_diff;
/// let voicings = vec![
///     vec!["F3".to_string(), "A3".to_string(), "C4".to_string(), "E4".to_string()],
///     vec!["C4".to_string(), "E4".to_string(), "F4".to_string(), "A4".to_string()],
/// ];
/// let last = vec!["C4".to_string(), "E4".to_string(), "G4".to_string(), "B4".to_string()];
/// assert_eq!(top_note_diff(&voicings, &last), ["C4", "E4", "F4", "A4"]);
/// ```
#[deprecated(
    note = "it only looks at the top note: use voice_leading::path, or voicing::get with previous"
)]
pub fn top_note_diff(voicings: &[Vec<String>], last_voicing: &[String]) -> Vec<String> {
    if last_voicing.is_empty() {
        return voicings.first().cloned().unwrap_or_default();
    }

    let top_note_midi = |voicing: &[String]| {
        note::midi(voicing.last().map(String::as_str).unwrap_or("")).unwrap_or(0)
    };

    let last_top = top_note_midi(last_voicing);

    voicings
        .iter()
        .min_by_key(|voicing| (last_top - top_note_midi(voicing)).abs())
        .cloned()
        .unwrap_or_default()
}

/// How the size of a voice leading adds up the motion of its voices.
///
/// Its `Display` form is tonal's name of the metric.
///
/// ```rust
/// use tonal_rs::voice_leading::VoiceLeadingMetric;
/// assert_eq!(VoiceLeadingMetric::default(), VoiceLeadingMetric::L1);
/// assert_eq!(VoiceLeadingMetric::Linf.to_string(), "Linf");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VoiceLeadingMetric {
    /// The sum of the semitones each voice moves (taxicab), the default.
    #[default]
    L1,
    /// The square root of the sum of the squares of the moves (Euclidean).
    L2,
    /// The largest move of any voice.
    Linf,
}

impl std::fmt::Display for VoiceLeadingMetric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            VoiceLeadingMetric::L1 => "L1",
            VoiceLeadingMetric::L2 => "L2",
            VoiceLeadingMetric::Linf => "Linf",
        })
    }
}

/// Options for [`get`], [`distance`] and [`pc_distance`].
///
/// ```rust
/// use tonal_rs::voice_leading::{VoiceLeadingMetric, VoiceLeadingOptions};
/// let options = VoiceLeadingOptions { metric: VoiceLeadingMetric::Linf };
/// assert_eq!(VoiceLeadingOptions::default().metric, VoiceLeadingMetric::L1);
/// # let _ = options;
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct VoiceLeadingOptions {
    /// How to add up the motion of the voices. Default [`VoiceLeadingMetric::L1`].
    pub metric: VoiceLeadingMetric,
}

/// A voice moving from one note to another: `(from, to)`.
pub type VoiceLeadingMove = (String, String);

/// The smallest voice leading between two voicings: its size and its moves.
///
/// ```rust
/// use tonal_rs::voice_leading::{self, VoiceLeadingOptions};
/// let mapping = voice_leading::get(&["C4"], &["D4"], VoiceLeadingOptions::default()).unwrap();
/// assert_eq!(mapping.distance, 2.0);
/// assert_eq!(mapping.moves, [("C4".to_string(), "D4".to_string())]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLeadingMapping {
    /// The size of the voice leading.
    pub distance: f64,
    /// The move of each voice, from the lowest voice of the first voicing up.
    pub moves: Vec<VoiceLeadingMove>,
}

/// Options for [`path`].
///
/// ```rust
/// use tonal_rs::voice_leading::VoiceLeadingPathOptions;
/// let options = VoiceLeadingPathOptions { max_leap: Some(4), ..Default::default() };
/// # let _ = options;
/// ```
#[derive(Debug, Clone, Default)]
pub struct VoiceLeadingPathOptions {
    /// How to add up the motion of the voices. Default [`VoiceLeadingMetric::L1`].
    pub metric: VoiceLeadingMetric,
    /// The voicing before the first chord, if any. `Some(vec![])` is the same
    /// as `None`.
    pub previous: Option<Vec<String>>,
    /// The largest move of a voice, in semitones. A candidate that needs a
    /// larger move from every voicing the path can be at in the chord before is
    /// skipped, unless every candidate of its chord does (then none is skipped).
    pub max_leap: Option<u32>,
    /// The cost of each candidate itself, added to the voice-leading cost. Same
    /// shape as the candidates; a missing entry costs 0.
    pub costs: Vec<Vec<f64>>,
}

/// The smoothest path through the candidates of a list of chords.
///
/// ```rust
/// use tonal_rs::voice_leading::{self, VoiceLeadingPathOptions};
/// let candidates = vec![vec![vec!["C4".to_string()]], vec![vec!["D4".to_string()]]];
/// let path = voice_leading::path(&candidates, VoiceLeadingPathOptions::default());
/// let voicings: Vec<Vec<String>> = path.voicings.into_iter().flatten().collect();
/// assert_eq!(voicings, [["C4"], ["D4"]]);
/// assert_eq!(path.cost, 2.0);
/// assert_eq!(path.steps, [0.0, 2.0]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLeadingPath {
    /// One voicing per chord, `None` for a chord without candidates.
    pub voicings: Vec<Option<Vec<String>>>,
    /// The total cost of the path.
    pub cost: f64,
    /// The cost added at each chord: the voice leading into it plus its own.
    pub steps: Vec<f64>,
}

// A note of a voicing with its midi number
#[derive(Debug, Clone)]
struct Pitch {
    note: String,
    midi: i32,
}

fn size(moves: impl Iterator<Item = i32>, metric: VoiceLeadingMetric) -> f64 {
    match metric {
        VoiceLeadingMetric::L1 => moves.map(f64::from).sum(),
        VoiceLeadingMetric::L2 => moves.map(|d| f64::from(d * d)).sum::<f64>().sqrt(),
        VoiceLeadingMetric::Linf => moves.max().map_or(0.0, f64::from),
    }
}

// Every way to add `extra` items to a list by repeating its own items. Each
// result is the list plus the repeated items, by index, without duplicates.
fn doublings<T: Clone>(items: &[T], extra: usize) -> Vec<Vec<T>> {
    fn add<T: Clone>(
        items: &[T],
        start: usize,
        left: usize,
        chosen: &mut Vec<T>,
        result: &mut Vec<Vec<T>>,
    ) {
        if left == 0 {
            result.push(items.iter().chain(chosen.iter()).cloned().collect());
            return;
        }
        for i in start..items.len() {
            chosen.push(items[i].clone());
            add(items, i, left - 1, chosen, result);
            let _ = chosen.pop();
        }
    }
    let mut result = vec![];
    add(items, 0, extra, &mut vec![], &mut result);
    result
}

// The voices of `from` and `to` brought to the same number, by doubling notes
// of the smaller one in every possible way
fn same_sizes<T: Clone>(from: &[T], to: &[T]) -> (Vec<Vec<T>>, Vec<Vec<T>>) {
    let extra = from.len().abs_diff(to.len());
    let from_sets = if from.len() < to.len() {
        doublings(from, extra)
    } else {
        vec![from.to_vec()]
    };
    let to_sets = if to.len() < from.len() {
        doublings(to, extra)
    } else {
        vec![to.to_vec()]
    };
    (from_sets, to_sets)
}

// The notes of a voicing sorted from the lowest, or `None` if it is empty or
// has a note without octave
fn pitches<S: AsRef<str>>(voicing: &[S]) -> Option<Vec<Pitch>> {
    if voicing.is_empty() {
        return None;
    }
    let mut list = voicing
        .iter()
        .map(|n| {
            let parsed = note::get(n.as_ref())?;
            let midi = parsed.midi?;
            Some(Pitch {
                note: parsed.name,
                midi,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    list.sort_by_key(|p| p.midi);
    Some(list)
}

// The smallest voice leading between two non-empty voicings
struct Matching {
    distance: f64,
    moves: Vec<(Pitch, Pitch)>,
    // the largest move of a voice, in semitones
    leap: u32,
}

fn mapping(from: &[Pitch], to: &[Pitch], metric: VoiceLeadingMetric) -> Option<Matching> {
    let (from_sets, to_sets) = same_sizes(from, to);
    let mut best: Option<Matching> = None;
    for a in &from_sets {
        for b in &to_sets {
            // Sorted matching: the lowest voice to the lowest voice, and so on
            let mut fa = a.clone();
            let mut fb = b.clone();
            fa.sort_by_key(|p| p.midi);
            fb.sort_by_key(|p| p.midi);
            let moves = || fa.iter().zip(&fb).map(|(x, y)| (y.midi - x.midi).abs());
            let distance = size(moves(), metric);
            if best.as_ref().is_none_or(|m| distance < m.distance) {
                let leap = moves().max().unwrap_or(0).unsigned_abs();
                best = Some(Matching {
                    distance,
                    moves: fa.into_iter().zip(fb).collect(),
                    leap,
                });
            }
        }
    }
    best
}

/// Get the smallest voice leading between two voicings (lists of notes with
/// octave): how far the voices move, and where each voice goes. Returns `None`
/// if a voicing is empty or has a note without octave.
///
/// Each voice goes to the voice in the same position counting from the bottom.
/// When one voicing has fewer notes, some of its notes are doubled, as few as
/// needed so both have the same number of voices, choosing the doublings that
/// give the smallest voice leading. The moves use the normalized note names.
///
/// Sources: Dmitri Tymoczko, *A Geometry of Music* (2011), §2.5 (a voice
/// leading maps the notes of one chord to the notes of another, doublings
/// allowed) and §4.9 and Appendix A (removing voice crossings never makes a
/// voice leading larger, so matching the notes in order from the bottom gives
/// the smallest one for every metric).
///
/// ```rust
/// use tonal_rs::voice_leading::{self, VoiceLeadingOptions};
/// let s = |a: &str, b: &str| (a.to_string(), b.to_string());
/// let mapping = voice_leading::get(&["C4", "E4", "G4"], &["B3", "D4", "G4"], VoiceLeadingOptions::default()).unwrap();
/// assert_eq!(mapping.distance, 3.0);
/// assert_eq!(mapping.moves, [s("C4", "B3"), s("E4", "D4"), s("G4", "G4")]);
///
/// let mapping = voice_leading::get(&["C4", "E4", "G4"], &["C4", "E4", "G4", "B4"], VoiceLeadingOptions::default()).unwrap();
/// assert_eq!(mapping.moves, [s("C4", "C4"), s("E4", "E4"), s("G4", "G4"), s("G4", "B4")]);
///
/// assert_eq!(voice_leading::get(&[], &["C4"], VoiceLeadingOptions::default()), None);
/// ```
pub fn get(
    from: &[&str],
    to: &[&str],
    options: VoiceLeadingOptions,
) -> Option<VoiceLeadingMapping> {
    let found = pitches(from)
        .zip(pitches(to))
        .and_then(|(a, b)| mapping(&a, &b, options.metric));
    found.map(|m| VoiceLeadingMapping {
        distance: m.distance,
        moves: m.moves.into_iter().map(|(a, b)| (a.note, b.note)).collect(),
    })
}

/// Get the size of the smallest voice leading between two voicings (lists of
/// notes with octave): by default, the total number of semitones the voices
/// move. Returns `None` if a voicing is empty or has a note without octave.
/// See [`get`] for how the voices are matched.
///
/// Sources: Dmitri Tymoczko, *A Geometry of Music* (2011), §2.7 and Appendix A
/// (the size of a voice leading, with the sum of the moves, the Euclidean size
/// and the largest move as reasonable measures) and §4.9.
///
/// ```rust
/// use tonal_rs::voice_leading::{self, VoiceLeadingMetric, VoiceLeadingOptions};
/// let (a, b) = (["C4", "E4", "G4"], ["B3", "D4", "G4"]);
/// assert_eq!(voice_leading::distance(&a, &b, VoiceLeadingOptions::default()), Some(3.0));
/// let linf = VoiceLeadingOptions { metric: VoiceLeadingMetric::Linf };
/// assert_eq!(voice_leading::distance(&a, &b, linf), Some(2.0));
/// assert_eq!(voice_leading::distance(&["C4", "E4"], &["C"], VoiceLeadingOptions::default()), None);
/// ```
pub fn distance(from: &[&str], to: &[&str], options: VoiceLeadingOptions) -> Option<f64> {
    get(from, to, options).map(|m| m.distance)
}

// The shortest path between two pitch classes, in semitones (0 to 6)
fn pc_move(a: i32, b: i32) -> i32 {
    let up = (b - a).rem_euclid(12);
    up.min(12 - up)
}

// The distinct chromas of a list of notes, sorted, or `None` if it is empty or
// has an invalid note
fn chromas(notes: &[&str]) -> Option<Vec<i32>> {
    if notes.is_empty() {
        return None;
    }
    let mut list = notes
        .iter()
        .map(|n| note::chroma(*n))
        .collect::<Option<Vec<_>>>()?;
    list.sort_unstable();
    list.dedup();
    Some(list)
}

/// Get the size of the smallest voice leading between two sets of pitch
/// classes, without octaves: each voice moves the shortest way to its new
/// pitch class. Notes with octave are read as their pitch class, and repeated
/// pitch classes count once. Returns `None` if a list is empty or has an
/// invalid note.
///
/// Chords of different sizes double notes of the smaller one, as [`get`] does.
/// Use [`chord::notes`](crate::chord::notes) to compare chord symbols.
///
/// Sources: Dmitri Tymoczko, *A Geometry of Music* (2011), §2.5 (pitch-class
/// voice leadings: each voice takes the shortest path) and §4.9 (a smallest
/// voice leading keeps the order of the notes around the octave, so only the
/// rotations of one chord against the other need to be tried); the
/// neo-Riemannian P, L and R moves have size 1, 1 and 2.
///
/// ```rust
/// use tonal_rs::{chord, voice_leading::{self, VoiceLeadingOptions}};
/// let pc = |a: &str, b: &str| {
///     let (a, b) = (chord::notes(a, None), chord::notes(b, None));
///     let a: Vec<&str> = a.iter().map(String::as_str).collect();
///     let b: Vec<&str> = b.iter().map(String::as_str).collect();
///     voice_leading::pc_distance(&a, &b, VoiceLeadingOptions::default())
/// };
/// assert_eq!(pc("Dm7", "G7"), Some(3.0));
/// assert_eq!(pc("C", "Em"), Some(1.0));
/// let options = VoiceLeadingOptions::default();
/// assert_eq!(voice_leading::pc_distance(&["C", "E", "G"], &["C", "E", "A"], options), Some(2.0));
/// ```
pub fn pc_distance(from: &[&str], to: &[&str], options: VoiceLeadingOptions) -> Option<f64> {
    let a = chromas(from)?;
    let b = chromas(to)?;
    let (a_sets, b_sets) = same_sizes(&a, &b);
    let mut best: Option<f64> = None;
    for x in &a_sets {
        let mut sa = x.clone();
        sa.sort_unstable();
        for y in &b_sets {
            let mut sb = y.clone();
            sb.sort_unstable();
            // every rotation of one chord against the other
            for r in 0..sb.len() {
                let moves = sa
                    .iter()
                    .enumerate()
                    .map(|(i, pc)| pc_move(*pc, sb[(i + r) % sb.len()]));
                let d = size(moves, options.metric);
                if best.is_none_or(|b| d < b) {
                    best = Some(d);
                }
            }
        }
    }
    best
}

// A valid candidate of a chord: its index in the candidates, its notes and
// its own cost
struct Node {
    index: usize,
    pitches: Vec<Pitch>,
    own: f64,
}

// The best path that ends at a candidate: its cost, the candidate it comes
// from in the chord before, and the cost added at this chord
#[derive(Clone, Copy)]
struct Step {
    cost: f64,
    back: Option<usize>,
    added: f64,
}

/// Get the smoothest path through the candidate voicings of a list of chords:
/// one voicing per chord, so that the total voice-leading distance between
/// consecutive voicings (plus the cost of each candidate, from
/// [`VoiceLeadingPathOptions::costs`]) is the smallest possible.
///
/// Candidates that are empty or have a note without octave are ignored. A
/// chord without valid candidates gets no voicing (`None`) and a step of 0, and
/// the next chord is led from the last voicing. With
/// [`VoiceLeadingPathOptions::previous`], the first chord is led from it.
///
/// The path is exact (dynamic programming), not greedy: an early choice that
/// forces large moves later is avoided. On a tie, the first candidate in the
/// list wins, so the order of the candidates is a preference.
///
/// Sources: Dmitri Tymoczko, *A Geometry of Music* (2011), §2.8: efficient
/// voice leading is a short path between chords, and its size is the
/// [`distance`]. The path is found with the Viterbi algorithm (Andrew Viterbi,
/// "Error bounds for convolutional codes and an asymptotically optimum
/// decoding algorithm", 1967).
///
/// ```rust
/// use tonal_rs::voice_leading::{self, VoiceLeadingPathOptions};
/// let v = |notes: &[&str]| notes.iter().map(|n| n.to_string()).collect::<Vec<_>>();
/// let candidates = vec![
///     vec![v(&["C4", "E4", "G4"])],
///     vec![v(&["F4", "A4", "C5"]), v(&["C4", "F4", "A4"])],
///     vec![v(&["G4", "B4", "D5"]), v(&["B3", "D4", "G4"])],
/// ];
/// let path = voice_leading::path(&candidates, VoiceLeadingPathOptions::default());
/// let voicings: Vec<Vec<String>> = path.voicings.into_iter().flatten().collect();
/// assert_eq!(voicings, [["C4", "E4", "G4"], ["C4", "F4", "A4"], ["B3", "D4", "G4"]]);
/// assert_eq!(path.steps, [0.0, 3.0, 6.0]);
/// assert_eq!(path.cost, 9.0);
/// ```
pub fn path(candidates: &[Vec<Vec<String>>], options: VoiceLeadingPathOptions) -> VoiceLeadingPath {
    let VoiceLeadingPathOptions {
        metric,
        previous,
        max_leap,
        costs,
    } = options;
    let previous = previous.as_deref().and_then(pitches);
    let layers: Vec<Vec<Node>> = candidates
        .iter()
        .enumerate()
        .map(|(chord, list)| {
            list.iter()
                .enumerate()
                .filter_map(|(i, voicing)| {
                    let pitches = pitches(voicing)?;
                    let own = costs
                        .get(chord)
                        .and_then(|row| row.get(i))
                        .copied()
                        .filter(|c| !c.is_nan())
                        .unwrap_or(0.0);
                    Some(Node {
                        index: i,
                        pitches,
                        own,
                    })
                })
                .collect()
        })
        .collect();

    // steps[c][i]: the best path that ends at candidate i of chord c
    let mut steps: Vec<Vec<Step>> = Vec::with_capacity(layers.len());
    // the last chord with candidates
    let mut last: Option<usize> = None;
    for (c, nodes) in layers.iter().enumerate() {
        if nodes.is_empty() {
            steps.push(vec![]);
            continue;
        }
        let (from, base): (Vec<&[Pitch]>, Vec<f64>) = match last {
            None => match &previous {
                Some(p) => (vec![p.as_slice()], vec![0.0]),
                None => (vec![], vec![]),
            },
            Some(l) => (
                layers[l].iter().map(|n| n.pitches.as_slice()).collect(),
                steps[l].iter().map(|s| s.cost).collect(),
            ),
        };
        // (cost, leap) of the voice leading from each voicing before
        let edges: Vec<Vec<(f64, u32)>> = nodes
            .iter()
            .map(|n| {
                from.iter()
                    .map(|f| match mapping(f, &n.pitches, metric) {
                        Some(m) => (m.distance, m.leap),
                        None => (0.0, 0),
                    })
                    .collect()
            })
            .collect();
        // The limit applies only if some candidate can be reached within it
        // from a voicing the path can be at (not a skipped one)
        let limit = max_leap.filter(|max| {
            edges.iter().any(|row| {
                row.iter()
                    .enumerate()
                    .any(|(j, (_, leap))| leap <= max && base[j] < f64::INFINITY)
            })
        });
        let layer = nodes
            .iter()
            .zip(&edges)
            .map(|(node, row)| {
                if from.is_empty() {
                    return Step {
                        cost: node.own,
                        back: None,
                        added: node.own,
                    };
                }
                let mut best: Option<Step> = None;
                for (j, (d, leap)) in row.iter().enumerate() {
                    if limit.is_some_and(|max| *leap > max) {
                        continue;
                    }
                    let added = d + node.own;
                    let cost = base[j] + added;
                    if best.is_none_or(|b| cost < b.cost) {
                        best = Some(Step {
                            cost,
                            back: Some(j),
                            added,
                        });
                    }
                }
                best.unwrap_or(Step {
                    cost: f64::INFINITY,
                    back: None,
                    added: f64::INFINITY,
                })
            })
            .collect();
        steps.push(layer);
        last = Some(c);
    }

    let mut voicings: Vec<Option<Vec<String>>> = vec![None; layers.len()];
    let mut added: Vec<f64> = vec![0.0; layers.len()];
    let Some(last) = last else {
        return VoiceLeadingPath {
            voicings,
            cost: 0.0,
            steps: added,
        };
    };
    let mut index = 0;
    for (i, s) in steps[last].iter().enumerate() {
        if s.cost < steps[last][index].cost {
            index = i;
        }
    }
    let cost = steps[last][index].cost;
    let mut current = Some(index);
    for c in (0..=last).rev() {
        let Some(i) = current else { break };
        if layers[c].is_empty() {
            continue;
        }
        voicings[c] = Some(candidates[c][layers[c][i].index].clone());
        added[c] = steps[c][i].added;
        current = steps[c][i].back;
    }
    VoiceLeadingPath {
        voicings,
        cost,
        steps: added,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord;

    fn voicing(notes: &[&str]) -> Vec<String> {
        notes.iter().map(|s| s.to_string()).collect()
    }

    fn some_voicing(notes: &[&str]) -> Option<Vec<String>> {
        Some(voicing(notes))
    }

    fn strs(list: &[String]) -> Vec<&str> {
        list.iter().map(String::as_str).collect()
    }

    fn moves(list: &[(&str, &str)]) -> Vec<VoiceLeadingMove> {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    fn metric(metric: VoiceLeadingMetric) -> VoiceLeadingOptions {
        VoiceLeadingOptions { metric }
    }

    const L1: VoiceLeadingOptions = VoiceLeadingOptions {
        metric: VoiceLeadingMetric::L1,
    };

    // A small deterministic random generator
    fn random(seed: u64) -> impl FnMut(u64) -> u64 {
        let mut s = seed;
        move |n| {
            s = (s.wrapping_mul(1103515245).wrapping_add(12345)) % 2147483648;
            s % n
        }
    }

    fn random_voicing(rnd: &mut impl FnMut(u64) -> u64, size: u64) -> Vec<String> {
        (0..size)
            .map(|_| note::from_midi(48 + rnd(25) as i32))
            .collect()
    }

    // Every permutation of a list
    fn permutations<T: Clone>(list: &[T]) -> Vec<Vec<T>> {
        if list.len() <= 1 {
            return vec![list.to_vec()];
        }
        (0..list.len())
            .flat_map(|i| {
                let mut rest = list.to_vec();
                let x = rest.remove(i);
                permutations(&rest).into_iter().map(move |mut p| {
                    p.insert(0, x.clone());
                    p
                })
            })
            .collect()
    }

    #[test]
    #[allow(deprecated)]
    fn test_top_note_diff() {
        let voicings = [
            voicing(&["F3", "A3", "C4", "E4"]),
            voicing(&["C4", "E4", "F4", "A4"]),
        ];
        let last = voicing(&["C4", "E4", "G4", "B4"]);

        assert_eq!(top_note_diff(&voicings, &last), ["C4", "E4", "F4", "A4"]);
    }

    #[test]
    #[allow(deprecated)]
    fn top_note_diff_ties_and_empty() {
        let voicings = [
            voicing(&["A3", "B4"]),
            voicing(&["C4", "D4"]),
            voicing(&["E4", "G4"]),
        ];
        assert_eq!(
            top_note_diff(&voicings, &voicing(&["C4", "F4"])),
            ["E4", "G4"]
        );
        let voicings = [
            voicing(&["C4", "D4"]),
            voicing(&["C4", "F#4"]),
            voicing(&["C4", "E4"]),
        ];
        assert_eq!(top_note_diff(&voicings, &voicing(&["F4"])), ["C4", "F#4"]);
        assert!(top_note_diff(&[], &voicing(&["C4"])).is_empty());
        assert!(top_note_diff(&[], &[]).is_empty());
    }

    #[test]
    fn metric_display() {
        assert_eq!(VoiceLeadingMetric::L1.to_string(), "L1");
        assert_eq!(VoiceLeadingMetric::L2.to_string(), "L2");
        assert_eq!(VoiceLeadingMetric::Linf.to_string(), "Linf");
    }

    #[test]
    fn get_moves_each_voice_to_the_same_position() {
        assert_eq!(
            get(&["C4", "E4", "G4"], &["B3", "D4", "G4"], L1),
            Some(VoiceLeadingMapping {
                distance: 3.0,
                moves: moves(&[("C4", "B3"), ("E4", "D4"), ("G4", "G4")]),
            })
        );
        // the order of the notes doesn't matter
        assert_eq!(
            distance(&["G4", "C4", "E4"], &["D4", "G4", "B3"], L1),
            Some(3.0)
        );
    }

    #[test]
    fn distance_metrics() {
        let a = ["C4", "E4", "G4"];
        let b = ["B3", "D4", "G4"];
        assert_eq!(distance(&a, &b, metric(VoiceLeadingMetric::L1)), Some(3.0));
        let l2 = distance(&a, &b, metric(VoiceLeadingMetric::L2)).unwrap();
        assert!((l2 - 5f64.sqrt()).abs() < 1e-9);
        assert_eq!(
            distance(&a, &b, metric(VoiceLeadingMetric::Linf)),
            Some(2.0)
        );
    }

    #[test]
    fn different_sizes_double_notes_of_the_smaller_voicing() {
        assert_eq!(
            get(&["C4", "E4", "G4"], &["C4", "E4", "G4", "B4"], L1),
            Some(VoiceLeadingMapping {
                distance: 4.0,
                moves: moves(&[("C4", "C4"), ("E4", "E4"), ("G4", "G4"), ("G4", "B4")]),
            })
        );
        assert_eq!(
            distance(&["C4", "E4", "G4", "B4"], &["C4", "E4", "G4"], L1),
            Some(4.0)
        );
    }

    #[test]
    fn invalid_voicings() {
        assert_eq!(get(&[], &["C4"], L1), None);
        assert_eq!(distance(&["C4", "E4"], &["C"], L1), None);
        assert_eq!(distance(&["C4"], &["x"], L1), None);
    }

    #[test]
    fn distance_laws() {
        let mut rnd = random(1);
        for _ in 0..200 {
            let size = 2 + rnd(3);
            let a = random_voicing(&mut rnd, size);
            let b = random_voicing(&mut rnd, size);
            let c = random_voicing(&mut rnd, size);
            let (a, b, c) = (strs(&a), strs(&b), strs(&c));
            for m in [
                VoiceLeadingMetric::L1,
                VoiceLeadingMetric::L2,
                VoiceLeadingMetric::Linf,
            ] {
                let d = |x: &[&str], y: &[&str]| distance(x, y, metric(m)).unwrap();
                assert_eq!(d(&a, &a), 0.0);
                assert!((d(&a, &b) - d(&b, &a)).abs() < 1e-9);
                assert!(d(&a, &c) <= d(&a, &b) + d(&b, &c) + 1e-9);
            }
            // no matching of the voices is smaller (brute force)
            let brute = permutations(&b)
                .iter()
                .map(|p| {
                    a.iter()
                        .zip(p)
                        .map(|(x, y)| distance(&[x], &[y], L1).unwrap())
                        .sum::<f64>()
                })
                .fold(f64::INFINITY, f64::min);
            assert_eq!(distance(&a, &b, L1), Some(brute));
        }
    }

    fn pc(a: &str, b: &str) -> Option<f64> {
        let (a, b) = (chord::notes(a, None), chord::notes(b, None));
        pc_distance(&strs(&a), &strs(&b), L1)
    }

    #[test]
    fn pc_distance_neo_riemannian_moves() {
        assert_eq!(pc("C", "Cm"), Some(1.0)); // P
        assert_eq!(pc("C", "Em"), Some(1.0)); // L
        assert_eq!(pc("C", "Am"), Some(2.0)); // R
        assert_eq!(pc("C", "F"), Some(3.0));
        assert_eq!(pc("Dm7", "G7"), Some(3.0));
        assert_eq!(pc("G7", "Cmaj7"), Some(3.0));
    }

    #[test]
    fn pc_distance_ignores_octaves_and_repeated_pitch_classes() {
        assert_eq!(
            pc_distance(&["C2", "E5", "G3", "C6"], &["C", "E", "A"], L1),
            Some(2.0)
        );
    }

    #[test]
    fn pc_distance_different_sizes() {
        assert_eq!(
            pc_distance(&["C", "E", "G"], &["C", "E", "G", "B"], L1),
            Some(1.0)
        );
    }

    #[test]
    fn pc_distance_invalid_input() {
        assert_eq!(pc_distance(&[], &["C"], L1), None);
        assert_eq!(pc_distance(&["C", "x"], &["C"], L1), None);
    }

    #[test]
    fn pc_distance_laws() {
        let mut rnd = random(2);
        for _ in 0..300 {
            let size = 2 + rnd(4) as usize;
            let mut pcs = |n: usize| {
                let mut set: Vec<i32> = vec![];
                while set.len() < n {
                    let x = rnd(12) as i32;
                    if !set.contains(&x) {
                        set.push(x);
                    }
                }
                set
            };
            let a = pcs(size);
            let b = pcs(size);
            let names = |list: &[i32]| -> Vec<String> {
                list.iter().map(|c| note::from_midi(60 + c)).collect()
            };
            let brute = permutations(&b)
                .iter()
                .map(|p| a.iter().zip(p).map(|(x, y)| pc_move(*x, *y)).sum::<i32>())
                .min()
                .map(f64::from);
            let (na, nb) = (names(&a), names(&b));
            assert_eq!(pc_distance(&strs(&na), &strs(&nb), L1), brute);
            assert_eq!(pc_distance(&strs(&nb), &strs(&na), L1), brute);
        }
    }

    fn candidates() -> Vec<Vec<Vec<String>>> {
        vec![
            vec![voicing(&["C4", "E4", "G4"])],
            vec![voicing(&["F4", "A4", "C5"]), voicing(&["C4", "F4", "A4"])],
            vec![voicing(&["G4", "B4", "D5"]), voicing(&["B3", "D4", "G4"])],
        ]
    }

    #[test]
    fn path_the_smoothest_path() {
        assert_eq!(
            path(&candidates(), VoiceLeadingPathOptions::default()),
            VoiceLeadingPath {
                voicings: vec![
                    some_voicing(&["C4", "E4", "G4"]),
                    some_voicing(&["C4", "F4", "A4"]),
                    some_voicing(&["B3", "D4", "G4"]),
                ],
                cost: 9.0,
                steps: vec![0.0, 3.0, 6.0],
            }
        );
    }

    #[test]
    fn path_never_worse_than_greedy_and_equal_to_brute_force() {
        let mut rnd = random(3);
        let d = |a: &[String], b: &[String]| distance(&strs(a), &strs(b), L1).unwrap();
        for _ in 0..100 {
            let chords: Vec<Vec<Vec<String>>> = (0..2 + rnd(3))
                .map(|_| {
                    (0..1 + rnd(4))
                        .map(|_| random_voicing(&mut rnd, 3))
                        .collect()
                })
                .collect();
            // brute force over every combination
            let all = chords.iter().fold(vec![vec![]], |paths, list| {
                paths
                    .iter()
                    .flat_map(|p: &Vec<Vec<String>>| {
                        list.iter().map(move |v| {
                            let mut p = p.clone();
                            p.push(v.clone());
                            p
                        })
                    })
                    .collect::<Vec<_>>()
            });
            let cost = |p: &[Vec<String>]| -> f64 { p.windows(2).map(|w| d(&w[0], &w[1])).sum() };
            let best = all.iter().map(|p| cost(p)).fold(f64::INFINITY, f64::min);
            // greedy: the closest candidate at each step
            let mut greedy = vec![chords[0][0].clone()];
            for list in &chords[1..] {
                let prev = greedy.last().unwrap().clone();
                let mut next = &list[0];
                for v in list {
                    if d(&prev, v) < d(&prev, next) {
                        next = v;
                    }
                }
                greedy.push(next.clone());
            }
            let result = path(&chords, VoiceLeadingPathOptions::default());
            assert_eq!(result.cost, best);
            let voicings: Vec<Vec<String>> = result.voicings.iter().flatten().cloned().collect();
            assert_eq!(cost(&voicings), best);
            assert!(result.cost <= cost(&greedy));
            assert_eq!(result.steps.iter().sum::<f64>(), best);
        }
    }

    #[test]
    fn path_previous_voicing() {
        let result = path(
            &candidates()[1..2],
            VoiceLeadingPathOptions {
                previous: Some(voicing(&["E4", "G4", "C5"])),
                ..Default::default()
            },
        );
        assert_eq!(result.voicings, [some_voicing(&["F4", "A4", "C5"])]);
        assert_eq!(result.cost, 3.0);
    }

    #[test]
    fn path_costs_of_the_candidates() {
        let result = path(
            &candidates(),
            VoiceLeadingPathOptions {
                costs: vec![vec![0.0], vec![0.0, 100.0], vec![0.0, 0.0]],
                ..Default::default()
            },
        );
        assert_eq!(result.voicings[1], some_voicing(&["F4", "A4", "C5"]));
    }

    #[test]
    fn path_max_leap_skips_large_moves_unless_every_candidate_needs_one() {
        let result = path(
            &[
                vec![voicing(&["C4", "E4", "G4"])],
                vec![voicing(&["C5", "E5", "G5"]), voicing(&["B3", "D4", "G4"])],
            ],
            VoiceLeadingPathOptions {
                max_leap: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(result.voicings[1], some_voicing(&["B3", "D4", "G4"]));
        let forced = path(
            &[
                vec![voicing(&["C4", "E4", "G4"])],
                vec![voicing(&["C5", "E5", "G5"])],
            ],
            VoiceLeadingPathOptions {
                max_leap: Some(2),
                ..Default::default()
            },
        );
        assert_eq!(forced.voicings[1], some_voicing(&["C5", "E5", "G5"]));
    }

    #[test]
    fn path_max_leap_does_not_lead_from_a_skipped_candidate() {
        // A5 is skipped, so every candidate of the last chord needs a large move
        let result = path(
            &[
                vec![voicing(&["C4"])],
                vec![voicing(&["D4"]), voicing(&["A5"])],
                vec![voicing(&["G5"]), voicing(&["E5"])],
            ],
            VoiceLeadingPathOptions {
                max_leap: Some(4),
                ..Default::default()
            },
        );
        assert_eq!(
            result,
            VoiceLeadingPath {
                voicings: vec![
                    some_voicing(&["C4"]),
                    some_voicing(&["D4"]),
                    some_voicing(&["E5"])
                ],
                cost: 16.0,
                steps: vec![0.0, 2.0, 14.0],
            }
        );
    }

    #[test]
    fn path_chords_without_candidates() {
        assert_eq!(
            path(
                &[
                    vec![voicing(&["C4", "E4", "G4"])],
                    vec![],
                    vec![voicing(&["C4", "F4", "A4"]), voicing(&["F4", "A4", "C5"])],
                ],
                VoiceLeadingPathOptions::default()
            ),
            VoiceLeadingPath {
                voicings: vec![
                    some_voicing(&["C4", "E4", "G4"]),
                    None,
                    some_voicing(&["C4", "F4", "A4"])
                ],
                cost: 3.0,
                steps: vec![0.0, 0.0, 3.0],
            }
        );
        assert_eq!(
            path(&[], VoiceLeadingPathOptions::default()),
            VoiceLeadingPath {
                voicings: vec![],
                cost: 0.0,
                steps: vec![],
            }
        );
        assert_eq!(
            path(
                &[vec![], vec![voicing(&["x"])]],
                VoiceLeadingPathOptions::default()
            ),
            VoiceLeadingPath {
                voicings: vec![None, None],
                cost: 0.0,
                steps: vec![0.0, 0.0],
            }
        );
    }

    #[test]
    fn path_ties_keep_the_first_candidate() {
        let result = path(
            &[
                vec![voicing(&["C4"])],
                vec![voicing(&["B3"]), voicing(&["C#4"])],
            ],
            VoiceLeadingPathOptions::default(),
        );
        assert_eq!(result.voicings[1], some_voicing(&["B3"]));
    }
}
