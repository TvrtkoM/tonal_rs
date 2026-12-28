//! The catalogue of voicing templates, and how a template form is resolved for
//! a chord and placed in a range of notes.
//!
//! A template is a set of forms by chord family. A form is a list of chord
//! degrees from the bottom, with `|` between the hands. A plain number is the
//! chord's own degree with that number (`3` is the b3 of a minor chord, `7`
//! the 6th of a sixth chord); `R` is the root.
//!
//! Every template is in two or more independent jazz piano books:
//!
//! - `shell`: root and 3rd or 7th, or root, 3rd and 7th. Phil DeGreg, *Jazz
//!   Keyboard Harmony* (1994), ch. 1; Rawlins & Bahha, *Jazzology* (2005),
//!   p. 67; Tim Richards, *Exploring Jazz Piano*, vol. 1, p. 153; Jeremy
//!   Siskind, *Playing Solo Jazz Piano*.
//! - `guide-tones`: the root, then the 3rd and 7th in the right hand. Mark
//!   Levine, *The Jazz Piano Book* (1989), ch. 3; DeGreg, ch. 2; *Jazzology*,
//!   ch. 4.
//! - `rootless`: three or four notes with the 3rd or the 7th at the bottom
//!   (the "A" and "B" forms). Levine, ch. 7; DeGreg, chs. 4 and 6;
//!   *Jazzology*, pp. 67-69; Dan Haerle, *Jazz Piano Voicing Skills*, skills
//!   40-45; Richards, vol. 2, ch. 7.
//! - `rootless-spread`: the same, two notes in each hand. Jeremy Siskind, *Jazz
//!   Band Pianist*, ch. 10; DeGreg, ch. 7 (open position); Richards, vol. 2,
//!   fig. 9.16.
//! - `so-what`: three 4ths and a major 3rd. Levine, ch. 12; Haerle, skills
//!   48-49; DeGreg, ch. 9; *Jazzology*, ch. 6; Richards, vol. 2, fig. 6.47.
//! - `fourths`: voicings in 4ths. Levine, ch. 13; Frank Mantooth, *Voicings for
//!   Jazz Keyboard*, ch. 2; DeGreg, ch. 8; *Jazzology*, ch. 6; Richards, vol.
//!   2, ch. 6.
//! - `upper-structure` (and `upper-structure-II`, `-bIII`, `-bV`, `-bVI`,
//!   `-VI`): a major triad over the root, 3rd and 7th of a dominant. Levine,
//!   ch. 14; Haerle, skills 109-113; DeGreg, p. 216; Mantooth, ch. 6;
//!   Richards, vol. 2, chs. 8-10.
//! - `triad-over-root`: a triad over the root. Mark Harrison, *The Pop Piano
//!   Book*, ch. 5, and *R&B Keyboard*, ch. 3; DeGreg, pp. 217-219; Siskind,
//!   *Jazz Band Pianist*, ch. 15.

use std::sync::LazyLock;

use crate::{chord, note};

/// A template: its name and its forms by chord family (`"*"` for any family).
type Template = (&'static str, Vec<(&'static str, Vec<String>)>);

fn forms(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

/// A dominant template: a left hand under a triad in its three positions (any
/// inversion of the triad works: Levine, ch. 14).
fn dominant(left: &str, triad: &str) -> Vec<(&'static str, Vec<String>)> {
    let t: Vec<&str> = triad.split('-').collect();
    let list: Vec<String> = (0..3)
        .map(|r| {
            let rotated: Vec<&str> = t[r..].iter().chain(&t[..r]).copied().collect();
            format!("{left} | {}", rotated.join("-"))
        })
        .collect();
    dominant_forms(list)
}

fn dominant_forms(list: Vec<String>) -> Vec<(&'static str, Vec<String>)> {
    vec![("dominant", list.clone()), ("altered", list)]
}

static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(|| {
    let upper_structure: Vec<Template> = vec![
        ("upper-structure-II", dominant("R-3-7", "9-#11-13")),
        ("upper-structure-bIII", dominant("R-3", "#9-5-7")),
        ("upper-structure-bV", dominant("R-3", "b5-7-b9")),
        ("upper-structure-bVI", dominant("R-3-7", "b13-R-#9")),
        ("upper-structure-VI", dominant("R-7", "13-b9-3")),
    ];
    let all_dominants = upper_structure
        .iter()
        .flat_map(|(_, entry)| entry[0].1.clone())
        .collect();
    let mut templates: Vec<Template> = vec![
        (
            "shell",
            vec![("*", forms(&["R-3", "R-7", "R-3-7", "R-7-3"]))],
        ),
        ("guide-tones", vec![("*", forms(&["R | 3-7", "R | 7-3"]))]),
        (
            "rootless",
            vec![
                ("major", forms(&["3-7-9", "7-3-5", "3-5-7-9", "7-9-3-5"])),
                ("minor", forms(&["3-7-9", "7-3-5", "3-5-7-9", "7-9-3-5"])),
                (
                    "dominant",
                    forms(&["3-7-9", "7-3-13", "3-13-7-9", "7-9-3-13"]),
                ),
                (
                    "altered",
                    forms(&["3-7-b9", "7-3-#5", "3-#5-7-b9", "7-b9-3-#5"]),
                ),
                ("suspended", forms(&["7-9-11-13", "11-13-7-9"])),
                (
                    "half-diminished",
                    forms(&["3-7-R", "7-3-5", "3-5-7-R", "7-R-3-5"]),
                ),
                (
                    "diminished",
                    forms(&["3-7-R", "7-3-5", "3-5-7-R", "7-R-3-5"]),
                ),
            ],
        ),
        (
            "rootless-spread",
            vec![
                ("major", forms(&["3-7 | 9-5", "7-3 | 5-9"])),
                ("minor", forms(&["3-7 | 9-5", "7-3 | 5-9"])),
                ("dominant", forms(&["3-7 | 9-13", "7-3 | 13-9"])),
            ],
        ),
        (
            "so-what",
            vec![
                ("minor", forms(&["R-11-7 | 3-5"])),
                ("major", forms(&["3-13-9 | 5-7", "13-9-5 | R-3"])),
                ("suspended", forms(&["5-R-11 | 7-9"])),
            ],
        ),
        (
            "fourths",
            vec![
                (
                    "major",
                    forms(&["3-13-9", "13-9-5", "7-3-13", "3-13-9-5-R", "7-3-13-9-5"]),
                ),
                (
                    "minor",
                    forms(&["R-11-7", "5-R-11", "11-7-3", "5-R-11-7-3"]),
                ),
                ("dominant", forms(&["7-3-13", "7-3-13-9-5", "3-7-9-5-R"])),
                ("suspended", forms(&["R-11-7", "5-R-11"])),
            ],
        ),
    ];
    templates.extend(upper_structure);
    templates.push((
        "triad-over-root",
        vec![
            ("major", forms(&["R | R-3-5", "R | 3-5-7", "R | 5-7-9"])),
            ("minor", forms(&["R | R-3-5", "R | 3-5-7"])),
            ("dominant", forms(&["R | R-3-5", "R | 3-5-7"])),
            ("suspended", forms(&["R | 7-9-11"])),
            ("half-diminished", forms(&["R | 3-5-7"])),
        ],
    ));
    templates.push(("upper-structure", dominant_forms(all_dominants)));
    templates
});

/// Get the names of the voicing templates, in the catalogue's order: shell,
/// guide-tones, rootless, rootless-spread, so-what, fourths, upper-structure
/// (and upper-structure-II, -bIII, -bV, -bVI, -VI) and triad-over-root.
///
/// ```rust
/// use tonal_rs::voicing;
/// assert!(voicing::templates().contains(&"rootless"));
/// assert!(voicing::templates().contains(&"so-what"));
/// ```
pub fn templates() -> Vec<&'static str> {
    TEMPLATES.iter().map(|(name, _)| *name).collect()
}

/// Where the forms of a template come from.
#[allow(dead_code)]
pub(crate) enum TemplateSource<'a> {
    /// The name of a template in the catalogue, or a single form (a name with a
    /// digit in it).
    Name(&'a str),
    /// The forms themselves.
    Forms(&'a [String]),
}

/// One degree of a resolved form.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormNote {
    /// The degree name, such as `"b3"`.
    pub degree: String,
    /// The pitch class of the degree in the chord.
    pub note: String,
    /// The hand: 0 before the first `|`, 1 after it.
    pub hand: usize,
}

/// A note placed in a range.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placed {
    pub name: String,
    pub midi: i32,
    pub chroma: i32,
    pub degree: String,
}

/// The number a degree ends with: `"b13"` is 13.
fn degree_num(degree: &str) -> Option<u64> {
    let start = degree
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    degree[start..].parse().ok()
}

/// The note of each degree of a template form for a chord, or `None` when the
/// form doesn't apply (a plain degree from 1 to 7 the chord doesn't have).
#[allow(dead_code)]
pub(crate) fn resolve_form(symbol: &str, form: &str) -> Option<Vec<FormNote>> {
    let own = chord::formula(symbol);
    let mut result = vec![];
    for (hand, part) in form.split('|').enumerate() {
        for token in part.split('-').map(str::trim).filter(|t| !t.is_empty()) {
            let mut degree = if token == "R" { "1" } else { token }.to_string();
            if degree.bytes().all(|b| b.is_ascii_digit()) {
                let num: u64 = degree.parse().unwrap_or(u64::MAX);
                let fallback: &[u64] = match num {
                    3 => &[3, 4, 2],
                    7 => &[7, 6],
                    _ => &[num],
                };
                let found = fallback
                    .iter()
                    .find_map(|n| own.iter().find(|d| degree_num(d) == Some(*n)));
                match found {
                    Some(found) => degree = found.clone(),
                    None if num <= 7 => return None,
                    None => {}
                }
            }
            let name = chord::note_of(symbol, &degree);
            if name.is_empty() {
                return None;
            }
            result.push(FormNote {
                note: note::get(name.as_str())?.pc,
                degree,
                hand,
            });
        }
    }
    (!result.is_empty()).then_some(result)
}

/// The forms of a template for a chord family.
#[allow(dead_code)]
pub(crate) fn template_forms(template: TemplateSource<'_>, family: &str) -> Vec<String> {
    let name = match template {
        TemplateSource::Forms(list) => return list.to_vec(),
        TemplateSource::Name(name) => name,
    };
    let Some((_, entry)) = TEMPLATES.iter().find(|(n, _)| *n == name) else {
        return if name.bytes().any(|b| b.is_ascii_digit()) {
            vec![name.to_string()]
        } else {
            vec![]
        };
    };
    let get = |key: &str| entry.iter().find(|(k, _)| *k == key).map(|(_, f)| f);
    // an altered dominant uses the dominant forms when there are no others
    let fallback = if family == "altered" {
        get("dominant")
    } else {
        None
    };
    get(family)
        .or(fallback)
        .or_else(|| get("*"))
        .cloned()
        .unwrap_or_default()
}

/// The note with a pitch class at a midi number.
fn at(pc: &str, midi: i32, degree: &str) -> Option<Placed> {
    (-1..=10)
        .filter_map(|oct| note::get(format!("{pc}{oct}").as_str()))
        .find(|n| n.midi == Some(midi))
        .map(|n| Placed {
            chroma: n.chroma,
            name: n.name,
            midi,
            degree: degree.to_string(),
        })
}

/// Place a resolved form: the first note at every octave in the range, each
/// next note at the nearest pitch above the one below; after a `|`, also an
/// octave higher (the right hand can start above the left hand's top note).
#[allow(dead_code)]
pub(crate) fn place_form(form: &[FormNote], low: i32, high: i32) -> Vec<Vec<Placed>> {
    let Some(first) = form.first() else {
        return vec![];
    };
    let Some(first_chroma) = note::chroma(first.note.as_str()) else {
        return vec![];
    };
    let mut results = vec![];
    for start in low..=high {
        if start.rem_euclid(12) != first_chroma {
            continue;
        }
        let Some(first_placed) = at(&first.note, start, &first.degree) else {
            continue;
        };
        let mut partial: Vec<Vec<Placed>> = vec![vec![first_placed]];
        for i in 1..form.len() {
            let FormNote {
                note: pc,
                degree,
                hand,
            } = &form[i];
            let Some(c) = note::chroma(pc.as_str()) else {
                return vec![];
            };
            partial = partial
                .into_iter()
                .flat_map(|list| {
                    let prev = list[list.len() - 1].midi;
                    let mut next = prev + 1;
                    while next.rem_euclid(12) != c {
                        next += 1;
                    }
                    let options: &[i32] = if *hand != form[i - 1].hand {
                        &[next, next + 12]
                    } else {
                        &[next]
                    };
                    options
                        .iter()
                        .filter(|&&m| m <= high)
                        .filter_map(|&m| {
                            let mut extended = list.clone();
                            extended.push(at(pc, m, degree)?);
                            Some(extended)
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
        }
        results.extend(partial);
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(symbol: &str, form: &str) -> Option<Vec<(String, String, usize)>> {
        resolve_form(symbol, form).map(|notes| {
            notes
                .into_iter()
                .map(|n| (n.degree, n.note, n.hand))
                .collect()
        })
    }

    fn expect(list: &[(&str, &str, usize)]) -> Option<Vec<(String, String, usize)>> {
        Some(
            list.iter()
                .map(|(d, n, h)| (d.to_string(), n.to_string(), *h))
                .collect(),
        )
    }

    #[test]
    fn the_catalogue() {
        let names = templates();
        for name in [
            "shell",
            "guide-tones",
            "rootless",
            "rootless-spread",
            "so-what",
            "fourths",
            "upper-structure",
            "triad-over-root",
        ] {
            assert!(names.contains(&name), "missing {name}");
        }
        assert_eq!(
            names,
            [
                "shell",
                "guide-tones",
                "rootless",
                "rootless-spread",
                "so-what",
                "fourths",
                "upper-structure-II",
                "upper-structure-bIII",
                "upper-structure-bV",
                "upper-structure-bVI",
                "upper-structure-VI",
                "triad-over-root",
                "upper-structure",
            ]
        );
    }

    #[test]
    fn forms_by_family() {
        let forms = |t: &str, f: &str| template_forms(TemplateSource::Name(t), f);
        assert_eq!(
            forms("rootless", "dominant"),
            ["3-7-9", "7-3-13", "3-13-7-9", "7-9-3-13"]
        );
        assert_eq!(
            forms("rootless", "altered"),
            ["3-7-b9", "7-3-#5", "3-#5-7-b9", "7-b9-3-#5"]
        );
        assert_eq!(forms("rootless", "suspended"), ["7-9-11-13", "11-13-7-9"]);
        // a family without forms
        assert!(forms("so-what", "altered").is_empty());
        assert!(forms("so-what", "dominant").is_empty());
        // any family
        assert_eq!(forms("shell", "minor"), ["R-3", "R-7", "R-3-7", "R-7-3"]);
        assert_eq!(forms("so-what", "major"), ["3-13-9 | 5-7", "13-9-5 | R-3"]);
        // a name with a digit is a form, any other unknown name has none
        assert_eq!(forms("R-3", "major"), ["R-3"]);
        assert!(forms("nope", "major").is_empty());
        // given forms are used as they are
        let own = ["3-7".to_string()];
        assert_eq!(
            template_forms(TemplateSource::Forms(&own), "major"),
            ["3-7"]
        );
    }

    #[test]
    fn upper_structures_are_dominant_only() {
        let forms = |t: &str, f: &str| template_forms(TemplateSource::Name(t), f);
        assert_eq!(
            forms("upper-structure-bVI", "dominant"),
            ["R-3-7 | b13-R-#9", "R-3-7 | R-#9-b13", "R-3-7 | #9-b13-R"]
        );
        assert_eq!(
            forms("upper-structure-bVI", "altered"),
            forms("upper-structure-bVI", "dominant")
        );
        assert!(forms("upper-structure", "major").is_empty());
        let all = forms("upper-structure", "altered");
        assert_eq!(all.len(), 15);
        assert_eq!(all[0], "R-3-7 | 9-#11-13");
        assert_eq!(all[3], "R-3 | #9-5-7");
        assert_eq!(all[4], "R-3 | 5-7-#9");
        assert_eq!(all[14], "R-7 | 3-13-b9");
        assert_eq!(all, forms("upper-structure", "dominant"));
    }

    #[test]
    fn resolve_uses_the_chords_own_degrees() {
        assert_eq!(
            resolved("Dm7", "3-7-9"),
            expect(&[("b3", "F", 0), ("b7", "C", 0), ("9", "E", 0)])
        );
        // the 7 of a sixth chord is its 6th, and the 3 of a sus chord its 4th
        assert_eq!(
            resolved("C6", "7-3-5"),
            expect(&[("6", "A", 0), ("3", "E", 0), ("5", "G", 0)])
        );
        assert_eq!(
            resolved("Csus4", "3-5"),
            expect(&[("4", "F", 0), ("5", "G", 0)])
        );
        assert_eq!(
            resolved("Cm7b5", "3-7-R"),
            expect(&[("b3", "Eb", 0), ("b7", "Bb", 0), ("1", "C", 0)])
        );
        assert_eq!(
            resolved("C7", "3-13-b9"),
            expect(&[("3", "E", 0), ("13", "A", 0), ("b9", "Db", 0)])
        );
        assert_eq!(
            resolved("Cmaj7", "11-13"),
            expect(&[("11", "F", 0), ("13", "A", 0)])
        );
    }

    #[test]
    fn resolve_hands_and_spaces() {
        assert_eq!(
            resolved("C7", "R | 3-5-7"),
            expect(&[("1", "C", 0), ("3", "E", 1), ("5", "G", 1), ("b7", "Bb", 1)])
        );
        assert_eq!(
            resolved("Cmaj7", "3 - 7 | 9"),
            expect(&[("3", "E", 0), ("7", "B", 0), ("9", "D", 1)])
        );
        assert_eq!(
            resolved("Cmaj7", "3--7"),
            expect(&[("3", "E", 0), ("7", "B", 0)])
        );
    }

    #[test]
    fn resolve_fails_when_the_form_does_not_apply() {
        // a triad has no 7th
        assert_eq!(resolved("C", "3-7-9"), None);
        assert_eq!(resolved("C7", "x-3"), None);
        assert_eq!(resolved("Cmaj7", ""), None);
        assert_eq!(resolved("x", "3-5"), None);
    }

    fn placed(form: &str, symbol: &str, low: i32, high: i32) -> Vec<Vec<String>> {
        let form = resolve_form(symbol, form).unwrap();
        place_form(&form, low, high)
            .into_iter()
            .map(|list| {
                list.into_iter()
                    .map(|p| format!("{}:{}:{}:{}", p.name, p.midi, p.chroma, p.degree))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn place_one_hand_at_the_nearest_pitch_above() {
        assert_eq!(
            placed("3-7-9", "Dm7", 48, 72),
            [["F3:53:5:b3", "C4:60:0:b7", "E4:64:4:9"]]
        );
    }

    #[test]
    fn place_the_right_hand_an_octave_higher_too() {
        // the 9 of the right hand does not fit in the range an octave higher
        assert_eq!(
            placed("R | 3-7-9", "Dm7", 36, 60),
            [["D2:38:2:1", "F2:41:5:b3", "C3:48:0:b7", "E3:52:4:9"]]
        );
        let all = placed("R | 3-7", "Dm7", 36, 72);
        assert!(all.iter().any(|l| l[1] == "F2:41:5:b3"));
        assert!(all.iter().any(|l| l[1] == "F3:53:5:b3"));
        assert!(all.iter().all(|l| l[0].starts_with('D')));
    }

    #[test]
    fn place_nothing_out_of_range() {
        let form = resolve_form("Dm7", "3-7-9").unwrap();
        assert!(place_form(&form, 54, 60).is_empty());
        assert!(place_form(&[], 0, 100).is_empty());
    }
}
