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
/// Returns one chord symbol per numeral, and `""` for a numeral that isn't
/// valid or has an unknown chord type (listed, or composed like `"7(b9)"`).
///
/// A lowercase roman numeral is a minor chord: `"ii"` is `"Dm"` and `"ii7"`
/// is `"Dm7"` in C. A chord type that already has its own quality, like
/// `"viio"`, `"iim7"` or `"ii+"`, is kept as written. With alterations, the
/// third becomes minor and the rest is kept: `"ii7b9"` is `"Dm7b9"` and
/// `"ii7b5"` is `"Dm7b5"` (half-diminished).
///
/// An applied chord, like `"V7/V"`, is a chord on a degree of another
/// degree's major scale: `"V7/V"` is `"D7"` in C. Applied chords can nest
/// (`"V/V/V"` is `"A"`). A bass note follows a slash (`"I/E"` is `"C/E"`).
///
/// ```rust
/// use tonal_rs::progression;
/// assert_eq!(
///     progression::from_roman_numerals("C", &["I", "IIm7", "V7"]),
///     ["C", "Dm7", "G7"],
/// );
/// assert_eq!(
///     progression::from_roman_numerals("C", &["I", "vi", "ii7", "V7"]),
///     ["C", "Am", "Dm7", "G7"],
/// );
/// assert_eq!(
///     progression::from_roman_numerals("C", &["I", "V7/ii", "ii", "V7"]),
///     ["C", "A7", "Dm", "G7"],
/// );
/// assert_eq!(
///     progression::from_roman_numerals("C", &["I", "V7/V", "x"]),
///     ["C", "D7", ""],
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
            match leadsheet_type(&rn) {
                Some(kind) if !root.is_empty() => format!("{root}{kind}"),
                _ => String::new(),
            }
        })
        .collect()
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
    fn test_lowercase_numerals_are_minor_chords() {
        assert_eq!(in_c("i ii iii iv v vi vii"), split("Cm Dm Em Fm Gm Am Bm"));
        assert_eq!(
            in_c("ii7 iii9 vi6 iiadd9 iMaj7"),
            split("Dm7 Em9 Am6 Dmadd9 CmMaj7")
        );
        assert_eq!(in_c("bvi #iv7"), split("Abm F#m7"));
        assert_eq!(
            from_roman_numerals("A", &split("i iv v")),
            split("Am Dm Em")
        );
    }

    #[test]
    fn test_lowercase_numerals_keep_a_chord_type_with_its_own_quality() {
        assert_eq!(
            in_c("iim7 viio viio7 viim7b5 viiø iim"),
            split("Dm7 Bo Bo7 Bm7b5 Bø Dm")
        );
        assert_eq!(in_c("iisus4 ii+"), split("Dsus4 D+"));
    }

    #[test]
    fn test_lowercase_numerals_give_the_same_chord_for_every_spelling() {
        assert_eq!(
            in_c("iiMaj7 iiM7 iiΔ iimaj7 iima7 ii^7"),
            split("DmMaj7 DmM7 DmΔ DmMaj7 DmMaj7 DmMaj7")
        );
        assert_eq!(
            in_c("ii69 ii6/9 ii6add9 iiM69"),
            split("Dm69 Dm69 Dm69 Dm69")
        );
        assert_eq!(
            in_c("iiadd9 iiMadd9 iiadd2 ii2"),
            split("Dmadd9 Dmadd9 Dmadd2 Dmadd9")
        );
        assert_eq!(in_c("iimaj9 iiΔ9 ii^9"), split("DmM9 DmM9 DmM9"));
        assert_eq!(in_c("ii6 iiM6 iiadd6"), split("Dm6 Dm6 Dm6"));
    }

    #[test]
    fn test_lowercase_numerals_keep_augmented_chord_types() {
        assert_eq!(
            in_c("ii+ iiaug ii7#5 ii+7 ii9#5 ii9+"),
            split("D+ Daug D7#5 D+7 D9#5 D9+")
        );
    }

    #[test]
    fn test_lowercase_numerals_keep_chord_types_without_a_minor_form() {
        // a minor third would be the same note as the #9
        assert_eq!(
            in_c("ii7#9 ii7(#9) ii7b5#9 ii7alt"),
            split("D7#9 D7(#9) D7b5#9 D7alt")
        );
        // no third to make minor
        assert_eq!(
            in_c("ii5 ii7sus4 ii(no3) ii7(no3)"),
            split("D5 D7sus4 D(no3) D7(no3)")
        );
        // the 11 chord has no third, so it falls back to its minor name
        assert_eq!(in_c("ii11"), split("Dm11"));
    }

    #[test]
    fn test_lowercase_numerals_with_a_flat_fifth_are_diminished() {
        assert_eq!(
            in_c("ii7b5 ii7(b5) iiMb5 ii9b5 ii7b5b13"),
            split("Dm7b5 Dm7(b5) Ddim Dm9b5 Dm7b5b13")
        );
    }

    #[test]
    fn test_lowercase_numerals_with_alterations_are_minor() {
        assert_eq!(
            in_c("ii7b9 ii13#11 ii9#11 iiM7b9 ii11b9"),
            split("Dm7b9 Dm13#11 Dm9#11 DmM7b9 Dm11b9")
        );
        assert_eq!(
            in_c("ii7(b9) ii11(b9) ii(b9) ii13(b9) iimaj7(#11)"),
            split("Dm7(b9) Dm11(b9) Dm(b9) Dm13(b9) Dmmaj7(#11)")
        );
        // a b5 lowers the fifth and a #11 keeps it
        assert_eq!(
            in_c("ii6b5 ii6#11 ii7b5b9 ii7b9#11"),
            split("Dm6b5 Dm6#11 Dm7b5b9 Dm7b9#11")
        );
        // a listed and a composed spelling of the same chord give the same chord
        let intervals: Vec<String> = in_c("ii7b9 ii7(b9)")
            .iter()
            .map(|c| {
                crate::chord::get(c.as_str())
                    .unwrap()
                    .parts()
                    .intervals
                    .join(" ")
            })
            .collect();
        assert_eq!(intervals, ["1P 3m 5P 7m 9m", "1P 3m 5P 7m 9m"]);
    }

    #[test]
    fn test_no_chord_isnt_a_chord_type() {
        assert_eq!(in_c("INC IN.C. Vnc iNC VNC/E"), ["", "", "", "", ""]);
    }

    #[test]
    fn test_every_spelling_of_each_chord_type_gives_the_same_chord() {
        let mut failed: Vec<String> = vec![];
        for t in all_chord_types() {
            let chords: Vec<String> = t
                .aliases
                .iter()
                .map(|alias| from_roman_numerals("C", &[format!("ii{alias}").as_str()]).remove(0))
                .collect();
            if chords.iter().any(String::is_empty) {
                failed.push(t.aliases.join(" "));
            }
            let mut intervals: Vec<String> = chords
                .iter()
                .map(|c| {
                    get_chord_type(c.get(1..).unwrap_or_default())
                        .map_or(String::new(), |t| t.intervals.join(" "))
                })
                .collect();
            intervals.sort();
            intervals.dedup();
            if intervals.len() > 1 {
                failed.push(chords.join(" "));
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[test]
    fn test_unknown_chord_types_give_an_empty_chord() {
        assert_eq!(
            in_c("V65 It6 N6 Cad64 VIIb5 bIIImaj4 I/b3 V7/"),
            ["", "", "", "", "", "", "", ""]
        );
        // the leadsheet meaning of I6 is kept: it's an added-sixth chord
        assert_eq!(in_c("I6"), split("C6"));
        assert_eq!(from_roman_numerals("", &["V7"]), [""]);
    }

    #[test]
    fn test_acceptance() {
        assert_eq!(
            from_roman_numerals("C", &["V7(b9)", "Imaj7(no3)", "iimaj7"]),
            ["G7(b9)", "Cmaj7(no3)", "DmMaj7"]
        );
        assert_eq!(in_c("ii ii7 viidim7 V7/V"), split("Dm Dm7 Bdim7 D7"));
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
        assert_eq!(
            in_c("V7(b9)/V I(add9)/E ii(add9)"),
            split("D7(b9) C(add9)/E Dm(add9)")
        );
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
        assert_eq!(
            from_roman_numerals("Eb", &split("I V7/ii ii V7 I")),
            split("Eb C7 Fm Bb7 Eb")
        );
        assert_eq!(in_c("V7/x V7/V/x"), ["", ""]);
    }

    #[test]
    fn test_applied_dominants_are_the_keys_secondary_dominants() {
        for tonic in split("C G D A E B F# C# F Bb Eb Ab Db Gb Cb") {
            let applied =
                from_roman_numerals(tonic, &split("V7/I V7/ii V7/iii V7/IV V7/V V7/vi V7/vii"));
            let key = crate::key::major_key(tonic).unwrap();
            let expected = key.parts().scale.parts().secondary_dominants;
            // the key leaves out the dominant of I (it's V7) and of viio
            let expected: Vec<Option<&str>> = expected[1..6].iter().map(|c| c.as_deref()).collect();
            let applied: Vec<Option<&str>> =
                applied[1..6].iter().map(|c| Some(c.as_str())).collect();
            assert_eq!(applied, expected, "{tonic}");
        }
    }

    #[test]
    fn test_applied_chords_with_unknown_chord_types() {
        assert_eq!(in_c("V65/V Vfoo/V VN.C./V VNC/V"), ["", "", "", ""]);
        assert_eq!(from_roman_numerals("", &["V7/V"]), [""]);
    }

    #[test]
    fn test_a_bass_note_after_a_slash() {
        assert_eq!(in_c("I/E V7/B i/Eb vi7/G"), split("C/E G7/B Cm/Eb Am7/G"));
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
