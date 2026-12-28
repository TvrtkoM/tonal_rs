//! Place the tones of a voicing in a range: every arrangement that passes the
//! constraints, and the cost that ranks them.

use std::collections::HashSet;

use super::spacing::{has_spacing, steps_of};
use super::templates::{Placed, degree_num};
use super::{AnchorMode, NoteRange, Top, VoicingBass, VoicingSpacing};
use crate::note;
use crate::voice_leading::{self, VoiceLeadingMetric, VoiceLeadingOptions};

/// The lowest acceptable note of the lower voice of each interval, in midi,
/// by the size of the interval in semitones (from a minor 2nd to a major
/// 10th). Unisons, octaves and intervals wider than a 10th have no limit.
///
/// Source: Gary Lindsay, *Jazz Arranging Techniques* (2005), ch. 12, "Low
/// Interval Limits Chart", p. 94. The interval is measured from the root of
/// the chord (or an "imaginary root" below the lowest note, when the root isn't
/// in the bass) to the next note up (p. 93).
#[rustfmt::skip]
pub(crate) const LOW_INTERVAL_LIMITS: &[(i32, i32)] = &[
    (1, 52),  // m2: E3-F3
    (2, 51),  // M2: Eb3-F3
    (3, 48),  // m3: C3-Eb3
    (4, 46),  // M3: Bb2-D3
    (5, 46),  // P4: Bb2-Eb3
    (6, 46),  // A4: Bb2-E3
    (7, 34),  // P5: Bb1-F2
    (8, 43),  // m6: G2-Eb3
    (9, 41),  // M6: F2-D3
    (10, 41), // m7: F2-Eb3
    (11, 41), // M7: F2-E3
    (13, 40), // m9: E2-F3
    (14, 39), // M9: Eb2-F3
    (15, 36), // m10: C2-Eb3
    (16, 34), // M10: Bb1-D3
];

/// Does a voicing (midi numbers, from the bottom) keep its lowest interval
/// above the low interval limit, counted from the root (or the imaginary root
/// below the lowest note)?
pub(crate) fn passes_low_interval_limits(midis: &[i32], root_chroma: i32) -> bool {
    if midis.len() < 2 {
        return true;
    }
    let lowest = midis[0];
    // the root, or the imaginary root below the lowest note
    let is_root = lowest.rem_euclid(12) == root_chroma;
    let root = if is_root {
        lowest
    } else {
        match (lowest - root_chroma).rem_euclid(12) {
            0 => lowest - 12,
            below => lowest - below,
        }
    };
    let upper = if is_root { midis[1] } else { lowest };
    LOW_INTERVAL_LIMITS
        .iter()
        .find(|(size, _)| *size == upper - root)
        .is_none_or(|(_, limit)| root >= *limit)
}

/// The constraints and the context of a placement.
#[derive(Debug, Clone)]
pub(crate) struct PlaceOptions {
    pub range: NoteRange,
    pub ranges: Option<Vec<NoteRange>>,
    pub top: Option<Top>,
    pub bass: VoicingBass,
    pub bass_range: NoteRange,
    /// The pitch class of the chord's bass.
    pub bass_note: Option<String>,
    pub root_chroma: i32,
    pub family: String,
    /// The guide tones of the chord: its 3rd (or 4th) and 7th (or 6th).
    pub guides: Vec<String>,
    pub low_intervals: bool,
    /// The voicing before, if not empty.
    pub previous: Option<Vec<String>>,
    pub metric: VoiceLeadingMetric,
    /// The note to place the voicing against, if not empty.
    pub anchor: Option<String>,
    pub mode: AnchorMode,
    /// A named spacing or the chord steps between neighbour voices.
    pub spacing: Option<VoicingSpacing>,
    /// Check the gaps between neighbour voices.
    pub gaps: bool,
}

impl PlaceOptions {
    /// The lowest and highest midi numbers of the range (or of the ranges of
    /// the voices), if both notes are valid.
    pub(crate) fn bounds(&self) -> Option<(i32, i32)> {
        let (low, high) = match &self.ranges {
            Some(ranges) => (&ranges.first()?.0, &ranges.last()?.1),
            None => (&self.range.0, &self.range.1),
        };
        Some((midi_of(low)?, midi_of(high)?))
    }
}

fn midi_of(note: &str) -> Option<i32> {
    note::midi(note)
}

fn chroma_of(note: &str) -> Option<i32> {
    note::chroma(note)
}

// Every note of a pitch class inside a midi range, spelled as the pitch class
fn notes_in(pc: &str, low: i32, high: i32, degree: &str) -> Vec<Placed> {
    (-1..=9)
        .filter_map(|oct| note::get(format!("{pc}{oct}").as_str()))
        .filter_map(|n| {
            let midi = n.midi?;
            (low..=high).contains(&midi).then(|| Placed {
                name: n.name,
                midi,
                chroma: n.chroma,
                degree: degree.to_string(),
            })
        })
        .collect()
}

/// Every arrangement of the tones (one note per voice, distinct pitches,
/// sorted from the bottom) that passes the constraints.
pub(crate) fn arrangements(
    notes: &[String],
    degrees: &[String],
    options: &PlaceOptions,
) -> Vec<Vec<Placed>> {
    let Some((low, high)) = options.bounds() else {
        return vec![];
    };
    let choices: Vec<Vec<Placed>> = notes
        .iter()
        .zip(degrees)
        .map(|(pc, degree)| notes_in(pc, low, high, degree))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut result: Vec<Vec<Placed>> = vec![];
    let mut chosen: Vec<&Placed> = vec![];
    walk(&choices, options, &mut chosen, &mut seen, &mut result);
    result
}

fn walk<'a>(
    choices: &'a [Vec<Placed>],
    options: &PlaceOptions,
    chosen: &mut Vec<&'a Placed>,
    seen: &mut HashSet<String>,
    result: &mut Vec<Vec<Placed>>,
) {
    let i = chosen.len();
    if i == choices.len() {
        let mut sorted: Vec<Placed> = chosen.iter().map(|p| (*p).clone()).collect();
        sorted.sort_by_key(|p| p.midi);
        let key = sorted
            .iter()
            .map(|p| format!("{}{}", p.midi, p.degree))
            .collect::<Vec<_>>()
            .join(" ");
        if !seen.contains(&key) && fits(&sorted, options) {
            let _ = seen.insert(key);
            result.push(sorted);
        }
        return;
    }
    for p in &choices[i] {
        if chosen.iter().any(|c| c.midi == p.midi) {
            continue;
        }
        chosen.push(p);
        walk(choices, options, chosen, seen, result);
        let _ = chosen.pop();
    }
}

/// Does an arrangement pass the constraints?
pub(crate) fn fits(voicing: &[Placed], options: &PlaceOptions) -> bool {
    let (Some(bottom), Some(top)) = (voicing.first(), voicing.last()) else {
        return false;
    };
    let midis: Vec<i32> = voicing.iter().map(|p| p.midi).collect();
    if let Some(spacing) = &options.spacing
        && !has_spacing(&midis, spacing, Some(options.root_chroma))
    {
        return false;
    }
    // a range for each voice
    if let Some(ranges) = &options.ranges {
        if ranges.len() != voicing.len() {
            return false;
        }
        let ok = ranges.iter().zip(&midis).all(|((lo, hi), &m)| {
            matches!((midi_of(lo), midi_of(hi)), (Some(lo), Some(hi)) if m >= lo && m <= hi)
        });
        if !ok {
            return false;
        }
    }
    // the top note: an exact note or a range
    let top_fits = match &options.top {
        Some(Top::Note(name)) => note::get(name.as_str())
            .is_some_and(|t| t.midi == Some(top.midi) && t.chroma == top.chroma),
        Some(Top::Range((lo, hi))) => {
            !(midi_of(lo).is_some_and(|lo| top.midi < lo)
                || midi_of(hi).is_some_and(|hi| top.midi > hi))
        }
        None => true,
    };
    if !top_fits {
        return false;
    }
    // a voicing that carries its own bass has the chord's bass at the bottom
    // when it's a slash chord
    if options.bass == VoicingBass::None
        && let Some(bass_note) = &options.bass_note
    {
        let bass_chroma = chroma_of(bass_note);
        if bass_chroma != Some(options.root_chroma) && Some(bottom.chroma) != bass_chroma {
            return false;
        }
    }
    // gaps: neighbour voices at most an octave apart, the lowest two at most a
    // major 10th (Gary Lindsay, Jazz Arranging Techniques, ch. 16)
    if options.gaps {
        for (i, w) in midis.windows(2).enumerate() {
            if w[1] - w[0] > if i == 0 { 16 } else { 12 } {
                return false;
            }
        }
    }
    !(options.low_intervals
        && options.bass != VoicingBass::Root
        && !passes_low_interval_limits(&midis, options.root_chroma))
}

/// A voicing with its notes, ready to rank.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    /// The notes, from the bottom, the bass part included.
    pub notes: Vec<String>,
    /// The voices above the bass part.
    pub pitches: Vec<Placed>,
    /// The bass part, if any.
    pub bass: Option<Placed>,
}

/// Add the bass part under each arrangement.
pub(crate) fn with_bass(upper: Vec<Vec<Placed>>, options: &PlaceOptions) -> Vec<Candidate> {
    let bass_note = match &options.bass_note {
        Some(b) if options.bass == VoicingBass::Root => b,
        _ => {
            return upper
                .into_iter()
                .map(|pitches| Candidate {
                    notes: pitches.iter().map(|p| p.name.clone()).collect(),
                    pitches,
                    bass: None,
                })
                .collect();
        }
    };
    let basses = match (
        midi_of(&options.bass_range.0),
        midi_of(&options.bass_range.1),
    ) {
        (Some(low), Some(high)) => notes_in(bass_note, low, high, "bass"),
        _ => vec![],
    };
    // the bass part plays the chord's bass (E of C/E), so the low intervals
    // are counted from it, as from a root
    let Some(bass_chroma) = chroma_of(bass_note) else {
        return vec![];
    };
    upper
        .into_iter()
        .flat_map(|pitches| {
            basses
                .iter()
                .filter(|b| b.midi < pitches[0].midi)
                .filter(|b| {
                    if !options.low_intervals {
                        return true;
                    }
                    let mut midis = vec![b.midi];
                    midis.extend(pitches.iter().map(|p| p.midi));
                    passes_low_interval_limits(&midis, bass_chroma)
                })
                .map(|b| {
                    let mut notes = vec![b.name.clone()];
                    notes.extend(pitches.iter().map(|p| p.name.clone()));
                    Candidate {
                        notes,
                        pitches: pitches.clone(),
                        bass: Some(b.clone()),
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

const EXTENSION_NUMS: [u64; 6] = [2, 4, 6, 9, 11, 13];

fn is_extension(degree: &str) -> bool {
    degree_num(degree).is_some_and(|n| EXTENSION_NUMS.contains(&n))
}

/// The weight of each term of the cost of a voicing. The context (the voice
/// leading from `previous`, or the distance from `anchor`) weighs 1 per
/// semitone.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Weights {
    /// Per semitone from the voicing's centroid to the middle of the range
    pub register: f64,
    /// When the voicing carries its own bass and the chord's bass isn't at the
    /// bottom (not with an anchor)
    pub inversion: f64,
    /// Per chord step beyond close position between neighbour voices
    pub spacing: f64,
    /// Per minor 9th between two notes (except the root under a b9)
    pub minor_ninth: f64,
    /// When the root is played elsewhere and the lowest voice isn't a guide
    /// tone
    pub guide_bottom: f64,
    /// Per tension right below a chord tone more than a whole step away
    pub extension_below: f64,
}

/// The weights of the cost of a voicing.
pub(crate) const WEIGHTS: Weights = Weights {
    register: 0.25,
    inversion: 12.0,
    spacing: 1.0,
    minor_ninth: 3.0,
    guide_bottom: 6.0,
    extension_below: 2.0,
};

/// The terms of the cost of a voicing, before the weights.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct CostTerms {
    pub context: f64,
    pub register: f64,
    pub inversion: f64,
    pub spacing: f64,
    pub minor_ninth: f64,
    pub guide_bottom: f64,
    pub extension_below: f64,
}

/// The unweighted terms of the cost of a candidate.
pub(crate) fn cost_terms(candidate: &Candidate, options: &PlaceOptions) -> CostTerms {
    let pitches = &candidate.pitches;
    let midis: Vec<i32> = pitches.iter().map(|p| p.midi).collect();
    let mut all: Vec<i32> = candidate.bass.iter().map(|b| b.midi).collect();
    all.extend(&midis);
    let mut terms = CostTerms::default();

    if let Some(previous) = &options.previous {
        // voice leading from the previous voicing
        let from: Vec<&str> = previous.iter().map(String::as_str).collect();
        let to: Vec<&str> = candidate.notes.iter().map(String::as_str).collect();
        let metric = VoiceLeadingOptions {
            metric: options.metric,
        };
        terms.context = voice_leading::distance(&from, &to, metric).unwrap_or(0.0);
    } else if let Some(anchor) = &options.anchor {
        let reference = match options.mode {
            AnchorMode::Below | AnchorMode::Duck => midis[midis.len() - 1],
            AnchorMode::Above | AnchorMode::Root => midis[0],
        };
        // an anchor without a pitch makes every context unknown, as tonal's
        // NaN does: the ranking then ignores the cost
        terms.context = midi_of(anchor).map_or(f64::NAN, |a| f64::from((reference - a).abs()));
    } else if let Some((low, high)) = options.bounds() {
        // register: the centroid near the centre of the range
        let centroid = f64::from(midis.iter().sum::<i32>()) / midis.len() as f64;
        terms.register = (centroid - f64::from(low + high) / 2.0).abs();
    }
    // A voicing that carries its own bass is heard from its lowest note: it
    // prefers the chord's bass there (C E A alone sounds like Am/C), with or
    // without a previous voicing. An anchor places the voicing freely.
    if options.anchor.is_none()
        && options.bass == VoicingBass::None
        && let Some(bass_note) = &options.bass_note
        && Some(pitches[0].chroma) != chroma_of(bass_note)
    {
        terms.inversion = 1.0;
    }

    // spacing: chord steps beyond close position between neighbours
    for step in steps_of(&midis) {
        terms.spacing += f64::from(step.saturating_sub(1));
    }
    // minor 9ths between any two notes, except the root under a b9 on a
    // dominant
    let dominant = options.family == "dominant" || options.family == "altered";
    for (i, &low) in all.iter().enumerate() {
        for &high in &all[i + 1..] {
            if high - low != 13 {
                continue;
            }
            let root_under_b9 = dominant && low.rem_euclid(12) == options.root_chroma;
            if !root_under_b9 {
                terms.minor_ninth += 1.0;
            }
        }
    }
    // When the root is played elsewhere, the lowest voice is a guide tone: the
    // 3rd or the 7th (the A and B forms of rootless voicings)
    if options.bass != VoicingBass::None && !options.guides.contains(&pitches[0].degree) {
        terms.guide_bottom = 1.0;
    }
    // an extension right below a chord tone more than a whole step away
    for w in pitches.windows(2) {
        if is_extension(&w[0].degree) && !is_extension(&w[1].degree) && w[1].midi - w[0].midi > 2 {
            terms.extension_below += 1.0;
        }
    }
    terms
}

/// The cost of a candidate: lower is better.
pub(crate) fn cost(candidate: &Candidate, options: &PlaceOptions) -> f64 {
    let terms = cost_terms(candidate, options);
    let w = WEIGHTS;
    // summed in the order of the weights, as tonal does
    let mut sum = 0.0;
    sum += w.register * terms.register;
    sum += w.inversion * terms.inversion;
    sum += w.spacing * terms.spacing;
    sum += w.minor_ninth * terms.minor_ninth;
    sum += w.guide_bottom * terms.guide_bottom;
    sum += w.extension_below * terms.extension_below;
    terms.context + sum
}

/// The hard filter of each anchor mode.
pub(crate) fn passes_anchor(candidate: &Candidate, options: &PlaceOptions) -> bool {
    let Some(anchor) = &options.anchor else {
        return true;
    };
    if options.previous.is_some() {
        return true;
    }
    let Some(anchor) = midi_of(anchor) else {
        return true;
    };
    let midis: Vec<i32> = candidate.pitches.iter().map(|p| p.midi).collect();
    let top = midis[midis.len() - 1];
    let bottom = midis[0];
    match options.mode {
        AnchorMode::Below => top <= anchor,
        AnchorMode::Duck => top < anchor && !midis.contains(&anchor),
        AnchorMode::Above => bottom >= anchor,
        AnchorMode::Root => bottom >= anchor && candidate.pitches[0].chroma == options.root_chroma,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_interval_limits_from_the_root() {
        // a major 3rd from C2 is below Bb2
        assert!(!passes_low_interval_limits(&[36, 40], 0));
        assert!(passes_low_interval_limits(&[46, 50], 10));
        // a 5th goes down to Bb1, an octave has no limit
        assert!(passes_low_interval_limits(&[34, 41], 10));
        assert!(passes_low_interval_limits(&[24, 36], 0));
        // without the root at the bottom, from the imaginary root below: E2
        // over C2 is a major 3rd
        assert!(!passes_low_interval_limits(&[40, 43], 0));
        assert!(passes_low_interval_limits(&[52, 55], 0));
        assert!(passes_low_interval_limits(&[40], 0));
    }
}
