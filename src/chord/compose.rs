//! Chord types written as a listed type followed by alteration tokens.
//!
//! [`compose_chord_type`] reads symbols that aren't in the chord type
//! dictionary, such as `7b9#11`, `m7b5b9`, `7(b9,#9)`, `7(no3)`,
//! `dim(maj7)`, `maj7sus4` or `7sus2`.

use std::collections::HashSet;

use crate::chord_type::{ChordType, all as chord_types, get as get_chord_type, get_quality};
use crate::interval::semitones;
use crate::pcset;
use crate::regexes::{CHORD_TOKEN, DIMINISHED_EXTENSION};

const SEVENTHS: &[&str] = &["7m", "7M", "7d"];

// The tones a token can name, and the interval each one adds
#[rustfmt::skip]
const TONES: &[(&str, &str)] = &[
    ("2", "9M"), ("4", "4P"), ("6", "6M"), ("b6", "6m"),
    ("9", "9M"), ("b9", "9m"), ("#9", "9A"), ("+9", "9A"),
    ("11", "11P"), ("#11", "11A"), ("+11", "11A"), ("#4", "11A"), ("+4", "11A"),
    ("13", "13M"), ("b13", "13m"),
    ("b5", "5d"), ("#5", "5A"), ("+5", "5A"),
];
const FIFTHS: &[&str] = &["5d", "5A"];
// Natural tones that can be written without "add" only inside parentheses
const BARE: &[&str] = &["6", "9", "11", "13"];
const MAJOR_SEVENTH: &[&str] = &["maj7", "Maj7", "ma7", "M7", "Δ7", "^7"];

// The intervals a diminished ninth or eleventh adds to the diminished seventh.
// A diminished thirteenth would double the diminished seventh, so it isn't one.
fn extension(num: &str) -> &'static [&'static str] {
    if num == "9" { &["9M"] } else { &["9M", "11P"] }
}

// A change applied to the intervals of a base chord type
#[derive(Debug, Clone, Copy)]
enum Change {
    // remove these intervals
    Without(&'static [&'static str]),
    // replace the third (major or minor) with a 2nd or a 4th
    Suspend(&'static str),
    // replace a minor or diminished seventh with a major one
    MajorSeventh { in_parens: bool },
    // add an interval, unless it is there already
    With(&'static str),
    // replace the natural tone with an altered one: b9 replaces 9
    Altered(&'static str),
}

impl Change {
    // The changed intervals, or `None` if the change can't apply to them
    fn apply(self, ivls: Vec<String>) -> Option<Vec<String>> {
        Some(match self {
            Change::Without(remove) => without(ivls, remove),
            Change::Suspend(sus) => {
                let mut ivls = without(ivls, &["3m", "3M"]);
                ivls.push(sus.to_string());
                ivls
            }
            Change::MajorSeventh { in_parens } => {
                // Written bare after a chord with a seventh ("7maj7", or
                // "4maj7", an octave inside a chord name) it's not a chord
                if !in_parens && ivls.iter().any(|i| SEVENTHS.contains(&i.as_str())) {
                    return None;
                }
                let mut ivls = without(ivls, &["7m", "7d"]);
                ivls.push("7M".to_string());
                ivls
            }
            Change::With(ivl) => with_interval(ivls, ivl),
            Change::Altered(ivl) => {
                let num = &ivl[..ivl.len() - 1];
                let quality = if ["4", "5", "11"].contains(&num) {
                    "P"
                } else {
                    "M"
                };
                let natural = format!("{num}{quality}");
                let ivls: Vec<String> = ivls.into_iter().filter(|i| *i != natural).collect();
                with_interval(ivls, ivl)
            }
        })
    }
}

fn without(ivls: Vec<String>, remove: &[&str]) -> Vec<String> {
    ivls.into_iter()
        .filter(|i| !remove.contains(&i.as_str()))
        .collect()
}

fn with_interval(mut ivls: Vec<String>, ivl: &str) -> Vec<String> {
    if !ivls.iter().any(|i| i == ivl) {
        ivls.push(ivl.to_string());
    }
    ivls
}

/// The chord type of a symbol that isn't in the dictionary, written as a
/// listed type followed by alteration tokens: `7b9#11`, `m7b5b9`,
/// `7(b9,#9)`, `7(no3)`, `dim(maj7)`, `maj7sus4`, `7sus2`.
///
/// A diminished chord with a ninth or an eleventh has the diminished seventh:
/// `dim9` (or `o9`, `°9`) is `dim7(9)` and `dim11` is `dim7(9,11)`, and more
/// tokens can follow (`o9b13`).
///
/// Returns `None` when the symbol can't be read that way, or when a token
/// would double an interval (`maj7maj7`, `sus4sus4`). When the resulting
/// intervals are a listed type, it returns that type; otherwise the type has
/// an empty name and no aliases.
pub(crate) fn compose_chord_type(symbol: &str) -> Option<ChordType> {
    if let Some(dim) = DIMINISHED_EXTENSION.captures(symbol) {
        let len = dim[0].len();
        if !symbol[len..].starts_with(|c: char| c.is_ascii_digit()) {
            let rest = &symbol[len..];
            let changes = if rest.is_empty() {
                vec![]
            } else {
                parse_changes(rest)?
            };
            let mut base: Vec<String> = get_chord_type("dim7")?.intervals.clone();
            base.extend(extension(&dim[2]).iter().map(|s| s.to_string()));
            return compose(base, &changes);
        }
    }
    // Prefer the longest base: "m7b5b9" is "m7b5" plus "b9"
    let cuts = symbol.char_indices().map(|(i, _)| i).rev();
    for cut in cuts {
        let rest = &symbol[cut..];
        // A symbol without base is a major triad, as in "C(add9)" or "C(no3)"
        if cut == 0 && !(rest.starts_with('(') || rest.starts_with("add") || rest.starts_with("no"))
        {
            continue;
        }
        let Some(base) = get_chord_type(&symbol[..cut]) else {
            continue;
        };
        let composed = parse_changes(rest).and_then(|c| compose(base.intervals.clone(), &c));
        if composed.is_some() {
            return composed;
        }
    }
    None
}

// Apply the changes to the intervals, or `None` if one can't apply or the
// result doubles an interval
fn compose(base: Vec<String>, changes: &[Change]) -> Option<ChordType> {
    let mut intervals = base;
    for change in changes {
        intervals = change.apply(intervals)?;
    }
    let unique: HashSet<&String> = intervals.iter().collect();
    if unique.len() != intervals.len() {
        return None;
    }
    intervals.sort_by_key(|ivl| semitones(ivl).unwrap_or(0));
    Some(chord_type_of(intervals))
}

// Parse the tokens after the base, bare or in parentheses separated by commas
// or spaces. Returns `None` if any part isn't a token.
fn parse_changes(src: &str) -> Option<Vec<Change>> {
    let mut changes = vec![];
    let mut rest = src;
    let mut in_parens = false;
    while !rest.is_empty() {
        let opening = rest.trim_start();
        if in_parens && rest.starts_with(|c: char| c == ',' || c.is_whitespace()) {
            let first = rest.chars().next().map_or(0, char::len_utf8);
            rest = &rest[first..];
        } else if !in_parens && opening.starts_with('(') {
            rest = &opening[1..];
            in_parens = true;
            if rest.starts_with(')') {
                return None;
            }
        } else if in_parens && rest.starts_with(')') {
            rest = &rest[1..];
            in_parens = false;
        } else {
            let m = CHORD_TOKEN.captures(rest)?;
            let add = m.get(1).is_some();
            changes.push(change_of(add, &m[2], in_parens)?);
            rest = &rest[m[0].len()..];
        }
    }
    if in_parens || changes.is_empty() {
        None
    } else {
        Some(changes)
    }
}

fn change_of(add: bool, token: &str, in_parens: bool) -> Option<Change> {
    if token == "no3" {
        return Some(Change::Without(&["3m", "3M"]));
    }
    if token == "no5" {
        return Some(Change::Without(&["5P", "5d", "5A"]));
    }
    if token.starts_with("sus") {
        let sus = if token == "sus2" { "2M" } else { "4P" };
        return if add {
            None
        } else {
            Some(Change::Suspend(sus))
        };
    }
    // A major seventh replaces a minor or diminished one only in parentheses,
    // as in "m9(^7)"
    if MAJOR_SEVENTH.contains(&token) {
        return if add {
            None
        } else {
            Some(Change::MajorSeventh { in_parens })
        };
    }
    let &(_, interval) = TONES.iter().find(|(t, _)| *t == token)?;
    let natural = token.starts_with(|c: char| c.is_ascii_digit());
    let rejected = if add {
        FIFTHS.contains(&interval)
    } else {
        natural && !BARE.contains(&token)
    };
    if rejected || (!add && natural && !in_parens) {
        return None;
    }
    Some(if natural {
        Change::With(interval)
    } else {
        Change::Altered(interval)
    })
}

// The listed type with these intervals (in any order), or a new type without
// name or aliases
fn chord_type_of(intervals: Vec<String>) -> ChordType {
    let same = |other: &[String]| {
        other.len() == intervals.len() && other.iter().all(|i| intervals.contains(i))
    };
    if let Some(listed) = chord_types().iter().find(|t| same(&t.intervals)) {
        return listed.clone();
    }
    let refs: Vec<&str> = intervals.iter().map(String::as_str).collect();
    let pcs = pcset::get(&refs[..]);
    ChordType {
        name: String::new(),
        quality: get_quality(&refs),
        set_num: pcs.as_ref().map_or(0, |p| p.set_num),
        chroma: pcs.as_ref().map_or(String::new(), |p| p.chroma.clone()),
        normalized: pcs.map_or(String::new(), |p| p.normalized),
        intervals,
        aliases: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ivls(symbol: &str) -> Option<String> {
        compose_chord_type(symbol).map(|t| t.intervals.join(" "))
    }

    #[test]
    fn test_base_plus_tokens() {
        assert_eq!(ivls("m7b5b9").as_deref(), Some("1P 3m 5d 7m 9m"));
        assert_eq!(ivls("7(b9,#9)").as_deref(), Some("1P 3M 5P 7m 9m 9A"));
        assert_eq!(ivls("7(no3)").as_deref(), Some("1P 5P 7m"));
        assert_eq!(ivls("dim(maj7)").as_deref(), Some("1P 3m 5d 7M"));
        assert_eq!(ivls("(add9)").as_deref(), Some("1P 3M 5P 9M"));
        assert_eq!(ivls("7sus2").as_deref(), Some("1P 2M 5P 7m"));
    }

    #[test]
    fn test_diminished_extensions() {
        assert_eq!(ivls("o9").as_deref(), Some("1P 3m 5d 7d 9M"));
        assert_eq!(ivls("dim11").as_deref(), Some("1P 3m 5d 7d 9M 11P"));
        assert_eq!(ivls("o9b13").as_deref(), Some("1P 3m 5d 7d 9M 13m"));
        assert_eq!(ivls("o91"), None);
        assert_eq!(ivls("o13"), None);
        assert_eq!(ivls("o9(foo)"), None);
    }

    #[test]
    fn test_rejected() {
        for symbol in [
            "maj7maj7", "sus4sus4", "7maj7", "7()", "7(b9", "7b9)", "79", "7(b11)",
        ] {
            assert_eq!(ivls(symbol), None, "{symbol}");
        }
    }

    #[test]
    fn test_listed_result_is_the_listed_type() {
        let t = compose_chord_type("m(maj7)").unwrap();
        assert_eq!(&t, get_chord_type("mMaj7").unwrap());
        let t = compose_chord_type("m7b5b9").unwrap();
        assert_eq!(t.name, "");
        assert!(t.aliases.is_empty());
        assert_eq!(t.set_num, 3362);
        assert_eq!(t.chroma, "110100100010");
        assert_eq!(t.normalized, "100010110100");
    }
}
