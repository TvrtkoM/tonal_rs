//! Create and manipulate rhythmic onset patterns.
//!
//! A [`RhythmPattern`] is a sequence of `0`/`1` steps where `1` marks an onset.
//! Build patterns from binary/hex numbers ([`binary`], [`hex`]), durations
//! ([`from_durations`]), onset positions ([`from_onsets`]), randomness
//! ([`random`], [`probability`]) or the Euclidean algorithm ([`euclid`]), and
//! [`rotate`] them. [`onsets`], which builds from inter-onset gaps, is
//! deprecated.
//!
//! Read a pattern back as onset positions ([`to_onsets`]) or durations
//! ([`to_durations`]), and measure it with Toussaint's rhythm measures:
//! [`complement`], [`necklace`], [`interval_vector`], [`is_maximally_even`],
//! [`evenness`], [`is_deep`], [`has_oddity`], [`oddity`], [`offbeatness`] and
//! [`distance`] (see [`RhythmDistanceMetric`]).
//!
//! A [`RhythmPattern`] is a `Vec<u8>`, so a slice can hold values other than
//! `0` and `1`. [`rotate`] rotates it as it is; the other functions that take
//! a pattern return their empty value (`[]`, `None` or `false`).

/// A rhythm as a sequence of steps, where `1` is an onset and `0` is a rest.
pub type RhythmPattern = Vec<u8>;

/// Build a pattern from the binary digits of each number.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::binary(&[13]), [1, 1, 0, 1]);
/// assert_eq!(rhythm_pattern::binary(&[12, 13]), [1, 1, 0, 0, 1, 1, 0, 1]);
/// ```
pub fn binary(numbers: &[u32]) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    for number in numbers {
        for digit in format!("{number:b}").chars() {
            pattern.push(if digit == '1' { 1 } else { 0 });
        }
    }
    pattern
}

/// Build a pattern from a hexadecimal string, four steps per hex digit.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::hex("8f"), [1, 0, 0, 0, 1, 1, 1, 1]);
/// ```
pub fn hex(hex_number: &str) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    for c in hex_number.chars() {
        let binary = match c.to_digit(16) {
            Some(digit) => format!("{digit:04b}"),
            None => "0000".to_string(),
        };
        for digit in binary.chars() {
            pattern.push(if digit == '1' { 1 } else { 0 });
        }
    }
    pattern
}

/// Build a pattern from inter-onset gaps: each number is the count of rests
/// following an onset.
///
/// The numbers are gaps, not onsets: [`from_durations`] with each number + 1
/// gives the same pattern (`onsets(&[1, 2])` is `from_durations(&[2, 3])`).
///
/// ```rust
/// # #![allow(deprecated)]
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::onsets(&[1, 2, 2, 1]), [1, 0, 1, 0, 0, 1, 0, 0, 1, 0]);
/// assert_eq!(rhythm_pattern::onsets(&[1, 2]), rhythm_pattern::from_durations(&[2, 3]));
/// ```
#[deprecated(note = "the numbers are gaps: use from_durations with each number + 1")]
pub fn onsets(numbers: &[u32]) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    for number in numbers {
        pattern.push(1);
        pattern.extend(std::iter::repeat_n(0, *number as usize));
    }
    pattern
}

/// Build a pattern from durations: each duration is an onset followed by
/// rests, so a duration of `n` takes `n` steps. A duration of 0 adds nothing.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::from_durations(&[3, 3, 2]), [1, 0, 0, 1, 0, 0, 1, 0]);
/// assert_eq!(rhythm_pattern::from_durations(&[1, 2, 2, 1]), [1, 1, 0, 1, 0, 1]);
/// assert_eq!(rhythm_pattern::from_durations(&[2, 0, 1]), [1, 0, 1]);
/// ```
pub fn from_durations(durations: &[u32]) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    for duration in durations {
        if *duration > 0 {
            pattern.push(1);
            pattern.extend(std::iter::repeat_n(0, *duration as usize - 1));
        }
    }
    pattern
}

/// Build a pattern from the positions of its onsets, counted from 0.
///
/// The length defaults to the last position + 1; positions at or past the
/// length are left out.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::from_onsets(&[0, 3, 6], Some(8)), [1, 0, 0, 1, 0, 0, 1, 0]);
/// assert_eq!(rhythm_pattern::from_onsets(&[0, 2, 5, 8], None), [1, 0, 1, 0, 0, 1, 0, 0, 1]);
/// assert_eq!(rhythm_pattern::from_onsets(&[0, 3], Some(2)), [1, 0]);
/// ```
pub fn from_onsets(positions: &[u32], length: Option<usize>) -> RhythmPattern {
    let size = length.unwrap_or_else(|| positions.iter().max().map_or(0, |max| *max as usize + 1));
    let mut pattern = vec![0; size];
    for position in positions {
        if let Some(step) = pattern.get_mut(*position as usize) {
            *step = 1;
        }
    }
    pattern
}

fn is_pattern(pattern: &[u8]) -> bool {
    pattern.iter().all(|step| *step <= 1)
}

/// Get the positions of the onsets of a pattern, counted from 0.
///
/// Returns an empty vec if the pattern has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::to_onsets(&[1, 0, 0, 1, 0, 0, 1, 0]), [0, 3, 6]);
/// assert!(rhythm_pattern::to_onsets(&[1, 2]).is_empty());
/// ```
pub fn to_onsets(pattern: &[u8]) -> Vec<usize> {
    if !is_pattern(pattern) {
        return Vec::new();
    }
    pattern
        .iter()
        .enumerate()
        .filter(|(_, step)| **step == 1)
        .map(|(i, _)| i)
        .collect()
}

/// Get the durations of a pattern: the number of steps from each onset to the
/// next.
///
/// The pattern is a loop, so the last onset lasts until the first one comes
/// round again (rests before the first onset count there). Returns an empty
/// vec if the pattern has no onsets or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::to_durations(&[1, 0, 0, 1, 0, 0, 1, 0]), [3, 3, 2]);
/// assert_eq!(rhythm_pattern::to_durations(&[0, 1, 0, 1]), [2, 2]);
/// ```
pub fn to_durations(pattern: &[u8]) -> Vec<usize> {
    let positions = to_onsets(pattern);
    let n = pattern.len();
    positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let next = if i + 1 < positions.len() {
                positions[i + 1]
            } else {
                positions[0] + n
            };
            next - p
        })
        .collect()
}

/// Build a random pattern of the given length, using `rnd` (values in `[0, 1)`)
/// as the randomness source.
///
/// A step is an onset when `rnd()` is at least `probability`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// // a constant source above the threshold marks every step as an onset
/// assert_eq!(rhythm_pattern::random_with(4, 0.5, || 1.0), [1, 1, 1, 1]);
/// ```
pub fn random_with(length: usize, probability: f64, mut rnd: impl FnMut() -> f64) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    for _ in 0..length {
        pattern.push(if rnd() >= probability { 1 } else { 0 });
    }
    pattern
}

/// Build a random pattern of the given length using the `rand` crate.
///
/// Only available with the `random` feature enabled.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::random(8, 0.5).len(), 8);
/// ```
#[cfg(feature = "random")]
pub fn random(length: usize, probability: f64) -> RhythmPattern {
    random_with(length, probability, rand::random::<f64>)
}

/// Build a pattern where each step is an onset with its own probability, using
/// `rnd` as the randomness source.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(
///     rhythm_pattern::probability_with(&[0.5, 0.2, 0.0, 1.0, 0.0], || 0.5),
///     [1, 0, 0, 1, 0],
/// );
/// ```
pub fn probability_with(probabilities: &[f64], mut rnd: impl FnMut() -> f64) -> RhythmPattern {
    probabilities
        .iter()
        .map(|p| if rnd() <= *p { 1 } else { 0 })
        .collect()
}

/// Build a pattern where each step is an onset with its own probability, using
/// the `rand` crate.
///
/// Only available with the `random` feature enabled.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// // probability 1.0 is always an onset, regardless of the random draw
/// assert_eq!(rhythm_pattern::probability(&[1.0, 1.0, 1.0]), [1, 1, 1]);
/// ```
#[cfg(feature = "random")]
pub fn probability(probabilities: &[f64]) -> RhythmPattern {
    probability_with(probabilities, rand::random::<f64>)
}

/// Rotate a pattern by a number of steps (positive rotates right).
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::rotate(&[1, 0, 0, 1], 1), [1, 1, 0, 0]);
/// assert_eq!(rhythm_pattern::rotate(&[1, 0, 0, 1], -1), [0, 0, 1, 1]);
/// ```
pub fn rotate(pattern: &[u8], rotations: i32) -> RhythmPattern {
    let len = pattern.len();
    if len == 0 {
        return RhythmPattern::new();
    }
    let len_i = len as i32;
    (0..len_i)
        .map(|i| {
            let pos = (i - rotations).rem_euclid(len_i) as usize;
            pattern[pos]
        })
        .collect()
}

/// Build a Euclidean rhythm distributing `beats` onsets as evenly as possible
/// over `steps` steps.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::euclid(8, 3), [1, 0, 0, 1, 0, 0, 1, 0]);
/// // no beats, only rests
/// assert_eq!(rhythm_pattern::euclid(4, 0), [0, 0, 0, 0]);
/// ```
pub fn euclid(steps: usize, beats: usize) -> RhythmPattern {
    let mut pattern = RhythmPattern::new();
    let mut d: i64 = -1;
    for i in 0..steps {
        let v = ((i as f64) * (beats as f64 / steps as f64)).floor() as i64;
        pattern.push(if beats > 0 && v != d { 1 } else { 0 });
        d = v;
    }
    pattern
}

// The shortest distance between two steps of a cycle of n steps
fn geodesic(a: usize, b: usize, n: usize) -> usize {
    let d = a.abs_diff(b) % n;
    d.min(n - d)
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Get the complement of a pattern: the rhythm of its rests (every `0`
/// becomes `1` and every `1` becomes `0`).
///
/// Returns an empty vec if the pattern has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(
///     rhythm_pattern::complement(&[1, 0, 0, 1, 0, 0, 1, 0]),
///     [0, 1, 1, 0, 1, 1, 0, 1],
/// );
/// ```
pub fn complement(pattern: &[u8]) -> RhythmPattern {
    if !is_pattern(pattern) {
        return RhythmPattern::new();
    }
    pattern.iter().map(|step| 1 - step).collect()
}

/// Get the necklace of a pattern: the rotation that is the largest when read
/// as a binary number, so it starts with an onset.
///
/// All the rotations of a pattern have the same necklace, so two rhythms are
/// rotations of each other when their necklaces are equal. Returns an empty
/// vec if the pattern has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(
///     rhythm_pattern::necklace(&[0, 1, 0, 0, 1, 0, 0, 1]),
///     [1, 0, 1, 0, 0, 1, 0, 0],
/// );
/// ```
pub fn necklace(pattern: &[u8]) -> RhythmPattern {
    if !is_pattern(pattern) {
        return RhythmPattern::new();
    }
    let mut best = pattern.to_vec();
    for r in 1..pattern.len() {
        let rotation = rotate(pattern, -(r as i32));
        if rotation > best {
            best = rotation;
        }
    }
    best
}

/// Get the interval vector of a pattern: how many pairs of onsets are at each
/// distance, from 1 to half the length.
///
/// The distance between two onsets is the shortest way round the loop (in a
/// cycle of 16 steps, the onsets at 0 and 10 are 6 steps apart). Index 0 is
/// distance 1. Returns an empty vec if the pattern has a value other than `0`
/// and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// let son = rhythm_pattern::from_durations(&[3, 3, 4, 2, 4]);
/// assert_eq!(rhythm_pattern::interval_vector(&son), [0, 1, 2, 2, 0, 3, 2, 0]);
/// ```
pub fn interval_vector(pattern: &[u8]) -> Vec<usize> {
    if !is_pattern(pattern) {
        return Vec::new();
    }
    let n = pattern.len();
    let positions = to_onsets(pattern);
    let mut vector = vec![0; n / 2];
    for (i, a) in positions.iter().enumerate() {
        for b in &positions[i + 1..] {
            vector[geodesic(*a, *b, n) - 1] += 1;
        }
    }
    vector
}

/// Test whether a pattern is maximally even: its onsets are spread over the
/// loop as evenly as the steps allow.
///
/// Every pair of onsets that are the same number of onsets apart is the same
/// number of steps apart, or one step more. Patterns with fewer than two
/// onsets are maximally even, and [`euclid`] always gives one. Returns `false`
/// if the pattern is empty or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert!(rhythm_pattern::is_maximally_even(&[1, 0, 0, 1, 0, 0, 1, 0]));
/// assert!(!rhythm_pattern::is_maximally_even(&[1, 1, 0, 1, 0, 0, 0, 0]));
/// ```
pub fn is_maximally_even(pattern: &[u8]) -> bool {
    if !is_pattern(pattern) || pattern.is_empty() {
        return false;
    }
    let n = pattern.len();
    let positions = to_onsets(pattern);
    let k = positions.len();
    for span in 1..k {
        let sizes: Vec<usize> = positions
            .iter()
            .enumerate()
            .map(|(i, p)| (positions[(i + span) % k] + n - p) % n)
            .collect();
        let max = sizes.iter().max().unwrap();
        let min = sizes.iter().min().unwrap();
        if max - min > 1 {
            return false;
        }
    }
    true
}

// The sum of the straight-line distances between every pair of onsets, with
// the steps on a circle of radius 1/2
fn chord_sum(positions: &[usize], n: usize) -> f64 {
    let mut sum = 0.0;
    for (i, a) in positions.iter().enumerate() {
        for b in &positions[i + 1..] {
            sum += (std::f64::consts::PI * (*b - *a) as f64 / n as f64).sin();
        }
    }
    sum
}

/// Get how evenly the onsets of a pattern are spread over the loop, at most 1.
///
/// It is the sum of the straight-line distances between every pair of onsets,
/// with the steps drawn on a circle, divided by the same sum for a maximally
/// even pattern with as many onsets. It is 1 for a maximally even pattern (and
/// for one with fewer than two onsets), and lower the more the onsets bunch
/// together. Returns `None` if the pattern is empty or has a value other than
/// `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// let bossa = rhythm_pattern::from_durations(&[3, 3, 4, 3, 3]);
/// assert_eq!(rhythm_pattern::evenness(&bossa), Some(1.0));
/// let son = rhythm_pattern::from_durations(&[3, 3, 4, 2, 4]);
/// assert!(rhythm_pattern::evenness(&son).unwrap() < 1.0);
/// ```
pub fn evenness(pattern: &[u8]) -> Option<f64> {
    if !is_pattern(pattern) || pattern.is_empty() {
        return None;
    }
    if is_maximally_even(pattern) {
        return Some(1.0);
    }
    let n = pattern.len();
    let positions = to_onsets(pattern);
    let even = to_onsets(&euclid(n, positions.len()));
    Some(chord_sum(&positions, n) / chord_sum(&even, n))
}

/// Test whether a pattern is deep: each distance between two onsets (from
/// [`interval_vector`]) occurs a different number of times.
///
/// Distances that don't occur aren't counted. Returns `false` if the pattern
/// has fewer than two onsets or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert!(rhythm_pattern::is_deep(&[1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1]));
/// let son = rhythm_pattern::from_durations(&[3, 3, 4, 2, 4]);
/// assert!(!rhythm_pattern::is_deep(&son));
/// ```
pub fn is_deep(pattern: &[u8]) -> bool {
    let counts: Vec<usize> = interval_vector(pattern)
        .into_iter()
        .filter(|count| *count > 0)
        .collect();
    let distinct: std::collections::HashSet<usize> = counts.iter().copied().collect();
    !counts.is_empty() && distinct.len() == counts.len()
}

/// Test whether a pattern has rhythmic oddity: no two of its onsets are
/// opposite each other on the loop, so none splits it into two equal halves.
///
/// A pattern with an odd number of steps always has it. Returns `false` if the
/// pattern is empty or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert!(rhythm_pattern::has_oddity(&rhythm_pattern::from_durations(&[3, 3, 4, 2, 4])));
/// assert!(!rhythm_pattern::has_oddity(&rhythm_pattern::from_durations(&[4, 2, 4, 2, 4])));
/// ```
pub fn has_oddity(pattern: &[u8]) -> bool {
    if !is_pattern(pattern) || pattern.is_empty() {
        return false;
    }
    let n = pattern.len();
    if n % 2 == 1 {
        return true;
    }
    to_onsets(pattern)
        .iter()
        .all(|p| pattern[(p + n / 2) % n] == 0)
}

/// Get how far a pattern is from losing its rhythmic oddity: for each onset,
/// the number of steps to the nearest step opposite an onset, added up.
///
/// Higher is odder; a pattern with two opposite onsets can still score above
/// 0. Returns `None` if the length is odd (no step is opposite another), or if
/// the pattern is empty or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::oddity(&rhythm_pattern::from_durations(&[3, 3, 4, 2, 4])), Some(7));
/// assert_eq!(rhythm_pattern::oddity(&rhythm_pattern::from_durations(&[3, 3, 4, 4, 2])), Some(4));
/// ```
pub fn oddity(pattern: &[u8]) -> Option<u32> {
    if !is_pattern(pattern) || pattern.is_empty() {
        return None;
    }
    let n = pattern.len();
    if n % 2 == 1 {
        return None;
    }
    let positions = to_onsets(pattern);
    let opposite: Vec<usize> = positions.iter().map(|p| (p + n / 2) % n).collect();
    let sum: usize = positions
        .iter()
        .map(|p| {
            opposite
                .iter()
                .map(|o| geodesic(*p, *o, n))
                .min()
                .unwrap_or(0)
        })
        .sum();
    Some(sum as u32)
}

/// Get the off-beatness of a pattern: the number of onsets on steps that no
/// regular subdivision of the loop reaches, other than every step.
///
/// These are the steps that share no divisor with the length: the odd steps of
/// a loop of 16, steps 1, 5, 7 and 11 of a loop of 12. Returns `None` if the
/// pattern is empty or has a value other than `0` and `1`.
///
/// ```rust
/// use tonal_rs::rhythm_pattern;
/// assert_eq!(rhythm_pattern::offbeatness(&rhythm_pattern::from_durations(&[3, 3, 4, 2, 4])), Some(1));
/// assert_eq!(rhythm_pattern::offbeatness(&[1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1]), Some(3));
/// ```
pub fn offbeatness(pattern: &[u8]) -> Option<u32> {
    if !is_pattern(pattern) || pattern.is_empty() {
        return None;
    }
    let n = pattern.len();
    let count = to_onsets(pattern)
        .into_iter()
        .filter(|p| *p > 0 && gcd(*p, n) == 1)
        .count();
    Some(count as u32)
}

/// How [`distance`] compares two patterns.
///
/// ```rust
/// use tonal_rs::rhythm_pattern::RhythmDistanceMetric;
/// assert_eq!(RhythmDistanceMetric::default().to_string(), "hamming");
/// assert_eq!(RhythmDistanceMetric::Swap.to_string(), "swap");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RhythmDistanceMetric {
    /// The number of steps where the patterns differ (the default).
    #[default]
    Hamming,
    /// The number of swaps of a step with the next one that turn one pattern
    /// into the other.
    Swap,
}

impl std::fmt::Display for RhythmDistanceMetric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RhythmDistanceMetric::Hamming => "hamming",
            RhythmDistanceMetric::Swap => "swap",
        })
    }
}

/// Get the distance between two patterns of the same length.
///
/// - [`RhythmDistanceMetric::Hamming`]: the number of steps where they differ.
/// - [`RhythmDistanceMetric::Swap`]: the number of swaps of a step with the
///   next one that turn one into the other, which is how far each onset moves
///   (the first onset of one goes to the first of the other, and so on). Both
///   need the same number of onsets.
///
/// Returns `None` if the lengths (or, for `Swap`, the numbers of onsets)
/// differ, or if a pattern has a value other than `0` and `1`. Both distances
/// compare the patterns as written, so a rhythm and its rotation can be far
/// apart: compare their [`necklace`]s for that.
///
/// ```rust
/// use tonal_rs::rhythm_pattern::{self, RhythmDistanceMetric};
/// assert_eq!(
///     rhythm_pattern::distance(&[1, 0, 1, 0], &[1, 1, 0, 0], RhythmDistanceMetric::Hamming),
///     Some(2),
/// );
/// let shiko = rhythm_pattern::from_durations(&[4, 2, 4, 2, 4]);
/// let gahu = rhythm_pattern::from_durations(&[3, 3, 4, 4, 2]);
/// assert_eq!(rhythm_pattern::distance(&shiko, &gahu, RhythmDistanceMetric::Swap), Some(3));
/// ```
pub fn distance(a: &[u8], b: &[u8], metric: RhythmDistanceMetric) -> Option<u32> {
    if !is_pattern(a) || !is_pattern(b) || a.len() != b.len() {
        return None;
    }
    match metric {
        RhythmDistanceMetric::Hamming => {
            Some(a.iter().zip(b).filter(|(x, y)| x != y).count() as u32)
        }
        RhythmDistanceMetric::Swap => {
            let from = to_onsets(a);
            let to = to_onsets(b);
            if from.len() != to.len() {
                return None;
            }
            Some(
                from.iter()
                    .zip(&to)
                    .map(|(p, q)| p.abs_diff(*q))
                    .sum::<usize>() as u32,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_binary() {
        assert_eq!(binary(&[13]), [1, 1, 0, 1]);
        assert_eq!(binary(&[12, 13]), [1, 1, 0, 0, 1, 1, 0, 1]);
    }

    #[test]
    fn test_hex() {
        assert_eq!(hex("8f"), [1, 0, 0, 0, 1, 1, 1, 1]);
    }

    #[test]
    #[allow(deprecated)]
    fn test_onsets() {
        assert_eq!(onsets(&[1, 2, 2, 1]), [1, 0, 1, 0, 0, 1, 0, 0, 1, 0]);
    }

    #[test]
    fn test_random_with() {
        let mut current = 0.25;
        let sequential = || {
            current += 0.1;
            current
        };
        assert_eq!(random_with(5, 0.5, sequential), [0, 0, 1, 1, 1]);
    }

    #[cfg(feature = "random")]
    #[test]
    fn test_random() {
        let pattern = random(10, 0.5);
        assert_eq!(pattern.len(), 10);
    }

    #[test]
    fn test_probability_with() {
        assert_eq!(
            probability_with(&[0.5, 0.2, 0.0, 1.0, 0.0], || 0.5),
            [1, 0, 0, 1, 0]
        );
    }

    #[cfg(feature = "random")]
    #[test]
    fn test_probability() {
        let pattern = probability(&[0.5, 0.2, 0.0, 1.0, 0.0]);
        assert_eq!(pattern.len(), 5);
    }

    #[test]
    fn test_rotate() {
        assert_eq!(rotate(&[1, 0, 0, 1], 0), [1, 0, 0, 1]);
        assert_eq!(rotate(&[1, 0, 0, 1], 1), [1, 1, 0, 0]);
        assert_eq!(rotate(&[1, 0, 0, 1], 2), [0, 1, 1, 0]);
        assert_eq!(rotate(&[1, 0, 0, 1], 3), [0, 0, 1, 1]);
        assert_eq!(rotate(&[1, 0, 0, 1], 4), [1, 0, 0, 1]);
        assert_eq!(rotate(&[1, 0, 0, 1], -1), [0, 0, 1, 1]);
        assert_eq!(rotate(&[1, 0, 0, 1], -2), [0, 1, 1, 0]);
    }

    #[test]
    fn test_euclid() {
        assert_eq!(euclid(8, 3), [1, 0, 0, 1, 0, 0, 1, 0]);
    }

    #[test]
    #[allow(deprecated)]
    fn test_onsets_matches_from_durations() {
        assert_eq!(from_durations(&[2, 3, 3, 2]), onsets(&[1, 2, 2, 1]));
        assert_eq!(from_durations(&[2, 3]), onsets(&[1, 2]));
    }

    #[test]
    fn test_euclid_extra() {
        assert_eq!(euclid(4, 4), [1, 1, 1, 1]);
        assert!(euclid(0, 0).is_empty());
    }

    #[test]
    fn test_euclid_without_beats() {
        assert_eq!(euclid(4, 0), [0, 0, 0, 0]);
        assert_eq!(euclid(8, 0), [0; 8]);
    }

    // The six timelines of Toussaint's book, as durations in a loop of 16 steps
    const TIMELINES: [(&str, [u32; 5]); 6] = [
        ("shiko", [4, 2, 4, 2, 4]),
        ("son", [3, 3, 4, 2, 4]),
        ("rumba", [3, 4, 3, 2, 4]),
        ("soukous", [3, 3, 4, 1, 5]),
        ("gahu", [3, 3, 4, 4, 2]),
        ("bossa", [3, 3, 4, 3, 3]),
    ];
    const MAJOR: [u8; 12] = [1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1];
    const PENTATONIC: [u8; 12] = [1, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0];

    fn timeline(name: &str) -> RhythmPattern {
        let (_, d) = TIMELINES.iter().find(|(n, _)| *n == name).unwrap();
        from_durations(d)
    }

    fn by_name<T>(f: impl Fn(&[u8]) -> T) -> Vec<T> {
        TIMELINES.iter().map(|(n, _)| f(&timeline(n))).collect()
    }

    #[test]
    fn test_from_durations() {
        assert_eq!(from_durations(&[3, 3, 2]), [1, 0, 0, 1, 0, 0, 1, 0]);
        assert_eq!(from_durations(&[1, 2, 2, 1]), [1, 1, 0, 1, 0, 1]);
        assert_eq!(from_durations(&[2, 0, 1]), [1, 0, 1]);
        assert!(from_durations(&[]).is_empty());
        assert!(from_durations(&[0, 0]).is_empty());
    }

    #[test]
    fn test_from_onsets() {
        assert_eq!(from_onsets(&[0, 3, 6], Some(8)), [1, 0, 0, 1, 0, 0, 1, 0]);
        assert_eq!(
            from_onsets(&[0, 2, 5, 8], Some(10)),
            [1, 0, 1, 0, 0, 1, 0, 0, 1, 0]
        );
        assert_eq!(
            from_onsets(&[0, 2, 5, 8], None),
            [1, 0, 1, 0, 0, 1, 0, 0, 1]
        );
        assert_eq!(from_onsets(&[2, 0], None), [1, 0, 1]);
        assert_eq!(from_onsets(&[1, 1], None), [0, 1]);
        assert_eq!(from_onsets(&[0, 3], Some(2)), [1, 0]);
        assert_eq!(from_onsets(&[], Some(3)), [0, 0, 0]);
        assert!(from_onsets(&[], None).is_empty());
        assert!(from_onsets(&[0, 1], Some(0)).is_empty());
    }

    #[test]
    fn test_to_onsets_and_durations() {
        assert_eq!(to_onsets(&[1, 0, 0, 1, 0, 0, 1, 0]), [0, 3, 6]);
        assert_eq!(to_durations(&[1, 0, 0, 1, 0, 0, 1, 0]), [3, 3, 2]);
        // a loop: the rests before the first onset belong to the last one
        assert_eq!(to_durations(&[0, 1, 0, 1]), [2, 2]);
        assert_eq!(to_durations(&[0, 0, 1, 0]), [4]);
        assert_eq!(to_durations(&[1]), [1]);
        assert!(to_durations(&[0, 0]).is_empty());
        assert!(to_onsets(&[]).is_empty());
        assert!(to_onsets(&[0, 0]).is_empty());
    }

    #[test]
    fn test_round_trips() {
        for (name, durations) in TIMELINES {
            let p = timeline(name);
            assert_eq!(p.len(), 16);
            assert_eq!(to_durations(&p), durations.map(|d| d as usize));
            assert_eq!(
                from_durations(
                    &to_durations(&p)
                        .iter()
                        .map(|d| *d as u32)
                        .collect::<Vec<_>>()
                ),
                p
            );
            let onsets: Vec<u32> = to_onsets(&p).iter().map(|o| *o as u32).collect();
            assert_eq!(from_onsets(&onsets, Some(p.len())), p);
        }
        for n in 1..=12 {
            for k in 0..=n {
                let p = rotate(&euclid(n, k), k as i32);
                let onsets: Vec<u32> = to_onsets(&p).iter().map(|o| *o as u32).collect();
                assert_eq!(from_onsets(&onsets, Some(n)), p);
                let total: usize = to_durations(&p).iter().sum();
                assert_eq!(total, if k > 0 { n } else { 0 });
            }
        }
    }

    #[test]
    fn test_invalid_values() {
        assert!(to_onsets(&[1, 2]).is_empty());
        assert!(to_durations(&[1, 2]).is_empty());
        assert!(complement(&[1, 2]).is_empty());
        assert!(necklace(&[1, 2]).is_empty());
        assert!(interval_vector(&[1, 2]).is_empty());
        assert!(!is_maximally_even(&[1, 2]));
        assert_eq!(evenness(&[1, 2]), None);
        assert!(!is_deep(&[1, 2]));
        assert!(!has_oddity(&[1, 2]));
        assert_eq!(oddity(&[1, 2]), None);
        assert_eq!(offbeatness(&[1, 2]), None);
        assert_eq!(
            distance(&[1, 2], &[1, 0], RhythmDistanceMetric::Hamming),
            None
        );
        assert_eq!(distance(&[1, 0], &[1, 2], RhythmDistanceMetric::Swap), None);
    }

    #[test]
    fn test_complement() {
        assert_eq!(
            complement(&[1, 0, 0, 1, 0, 0, 1, 0]),
            [0, 1, 1, 0, 1, 1, 0, 1]
        );
        let son = timeline("son");
        assert_eq!(complement(&complement(&son)), son);
        assert!(complement(&[]).is_empty());
        assert_eq!(complement(&[0, 0]), [1, 1]);
    }

    #[test]
    fn test_necklace() {
        assert_eq!(
            necklace(&[0, 1, 0, 0, 1, 0, 0, 1]),
            [1, 0, 1, 0, 0, 1, 0, 0]
        );
        let son = timeline("son");
        for r in 0..16 {
            assert_eq!(necklace(&rotate(&son, r)), necklace(&son));
        }
        assert_ne!(necklace(&son), necklace(&timeline("rumba")));
        assert!(necklace(&[]).is_empty());
        assert_eq!(necklace(&[0, 0, 0]), [0, 0, 0]);
    }

    #[test]
    fn test_interval_vector() {
        assert_eq!(interval_vector(&timeline("son")), [0, 1, 2, 2, 0, 3, 2, 0]);
        let sorted = by_name(|p| {
            let mut v = interval_vector(p);
            v.sort();
            v.iter().map(|c| c.to_string()).collect::<String>()
        });
        assert_eq!(
            sorted,
            [
                "00001234", "00012223", "00111223", "01111222", "01111222", "00001234"
            ]
        );
        let distinct = by_name(|p| interval_vector(p).iter().filter(|c| **c > 0).count());
        assert_eq!(distinct, [4, 5, 6, 7, 7, 4]);
        assert_eq!(interval_vector(&MAJOR), [2, 5, 4, 3, 6, 1]);
        assert!(interval_vector(&[1]).is_empty());
        assert!(interval_vector(&[]).is_empty());
        assert_eq!(interval_vector(&[0, 0, 0, 0]), [0, 0]);
    }

    #[test]
    fn test_is_maximally_even() {
        assert!(is_maximally_even(&[1, 0, 0, 1, 0, 0, 1, 0]));
        assert!(!is_maximally_even(&[1, 1, 0, 1, 0, 0, 0, 0]));
        assert_eq!(
            by_name(is_maximally_even),
            [false, false, false, false, false, true]
        );
        assert!(is_maximally_even(&MAJOR));
        assert!(is_maximally_even(&PENTATONIC));
        for n in 1..=24 {
            for k in 0..=n {
                let p = euclid(n, k);
                assert!(is_maximally_even(&p), "euclid({n}, {k})");
                assert!(is_maximally_even(&rotate(&p, 5)));
            }
        }
        assert!(!is_maximally_even(&[]));
        assert!(is_maximally_even(&[0, 0, 0]));
    }

    #[test]
    fn test_evenness() {
        let ev: Vec<f64> = by_name(|p| evenness(p).unwrap());
        // shiko, son, rumba, soukous, gahu, bossa
        assert_eq!(ev[5], 1.0);
        assert!(ev[5] > ev[1]);
        assert!(ev[1] > ev[3]);
        assert!((ev[1] - 0.9972137053736072).abs() < 1e-12);
        assert_eq!(evenness(&MAJOR), Some(1.0));
        let son = timeline("son");
        for r in 0..16 {
            assert!((evenness(&rotate(&son, r)).unwrap() - ev[1]).abs() < 1e-12);
        }
        // bunched onsets are the least even
        assert!(evenness(&from_onsets(&[0, 1, 2, 3, 4], Some(16))).unwrap() < 0.5);
        assert_eq!(evenness(&[0, 0, 0]), Some(1.0));
        assert_eq!(evenness(&[1, 0, 0]), Some(1.0));
        assert_eq!(evenness(&[]), None);
    }

    #[test]
    fn test_is_deep() {
        assert_eq!(by_name(is_deep), [true, false, false, false, false, true]);
        assert!(is_deep(&MAJOR));
        assert!(is_deep(&PENTATONIC));
        assert!(is_deep(&from_onsets(&[2, 5, 8, 11], Some(16))));
        assert!(!is_deep(&[1, 0, 0]));
        assert!(!is_deep(&[0, 0, 0, 0]));
        assert!(!is_deep(&[]));
    }

    #[test]
    fn test_oddity() {
        assert_eq!(by_name(has_oddity), [false, true, true, false, false, true]);
        assert_eq!(
            by_name(oddity),
            [Some(6), Some(7), Some(5), Some(5), Some(4), Some(6)]
        );
        assert!(has_oddity(&[1, 0, 0]));
        assert_eq!(oddity(&[1, 0, 0]), None);
        assert!(!has_oddity(&[]));
        assert_eq!(oddity(&[]), None);
        assert!(has_oddity(&[0, 0, 0, 0]));
        assert_eq!(oddity(&[0, 0, 0, 0]), Some(0));
    }

    #[test]
    fn test_offbeatness() {
        assert_eq!(
            by_name(offbeatness),
            [Some(0), Some(1), Some(2), Some(2), Some(1), Some(2)]
        );
        assert_eq!(offbeatness(&MAJOR), Some(3));
        assert_eq!(offbeatness(&[1]), Some(0));
        assert_eq!(offbeatness(&[0, 0, 0]), Some(0));
        assert_eq!(offbeatness(&[]), None);
    }

    #[test]
    fn test_distance() {
        use RhythmDistanceMetric::{Hamming, Swap};
        assert_eq!(
            distance(&timeline("shiko"), &timeline("gahu"), Swap),
            Some(3)
        );
        assert_eq!(distance(&[1, 0, 1, 0], &[1, 1, 0, 0], Hamming), Some(2));
        assert_eq!(
            distance(
                &[1, 0, 1, 0],
                &[1, 1, 0, 0],
                RhythmDistanceMetric::default()
            ),
            Some(2)
        );
        for (a, _) in TIMELINES {
            for (b, _) in TIMELINES {
                let d = distance(&timeline(a), &timeline(b), Swap);
                assert_eq!(d, distance(&timeline(b), &timeline(a), Swap));
                if a == b {
                    assert_eq!(d, Some(0));
                }
            }
        }
        assert_eq!(distance(&[1, 0], &[1, 0, 0], Hamming), None);
        assert_eq!(distance(&[1, 0], &[1, 1], Swap), None);
        assert_eq!(distance(&[], &[], Hamming), Some(0));
        assert_eq!(distance(&[], &[], Swap), Some(0));
        assert_eq!(distance(&[0, 0], &[0, 0], Swap), Some(0));
        assert_eq!(distance(&[1, 0], &[0, 1], Swap), Some(1));
    }
}
