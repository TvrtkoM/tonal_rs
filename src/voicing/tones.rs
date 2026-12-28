//! The tones of a voicing: which chord degrees the voices play, with their
//! doublings, before they are placed in a range.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::templates::degree_num;
use super::{Extensions, VoicingBass};
use crate::chord::{self, Chord};
use crate::chord_type::ChordFamily;
use crate::note;

/// The tensions a voicing can add to a chord, by their role.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tensions {
    /// Tensions that replace the root (alternatives).
    pub root: &'static [&'static str],
    /// Tensions that replace the 5th (alternatives).
    pub fifth: &'static [&'static str],
    /// Tensions added only when there are voices left, in this order.
    pub extras: &'static [&'static str],
}

impl Tensions {
    const NONE: Tensions = Tensions {
        root: &[],
        fifth: &[],
        extras: &[],
    };

    fn all(&self) -> impl Iterator<Item = &'static str> {
        self.root
            .iter()
            .chain(self.fifth)
            .chain(self.extras)
            .copied()
    }
}

/// The tensions `Extensions::Available` adds, by chord family. A tension that
/// replaces the root or the 5th takes its place among the most important
/// tones; the extras are used only when there are voices left.
///
/// Sources:
///
/// - John Novello, *The Contemporary Keyboardist* (1986), "tension
///   substitutions": on maj7 the 9 for the root; on m7 the 9 for the root; on
///   dominants the 9, b9 or #9 for the root and the 13, b13 or #11 for the 5th.
/// - Mark Levine, *The Jazz Piano Book* (1989), ch. 7, and Rawlins & Bahha,
///   *Jazzology* (2005), pp. 67-69: rootless voicings 3-5-7-9 on maj7 and m7
///   and 3-13-7-9 on dominants ("the 5th is often replaced by the 13th").
/// - Phil DeGreg, *Jazz Keyboard Harmony* (1994), chs. 4-6: the root stays in
///   m7b5 and dim7 rootless voicings (3-b5-7-R, 3-5-7-R); dim7 tensions are a
///   whole step above each chord tone.
/// - Bill Dobbins, *The Contemporary Jazz Pianist*, vol. 1, pp. 8-17: the
///   tensions of each quality, and the 11th as the common tension of m7b5.
#[rustfmt::skip]
pub(crate) const AVAILABLE: &[(&str, Tensions)] = &[
    ("major", Tensions { root: &["9"], fifth: &[], extras: &["13"] }),
    ("minor", Tensions { root: &["9"], fifth: &[], extras: &["11"] }),
    ("dominant", Tensions { root: &["9"], fifth: &["13"], extras: &[] }),
    ("altered", Tensions { root: &["b9", "#9"], fifth: &["b13", "#5"], extras: &["#11"] }),
    ("suspended", Tensions { root: &["9"], fifth: &["13"], extras: &[] }),
    ("half-diminished", Tensions { root: &[], fifth: &[], extras: &["11", "9"] }),
    ("diminished", Tensions { root: &[], fifth: &[], extras: &["7", "11", "b13", "9"] }),
];

// The families whose root stays in a rootless voicing
const KEEP_ROOT: [&str; 2] = ["half-diminished", "diminished"];
const ALTERED: [&str; 6] = ["b9", "#9", "#5", "b13", "#11", "b5"];

/// The tones of a chord for a voicing, as degree names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VoicingTones {
    /// The chord degrees of each voice (with doublings), most important first.
    pub degrees: Vec<String>,
    /// The note name (pitch class) of each degree.
    pub notes: Vec<String>,
}

/// What [`choose_tones`] needs to know.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ToneOptions<'a> {
    pub voices: Option<usize>,
    pub extensions: Option<&'a Extensions>,
    pub bass: VoicingBass,
    pub degrees: Option<&'a [String]>,
    /// A melody note on top: its pitch class is always in the voicing.
    pub lead: Option<&'a str>,
}

/// The chord, its degrees, its bass degree and its family.
#[derive(Debug, Clone)]
pub(crate) struct ChordInfo {
    pub chord: Chord,
    /// The chord's degrees ([`chord::formula`]).
    pub degrees: Vec<String>,
    /// The degree of the chord's bass: `"1"` without a slash bass, `""` when
    /// it has none.
    pub bass_degree: String,
    /// tonal's name of the chord family, or `"altered"` for a dominant with
    /// an altered 5th or tension.
    pub family: String,
}

/// The chord's bass degree, its tones and family, or `None` for an invalid
/// chord or a chord without tonic.
pub(crate) fn chord_info(symbol: &str) -> Option<ChordInfo> {
    let chord = chord::get(symbol)?;
    if chord.tonic.is_empty() {
        return None;
    }
    let degrees = chord::formula(symbol);
    let bass_degree = if chord.bass.is_empty() {
        "1".to_string()
    } else {
        chord::degree_of(symbol, chord.bass.as_str())
    };
    let altered = degrees.iter().any(|d| ALTERED.contains(&d.as_str()));
    let family = match chord.family() {
        Some(ChordFamily::Dominant) if altered => "altered".to_string(),
        Some(family) => family.to_string(),
        None => String::new(),
    };
    Some(ChordInfo {
        chord,
        degrees,
        bass_degree,
        family,
    })
}

/// Do two degrees end with the same number?
fn same_num(a: &str, b: &str) -> bool {
    matches!((degree_num(a), degree_num(b)), (Some(x), Some(y)) if x == y)
}

/// The note of each degree of a chord, parsed once.
struct NoteFor<'a> {
    symbol: &'a str,
    cache: RefCell<HashMap<String, String>>,
}

impl NoteFor<'_> {
    fn get(&self, degree: &str) -> String {
        if let Some(found) = self.cache.borrow().get(degree) {
            return found.clone();
        }
        let found = chord::note_of(self.symbol, degree);
        let _ = self
            .cache
            .borrow_mut()
            .insert(degree.to_string(), found.clone());
        found
    }

    fn has(&self, degree: &str) -> bool {
        !self.get(degree).is_empty()
    }
}

/// Choose the tones of each voice of a chord: one or more lists of degrees
/// (the ties of the rule give several), with their notes.
///
/// The rule: the bass degree first when the voicing carries its own bass;
/// then the guide tones (3rd and 7th); the 5th when it's altered; the
/// extensions written in the symbol ([`chord::degrees_by_importance`]); the
/// root slot (the root, or the tension that replaces it); the 5th slot (the
/// 5th, or the tension that replaces it); the extra tensions; and the bass
/// degree again when a bass part plays it, as a doubling.
///
/// The 3rd and 7th tie when only one fits, and so do the root slot and the
/// 5th slot: every tied option is returned, and the voice leading chooses.
pub(crate) fn choose_tones(symbol: &str, options: ToneOptions<'_>) -> Vec<VoicingTones> {
    let Some(info) = chord_info(symbol) else {
        return vec![];
    };
    let ChordInfo {
        degrees,
        bass_degree,
        family,
        ..
    } = &info;
    let bass = options.bass;
    let note_for = NoteFor {
        symbol,
        cache: RefCell::new(HashMap::new()),
    };

    // explicit degrees: a plain number is the chord's own degree with that
    // number ("3" is the b3 of a minor chord), as in Phil DeGreg's *Jazz
    // Keyboard Harmony*; otherwise the degree counted from the major scale of
    // the root
    if let Some(explicit) = options.degrees {
        let own = |d: &String| -> String {
            if !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) {
                let num: Option<u64> = d.parse().ok();
                degrees
                    .iter()
                    .find(|c| num.is_some() && degree_num(c) == num)
                    .unwrap_or(d)
                    .clone()
            } else if d == "R" {
                "1".to_string()
            } else {
                d.clone()
            }
        };
        let list: Vec<String> = explicit
            .iter()
            .map(own)
            .filter(|d| note_for.has(d))
            .collect();
        if list.is_empty() {
            return vec![];
        }
        let voices = options.voices.unwrap_or(list.len());
        return with_doublings(&list, voices, &[], &note_for, None);
    }

    let find = |nums: &[u64]| -> Option<String> {
        nums.iter()
            .find_map(|n| degrees.iter().find(|d| degree_num(d) == Some(*n)))
            .cloned()
    };
    let third = find(&[3, 4, 2, 11]);
    let seventh = find(&[7, 6]);
    let fifth = find(&[5]);
    let required: Vec<String> = chord::degrees_by_importance(symbol)
        .into_iter()
        .filter(|d| {
            third.as_ref() != Some(d)
                && seventh.as_ref() != Some(d)
                && fifth.as_ref() != Some(d)
                && d != "1"
                && d != bass_degree
        })
        .collect();

    // the tensions allowed, by role
    let table = AVAILABLE
        .iter()
        .find(|(name, _)| name == family)
        .map_or(Tensions::NONE, |(_, t)| *t);
    let available = matches!(options.extensions, Some(Extensions::Available));
    let asked: &[String] = match options.extensions {
        Some(Extensions::Degrees(list)) => list,
        _ => &[],
    };
    let allowed = |d: &str| available || asked.iter().any(|a| a == d);
    let conflicts =
        |d: &str| family != "diminished" && degrees.iter().any(|c| c != d && same_num(c, d));
    let pick = |list: &[&str]| -> Vec<String> {
        list.iter()
            .filter(|d| allowed(d) && !conflicts(d) && note_for.has(d))
            .map(|d| (*d).to_string())
            .collect()
    };
    let explicit_extras: Vec<String> = if available {
        vec![]
    } else {
        asked
            .iter()
            .filter(|d| !table.all().any(|t| t == d.as_str()) && !conflicts(d) && note_for.has(d))
            .cloned()
            .collect()
    };

    // Who plays the bass degree: the bass part (root, external) or this voicing
    let bass_elsewhere = bass != VoicingBass::None;
    let keep_root = KEEP_ROOT.contains(&family.as_str());

    let mut slots: Vec<Vec<String>> = vec![];
    if !bass_elsewhere {
        slots.push(vec![bass_degree.clone()]);
    }
    if bass_degree != "1" {
        // the root, if the bass doesn't play it
        slots.push(vec!["1".to_string()]);
    }
    let guides: Vec<String> = [&third, &seventh]
        .into_iter()
        .flatten()
        .filter(|d| !d.is_empty() && !(bass_elsewhere && *d == bass_degree))
        .cloned()
        .collect();
    for g in &guides {
        slots.push(vec![g.clone()]);
    }
    if let Some(f) = fifth.as_ref().filter(|f| *f != "5") {
        slots.push(vec![f.clone()]);
    }
    for d in &required {
        slots.push(vec![d.clone()]);
    }

    let root_slot_index = slots.len();
    let root_tensions = pick(table.root);
    if bass_elsewhere && bass_degree == "1" {
        if !root_tensions.is_empty() {
            slots.push(root_tensions);
        } else if keep_root && bass == VoicingBass::External {
            slots.push(vec!["1".to_string()]);
        } else {
            slots.push(vec![]);
        }
    } else {
        // the root is played by this voicing: a root tension is a colour that
        // competes with the 5th (R-3 | 7-9 against R-7 | 3-5)
        slots.push(if bass_elsewhere {
            vec![]
        } else {
            root_tensions
        });
    }
    let fifth_tensions = pick(table.fifth);
    let natural_fifth: Vec<String> =
        if fifth.as_deref() == Some("5") && !(bass_elsewhere && bass_degree == "5") {
            vec!["5".to_string()]
        } else {
            vec![]
        };
    slots.push(if fifth_tensions.is_empty() {
        natural_fifth.clone()
    } else {
        fifth_tensions.clone()
    });
    for d in pick(table.extras) {
        slots.push(vec![d]);
    }
    for d in explicit_extras {
        slots.push(vec![d]);
    }
    if !fifth_tensions.is_empty() && !natural_fifth.is_empty() {
        slots.push(natural_fifth);
    }
    if bass == VoicingBass::Root {
        slots.push(vec![bass_degree.clone()]);
    }

    // the lead (a melody note) is always in the voicing
    let lead = options
        .lead
        .map(|l| chord::degree_of(symbol, l))
        .filter(|l| !l.is_empty());

    // Walk the slots, branching on alternatives and ties
    let voices = options
        .voices
        .unwrap_or_else(|| default_voices(degrees, bass, bass_degree));
    let mut results: Vec<Vec<String>> = vec![];
    walk(&slots, voices, 0, vec![], &mut results);

    // ties: one guide instead of the other; the 5th slot instead of the root
    // slot
    let mut ties: Vec<Vec<String>> = vec![];
    let root_slot = &slots[root_slot_index];
    let fifth_slot = &slots[root_slot_index + 1];
    for r in &results {
        let used: Vec<&String> = guides.iter().filter(|x| r.contains(x)).collect();
        if guides.len() == 2 && used.len() == 1 {
            let other = guides.iter().find(|x| *x != used[0]).unwrap_or(used[0]);
            ties.push(replace(r, used[0], other));
        }
        let used_root = r.iter().find(|x| root_slot.contains(x));
        let uses_fifth = r.iter().any(|x| fifth_slot.contains(x));
        if let Some(used_root) = used_root
            && !uses_fifth
            && r.last() == Some(used_root)
        {
            for f in fifth_slot {
                ties.push(replace(r, used_root, f));
            }
        }
    }

    results.extend(ties);
    let sets: Vec<Vec<String>> = unique(results)
        .into_iter()
        .map(|set| match &lead {
            Some(lead) if !set.contains(lead) => {
                let mut set: Vec<String> = set.into_iter().take(voices.saturating_sub(1)).collect();
                set.push(lead.clone());
                set
            }
            _ => set,
        })
        .collect();
    // more voices than tones: the lead once, then the root or the 5th
    let mut doubling: Vec<String> = vec![];
    if bass != VoicingBass::External {
        doubling.push("1".to_string());
    }
    if let Some(f) = &fifth {
        doubling.push(f.clone());
    }
    unique(sets)
        .iter()
        .flat_map(|set| with_doublings(set, voices, &doubling, &note_for, lead.as_deref()))
        .collect()
}

fn walk(
    slots: &[Vec<String>],
    voices: usize,
    i: usize,
    chosen: Vec<String>,
    results: &mut Vec<Vec<String>>,
) {
    if chosen.len() == voices || i >= slots.len() {
        results.push(chosen);
        return;
    }
    let slot: Vec<&String> = slots[i].iter().filter(|d| !chosen.contains(d)).collect();
    if slot.is_empty() {
        return walk(slots, voices, i + 1, chosen, results);
    }
    for d in slot {
        let mut next = chosen.clone();
        next.push(d.clone());
        walk(slots, voices, i + 1, next, results);
    }
}

fn replace(list: &[String], from: &str, to: &str) -> Vec<String> {
    list.iter()
        .map(|x| if x == from { to } else { x.as_str() }.to_string())
        .collect()
}

// The number of voices when not given: the chord's tones not played by a bass
// part
fn default_voices(degrees: &[String], bass: VoicingBass, bass_degree: &str) -> usize {
    let all = if degrees.iter().any(|d| d == bass_degree) {
        degrees.len()
    } else {
        degrees.len() + 1
    };
    if bass == VoicingBass::None {
        all
    } else {
        all.saturating_sub(1)
    }
}

// Fill the voices left by doubling: the lead (a melody note on top) once,
// then any mix of the given degrees (the root and the 5th), every mix being a
// candidate. The 3rd and the 7th are never doubled this way.
fn with_doublings(
    set: &[String],
    voices: usize,
    doubling: &[String],
    note_for: &NoteFor<'_>,
    lead: Option<&str>,
) -> Vec<VoicingTones> {
    let mut base = set.to_vec();
    if let Some(lead) = lead
        && base.len() < voices
    {
        base.push(lead.to_string());
    }
    let to_tones = |degrees: Vec<String>| VoicingTones {
        notes: degrees
            .iter()
            .map(|d| {
                note::get(note_for.get(d).as_str())
                    .map(|n| n.pc)
                    .unwrap_or_default()
            })
            .collect(),
        degrees,
    };
    if voices <= base.len() {
        return vec![to_tones(base)];
    }
    let extra = voices - base.len();
    let options: Vec<&String> = doubling.iter().filter(|d| note_for.has(d)).collect();
    if options.is_empty() {
        return vec![];
    }
    // every multiset of `extra` degrees from the options
    let mut mixes: Vec<Vec<String>> = vec![];
    fn add(
        options: &[&String],
        extra: usize,
        start: usize,
        chosen: Vec<String>,
        mixes: &mut Vec<Vec<String>>,
    ) {
        if chosen.len() == extra {
            mixes.push(chosen);
            return;
        }
        for i in start..options.len() {
            let mut next = chosen.clone();
            next.push(options[i].clone());
            add(options, extra, i, next, mixes);
        }
    }
    add(&options, extra, 0, vec![], &mut mixes);
    mixes
        .into_iter()
        .map(|mix| {
            let mut degrees = base.clone();
            degrees.extend(mix);
            to_tones(degrees)
        })
        .collect()
}

// The sets without repeats, ignoring the order of their degrees
fn unique(sets: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut seen: HashSet<String> = HashSet::new();
    sets.into_iter()
        .filter(|s| {
            let mut key = s.clone();
            key.sort();
            seen.insert(key.join(" "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tension_a_family_adds_is_a_chord_tension() {
        let chords = [
            ("major", "Cmaj7"),
            ("minor", "Cm7"),
            ("dominant", "C7"),
            ("altered", "C7b9"),
            ("suspended", "C7sus4"),
            ("half-diminished", "Cm7b5"),
            ("diminished", "Cdim7"),
        ];
        let pc = |symbol: &str, degree: &str| note::chroma(chord::note_of(symbol, degree).as_str());
        for (family, table) in AVAILABLE {
            let (_, symbol) = chords.iter().find(|(f, _)| f == family).unwrap();
            assert_eq!(chord_info(symbol).unwrap().family, *family);
            let allowed: Vec<Option<i32>> = chord::tensions(*symbol)
                .iter()
                .chain(&chord::formula(*symbol))
                .map(|d| pc(symbol, d))
                .collect();
            for degree in table.all() {
                assert!(allowed.contains(&pc(symbol, degree)), "{family} {degree}");
            }
        }
    }

    #[test]
    fn chord_info_reads_the_bass_degree_and_family() {
        let info = chord_info("C7/E").unwrap();
        assert_eq!(info.bass_degree, "3");
        assert_eq!(info.family, "dominant");
        assert_eq!(chord_info("Dm7").unwrap().bass_degree, "1");
        assert!(chord_info("maj7").is_none());
        assert!(chord_info("xx").is_none());
    }
}
