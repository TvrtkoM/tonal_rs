//! Convert chord progressions between concrete chords and roman numerals.
//!
//! [`from_roman_numerals`] turns roman numerals into chord symbols for a
//! tonic; [`to_roman_numerals`] does the reverse.

use std::borrow::Cow;

use crate::{
    chord::{get_chord, tokenize},
    chord_type::{ChordQuality, ChordType, all as all_chord_types, get as get_chord_type},
    note::transpose,
    pitch_distance::distance,
    pitch_interval::{IntoInterval, interval},
    pitch_note::{IntoNote, note},
    roman_numeral::{IntoRomanNumeral, RomanNumeral},
};

/// Turn a progression of roman numerals into chord symbols for a tonic.
///
/// Numerals that don't parse become empty strings in the result. The chord
/// type of a numeral is appended to the root as written (`"IIm7"` is
/// `"Dm7"` in C).
///
/// An applied chord, like `"V7/V"`, is a chord on a degree of another
/// degree's major scale: `"V7/V"` is `"D7"` in C, and applied chords can nest
/// (`"V/V/V"` is `"A"`). An applied chord, and a numeral whose chord type has
/// an `i` or a `v` (`"viidim7"`, `"iimin7"`), must have a known chord type,
/// listed or composed (`"V7(b9)/V"`), optionally with a bass (`"Idim/E"`);
/// otherwise it gives `""`. In those, a lowercase numeral is a minor chord
/// when the chord type has a minor form (`"ii/V"` is `"Am"`), and a chord
/// type with its own quality is kept (`"viio7/V"` is `"F#o7"`).
///
/// ```rust
/// use tonal_rs::progression;
/// assert_eq!(
///     progression::from_roman_numerals("C", &["I", "IIm7", "V7"]),
///     ["C", "Dm7", "G7"],
/// );
/// assert_eq!(
///     progression::from_roman_numerals("C", &["V7/V", "ii/V", "viidim7", "Idim/x"]),
///     ["D7", "Am", "Bdim7", ""],
/// );
/// ```
pub fn from_roman_numerals<N>(tonic: N, chords: &[&str]) -> Vec<String>
where
    N: IntoNote + Clone,
{
    chords
        .iter()
        .map(|chord| {
            let Some(rn) = chord.into_roman_numeral() else {
                return String::new();
            };
            let root = transpose(tonic.clone(), &rn);
            if is_plain(&rn) {
                return format!("{root}{}", rn.chord_type);
            }
            match leadsheet_type(&rn) {
                Some(kind) if !root.is_empty() => format!("{root}{kind}"),
                _ => String::new(),
            }
        })
        .collect()
}

// A numeral that isn't applied and whose chord type has no numeral letter:
// its chord type is appended as written
fn is_plain(rn: &RomanNumeral) -> bool {
    rn.of.is_empty() && !rn.chord_type.contains(['I', 'V', 'i', 'v'])
}

// The chord type of a roman numeral in leadsheet notation, with an optional
// bass note ("I/E" is "C/E"), or `None` when it isn't a known chord type.
fn leadsheet_type(rn: &RomanNumeral) -> Option<String> {
    let written = rn.chord_type.as_str();
    if is_chord_type(written) {
        return Some(chord_type_of(rn.major, written));
    }
    let slash = written.rfind('/')?;
    let kind = &written[..slash];
    let bass = note(&written[slash + 1..])?;
    if !is_chord_type(kind) || bass.name != bass.pc {
        return None;
    }
    Some(format!("{}/{}", chord_type_of(rn.major, kind), bass.pc))
}

// A listed chord type, or a listed type plus alterations, like "7(b9)".
// "N.C." (no chord) is a chord symbol, not a chord type.
fn chord_type(name: &str) -> Option<Cow<'static, ChordType>> {
    if let Some(listed) = get_chord_type(name) {
        return Some(Cow::Borrowed(listed));
    }
    let chord = get_chord(name, None, None)?;
    if chord.kind == "no chord" {
        return None;
    }
    Some(Cow::Owned(ChordType {
        name: chord.kind,
        quality: chord.quality,
        set_num: chord.set_num,
        chroma: chord.chroma,
        normalized: chord.normalized,
        intervals: chord.intervals,
        aliases: chord.aliases,
    }))
}

fn is_chord_type(name: &str) -> bool {
    name.is_empty() || chord_type(name).is_some()
}

// A lowercase numeral makes the third of the chord type minor and keeps the
// rest, when that chord exists, listed ("m7", "m7b5") or composed ("m7(b9)").
// The minor form is found by intervals, so every spelling of a chord type
// gives the same chord ("iimaj7" and "iiMaj7" are both minor-major sevenths).
// An augmented chord type keeps its spelling, like a diminished one.
fn chord_type_of(major: bool, name: &str) -> String {
    if major {
        return name.to_string();
    }
    let Some(kind) = chord_type(name) else {
        return name.to_string();
    };
    if kind.quality == ChordQuality::Augmented {
        return name.to_string();
    }
    let Some(intervals) = minor_intervals(&kind.intervals) else {
        return name.to_string();
    };
    let has_minor_intervals = |spelling: &str| {
        chord_type(spelling).is_some_and(|t| same_intervals(&t.intervals, &intervals))
    };

    if kind.quality == ChordQuality::Major
        && let Some(minor) = all_chord_types()
            .iter()
            .find(|t| same_intervals(&t.intervals, &intervals))
    {
        // keep the spelling of the chord type when it has a minor name, or
        // when it's composed and "m" + name is that chord ("m(add9)")
        let spelled = format!("m{name}");
        let keep = minor.aliases.contains(&spelled)
            || (get_chord_type(name).is_none() && has_minor_intervals(&spelled));
        return if keep {
            spelled
        } else {
            minor.aliases.first().cloned().unwrap_or_default()
        };
    }

    // A minor form that isn't listed ("m7b9", "m7b5b9"), or the minor form of
    // a chord type without a third ("m11"): "m" + a spelling of the chord
    // type, the one written if it works
    std::iter::once(name)
        .chain(kind.aliases.iter().map(String::as_str))
        .map(|spelling| format!("m{spelling}"))
        .find(|spelling| has_minor_intervals(spelling))
        .unwrap_or_else(|| name.to_string())
}

// The intervals of the minor form of a chord type: the major third made
// minor, or a minor third added to a chord type without a third. `None` when
// there's no minor form: the chord type already has a minor third, or the
// minor third would double another note (the #9 of "7#9").
fn minor_intervals(intervals: &[String]) -> Option<Vec<String>> {
    if intervals.iter().any(|i| i == "3m") {
        return None;
    }
    let minor: Vec<String> = if intervals.iter().any(|i| i == "3M") {
        intervals
            .iter()
            .map(|i| {
                if i == "3M" {
                    "3m".to_string()
                } else {
                    i.clone()
                }
            })
            .collect()
    } else {
        let mut minor = intervals.to_vec();
        minor.push("3m".to_string());
        minor
    };
    let mut chromas: Vec<Option<i32>> = minor
        .iter()
        .map(|i| interval(i).map(|i| i.chroma))
        .collect();
    chromas.sort_unstable();
    chromas.dedup();
    (chromas.len() == minor.len()).then_some(minor)
}

fn same_intervals(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|i| b.contains(i))
}

/// Turn a progression of chord symbols into roman numerals for a tonic.
///
/// ```rust
/// use tonal_rs::progression;
/// assert_eq!(
///     progression::to_roman_numerals("C", &["Cmaj7", "Dm7", "G7"]),
///     ["Imaj7", "IIm7", "V7"],
/// );
/// ```
pub fn to_roman_numerals<N>(tonic: N, chords: &[&str]) -> Vec<String>
where
    N: IntoNote + Clone,
{
    chords
        .iter()
        .map(|chord| {
            let (note, chord_kind, _) = tokenize(chord);
            let interval_name = distance(tonic.clone(), note.as_str());
            let interval = interval_name.as_str().into_interval();
            let roman = interval.and_then(|ivl| ivl.into_roman_numeral());
            roman.map_or(chord_kind.clone(), |rn| format!("{}{chord_kind}", rn.name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(s: &str) -> Vec<&str> {
        s.split(' ').collect()
    }

    fn in_c(chords: &str) -> Vec<String> {
        from_roman_numerals("C", &split(chords))
    }

    #[test]
    fn test_concrete() {
        assert_eq!(in_c("I IIm7 V7"), ["C", "Dm7", "G7"]);
        assert_eq!(in_c("Imaj7 2 IIIm7"), ["Cmaj7", "", "Em7"]);
        assert_eq!(
            in_c("I II III IV V VI VII"),
            ["C", "D", "E", "F", "G", "A", "B"]
        );
        assert_eq!(
            in_c("bI bII bIII bIV bV bVI bVII"),
            ["Cb", "Db", "Eb", "Fb", "Gb", "Ab", "Bb"]
        );
        assert_eq!(
            in_c("#Im7 #IIm7 #III #IVMaj7 #V7 #VI #VIIo"),
            ["C#m7", "D#m7", "E#", "F#Maj7", "G#7", "A#", "B#o"]
        );
    }

    #[test]
    fn test_abstract() {
        let roman = to_roman_numerals("C", &["Cmaj7", "Dm7", "G7"]);
        assert_eq!(roman, ["Imaj7", "IIm7", "V7"]);
    }

    #[test]
    fn test_composed_chord_types() {
        assert_eq!(
            in_c("V7(b9) Imaj7(no3) IV(add9) V7(b9,#11) bVII7(#11)"),
            split("G7(b9) Cmaj7(no3) F(add9) G7(b9,#11) Bb7(#11)")
        );
        assert_eq!(in_c("V7(b9)/V I(add9)/E"), split("D7(b9) C(add9)/E"));
    }

    #[test]
    fn test_to_roman_numerals_with_composed_chord_types_reads_back() {
        let chords = split("G7(b9) Cmaj7(no3) F(add9) Dm7(b5) A7(b9,#11)");
        let romans = to_roman_numerals("C", &chords);
        assert_eq!(
            romans,
            split("V7(b9) Imaj7(no3) IV(add9) IIm7(b5) VI7(b9,#11)")
        );
        let romans: Vec<&str> = romans.iter().map(String::as_str).collect();
        assert_eq!(from_roman_numerals("C", &romans), chords);
    }

    #[test]
    fn test_applied_chords() {
        assert_eq!(in_c("V7/V V/ii V7/iii V7/IV V7/vi"), split("D7 A B7 C7 E7"));
        assert_eq!(
            in_c("viio7/V vii/V ii/V IV/IV V/bVI"),
            split("F#o7 F#m Am Bb Eb")
        );
        // nested
        assert_eq!(in_c("V/V/V V7/V/ii"), split("A E7"));
        assert_eq!(in_c("V7/x V7/V/x"), ["G7/x", ""]);
    }

    #[test]
    fn test_applied_dominants_are_the_keys_secondary_dominants() {
        for tonic in split("C G D A E B F# C# F Bb Eb Ab Db Gb Cb") {
            let applied =
                from_roman_numerals(tonic, &split("V7/I V7/ii V7/iii V7/IV V7/V V7/vi V7/vii"));
            let key = crate::key::major_key(tonic).unwrap();
            let expected = key.parts().scale.parts().secondary_dominants;
            // the key leaves out the dominant of I (it's V7) and of viio
            assert_eq!(applied[1..6], expected[1..6], "{tonic}");
        }
    }

    #[test]
    fn test_applied_chords_with_unknown_chord_types() {
        assert_eq!(in_c("V65/V Vfoo/V VN.C./V VNC/V"), ["", "", "", ""]);
        assert_eq!(from_roman_numerals("", &["V7/V"]), [""]);
    }

    #[test]
    fn test_a_bass_note_after_a_slash() {
        assert_eq!(in_c("I/E V7/B vi7/G"), split("C/E G7/B A7/G"));
    }

    #[test]
    fn test_chord_types_with_an_i_or_a_v() {
        assert_eq!(
            in_c("viidim7 VIIdim iimin7 Imi7 IVdim viidim7/V Idim/E"),
            split("Bdim7 Bdim Dmin7 Cmi7 Fdim F#dim7 Cdim/E")
        );
        assert_eq!(in_c("Idim/x Idim/E4 iimin7/foo"), ["", "", ""]);
    }

    #[test]
    fn test_to_roman_numerals_and_back() {
        let chords = split("Bdim7 Bdim Cmin7 Dmi7 Fdim C#dim7 Cmaj7 Bm7b5 G7");
        let roman = to_roman_numerals("C", &chords);
        assert_eq!(
            roman,
            split("VIIdim7 VIIdim Imin7 IImi7 IVdim #Idim7 Imaj7 VIIm7b5 V7")
        );
        let roman: Vec<&str> = roman.iter().map(String::as_str).collect();
        assert_eq!(from_roman_numerals("C", &roman), chords);
    }
}
