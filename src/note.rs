//! Get properties of notes and transpose them.
//!
//! A note is described by a scientific-notation name such as `"C4"` or `"Bb"`.
//! Use [`get`] to obtain a [`Note`] with all of its
//! properties, or the shorthand accessors ([`name`], [`midi`], [`freq`], …) to
//! read a single property directly from a note name.

use std::{cmp::Ordering, collections::HashSet};

use crate::{
    midi::{ToNoteNameOptions, freq_to_midi, midi_to_note_name},
    pitch_distance::transpose_with_coord,
    pitch_note::{IntoNote, Note},
};

const NAMES: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];

/// Get a [`Note`] from a note name.
///
/// Returns `None` if the name is not a valid note.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::get("Bb4").unwrap().parts().midi, Some(70));
/// assert!(note::get("x").is_none());
/// ```
pub use crate::pitch_note::note as get;

/// Get the full note name (pitch class + octave).
///
/// Returns an empty string for invalid input.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::name("db"), "Db");
/// assert_eq!(note::name("x"), "");
/// ```
pub fn name<T: IntoNote>(note: T) -> String {
    note.into_note().map(|n| n.name).unwrap_or_default()
}

/// Get the pitch class (note name without octave).
///
/// Returns an empty string for invalid input.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::pitch_class("Ax4"), "A##");
/// assert_eq!(note::pitch_class("x"), "");
/// ```
pub fn pitch_class<T: IntoNote>(note: T) -> String {
    note.into_note().map(|n| n.pc).unwrap_or_default()
}

/// Get the note accidentals (`"#"`, `"b"`, `"##"`, …).
///
/// Returns an empty string for a natural note or invalid input.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::accidentals("c#2"), "#");
/// assert_eq!(note::accidentals("C"), "");
/// ```
pub fn accidentals<T: IntoNote>(note: T) -> String {
    note.into_note().map(|n| n.acc).unwrap_or_default()
}

/// Get the note octave.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::octave("C4"), Some(4));
/// assert_eq!(note::octave("C"), None);
/// ```
pub fn octave<T: IntoNote>(note: T) -> Option<i32> {
    note.into_note()?.oct
}

/// Get the note MIDI number.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::midi("db4"), Some(61));
/// assert_eq!(note::midi("C"), None);
/// ```
pub fn midi<T: IntoNote>(note: T) -> Option<i32> {
    note.into_note()?.midi
}

/// Get the note frequency in Hz (using A4 = 440 Hz).
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::freq("A4"), Some(440.0));
/// assert_eq!(note::freq("x"), None);
/// ```
pub fn freq<T: IntoNote>(note: T) -> Option<f32> {
    note.into_note()?.freq
}

/// Get the note chroma — the pitch class as a number from 0 (C) to 11 (B).
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::chroma("db4"), Some(1));
/// assert_eq!(note::chroma("x"), None);
/// ```
pub fn chroma<T: IntoNote>(note: T) -> Option<i32> {
    note.into_note().map(|n| n.chroma)
}

/// Get a note name from a MIDI number, preferring flats.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::from_midi(70), "Bb4");
/// assert_eq!(note::from_midi(61), "Db4");
/// ```
pub fn from_midi(midi: i32) -> String {
    midi_to_note_name(midi, None)
}

/// Get a note name from a frequency in Hz, preferring flats.
///
/// The nearest chromatic note is returned; invalid frequencies yield an empty
/// string.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::from_freq(440.0), "A4");
/// assert_eq!(note::from_freq(470.0), "Bb4");
/// assert_eq!(note::from_freq(0.0), "");
/// ```
pub fn from_freq(freq: f32) -> String {
    let midi = freq_to_midi(freq);
    if !midi.is_finite() {
        return String::new();
    }
    midi_to_note_name(midi.round() as i32, None)
}

/// Get a note name from a frequency in Hz, preferring sharps.
///
/// Invalid frequencies yield an empty string.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::from_freq_sharps(470.0), "A#4");
/// assert_eq!(note::from_freq_sharps(0.0), "");
/// ```
pub fn from_freq_sharps(freq: f32) -> String {
    let midi = freq_to_midi(freq);
    if !midi.is_finite() {
        return String::new();
    }
    midi_to_note_name(
        midi.round() as i32,
        Some(ToNoteNameOptions {
            sharps: Some(true),
            pitch_class: None,
        }),
    )
}

/// Get a note name from a MIDI number, preferring sharps.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::from_midi_sharps(61), "C#4");
/// assert_eq!(note::from_midi_sharps(70), "A#4");
/// ```
pub fn from_midi_sharps(midi: i32) -> String {
    midi_to_note_name(
        midi,
        Some(ToNoteNameOptions {
            sharps: Some(true),
            pitch_class: None,
        }),
    )
}

/// Get the interval distance between two notes.
///
/// Returns an empty string if either note is invalid.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::distance("C4", "G4"), "5P");
/// assert_eq!(note::distance("one", "two"), "");
/// ```
pub use crate::pitch_distance::distance;

/// Transpose a note by an interval.
///
/// Returns an empty string if the note or interval is invalid.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::transpose("C4", "5P"), "G4");
/// assert_eq!(note::transpose("D", "3M"), "F#");
/// ```
pub use crate::pitch_distance::transpose;
/// Alias of [`transpose`].
pub use crate::pitch_distance::transpose as tr;

/// Partially apply [`transpose`] to a note, returning a function that
/// transposes that note by any interval.
///
/// The returned function yields an empty string for an invalid note or
/// interval.
///
/// ```rust
/// use tonal_rs::note;
/// let from_c = note::transpose_from("C4");
/// assert_eq!(from_c("5P"), "G4");
/// assert_eq!(from_c("3M"), "E4");
/// ```
pub fn transpose_from(note: &str) -> impl Fn(&str) -> String {
    move |interval: &str| -> String { transpose(note, interval) }
}

/// Alias of [`transpose_from`].
pub use self::transpose_from as tr_from;

/// Partially apply [`transpose`] to an interval, returning a function that
/// transposes any note by that interval.
///
/// The returned function yields an empty string for an invalid note or
/// interval.
///
/// ```rust
/// use tonal_rs::note;
/// let up_fifth = note::transpose_by("5P");
/// assert_eq!(up_fifth("C4"), "G4");
/// assert_eq!(up_fifth("D"), "A");
/// ```
pub fn transpose_by(interval: &str) -> impl Fn(&str) -> String {
    move |note: &str| -> String { transpose(note, interval) }
}

/// Alias of [`transpose_by`].
pub use self::transpose_by as tr_by;

/// Transpose a note by a number of perfect fifths.
///
/// Returns an empty string for an invalid note.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::transpose_fifths("G4", 3), "E6");
/// assert_eq!(note::transpose_fifths("C2", 1), "G2");
/// ```
pub fn transpose_fifths(note_name: &str, fifths: i32) -> String {
    transpose_with_coord(note_name, (fifths, 0))
}

/// Alias of [`transpose_fifths`].
pub use self::transpose_fifths as tr_fifths;

/// Transpose a note by a number of octaves.
///
/// Returns an empty string for an invalid note.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::transpose_octaves("C4", 2), "C6");
/// assert_eq!(note::transpose_octaves("C4", -1), "C3");
/// ```
pub fn transpose_octaves(note_name: &str, octaves: i32) -> String {
    transpose_with_coord(note_name, (0, octaves))
}

/// Alias of [`transpose_octaves`].
pub use self::transpose_octaves as tr_octaves;

/// A function comparing two notes, used to sort collections of notes.
pub type NoteComparator = fn(&Note, &Note) -> Ordering;

/// Comparator ordering notes from lowest to highest pitch.
///
/// ```rust
/// use tonal_rs::note;
/// use std::cmp::Ordering;
/// let c4 = note::get("C4").unwrap();
/// let g4 = note::get("G4").unwrap();
/// assert_eq!(note::ascending(&c4, &g4), Ordering::Less);
/// ```
pub fn ascending(a: &Note, b: &Note) -> Ordering {
    a.height.cmp(&b.height)
}

/// Comparator ordering notes from highest to lowest pitch.
///
/// ```rust
/// use tonal_rs::note;
/// use std::cmp::Ordering;
/// let c4 = note::get("C4").unwrap();
/// let g4 = note::get("G4").unwrap();
/// assert_eq!(note::descending(&c4, &g4), Ordering::Greater);
/// ```
pub fn descending(a: &Note, b: &Note) -> Ordering {
    b.height.cmp(&a.height)
}

fn only_notes<T: IntoNote + Clone>(vec: &[T]) -> Vec<Note> {
    vec.iter().filter_map(|n| n.clone().into_note()).collect()
}

/// Get note names from a collection, filtering out invalid ones.
///
/// With `None`, returns the seven natural note names. Invalid names are dropped.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::names::<&str>(None), ["C", "D", "E", "F", "G", "A", "B"]);
/// assert_eq!(note::names(Some(&["fx", "bb", "x"][..])), ["F##", "Bb"]);
/// ```
pub fn names<T: IntoNote + Clone>(vec: Option<&[T]>) -> Vec<String> {
    let Some(vec) = vec else {
        return NAMES.iter().map(|&c| String::from(c)).collect();
    };
    only_notes(vec).into_iter().map(|n| n.name).collect()
}

/// Get sorted note names, filtering out invalid ones.
///
/// Sorts with the given comparator, defaulting to [`ascending`]. Invalid notes
/// are removed, so the result may be shorter (or empty) than the input.
///
/// ```rust
/// use tonal_rs::note;
/// let notes = ["c2", "c5", "c1", "c0", "c"];
/// assert_eq!(note::sorted_names(&notes, None), ["C", "C0", "C1", "C2", "C5"]);
/// ```
pub fn sorted_names<T: IntoNote + Clone>(
    notes: &[T],
    comparator: Option<NoteComparator>,
) -> Vec<String> {
    let comparator = comparator.unwrap_or(ascending);
    let mut notes = only_notes(notes);
    notes.sort_by(comparator);
    notes.into_iter().map(|n| n.name).collect()
}

/// Get sorted note names without duplicates.
///
/// Like [`sorted_names`] with the [`ascending`] comparator, keeping only the
/// first of each name, even when an enharmonic note sorts between two equal
/// names.
///
/// ```rust
/// use tonal_rs::note;
/// let notes = ["c2", "c2", "b", "c", "c3"];
/// assert_eq!(note::sorted_uniq_names(&notes), ["C", "B", "C2", "C3"]);
/// assert_eq!(note::sorted_uniq_names(&["C4", "B#3", "C4"]), ["C4", "B#3"]);
/// ```
pub fn sorted_uniq_names<T: IntoNote + Clone>(notes: &[T]) -> Vec<String> {
    let mut seen = HashSet::new();
    sorted_names(notes, Some(ascending))
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

/// Simplify a note, removing redundant accidentals (double sharps/flats).
///
/// The octave is kept, also outside the MIDI range. Returns an empty string
/// for invalid input.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::simplify("C##"), "D");
/// assert_eq!(note::simplify("B#4"), "C5");
/// assert_eq!(note::simplify("B#9"), "C10");
/// assert_eq!(note::simplify("x"), "");
/// ```
pub fn simplify<T: IntoNote>(note: T) -> String {
    let Some(note) = note.into_note() else {
        return String::new();
    };

    // a note's height is its MIDI number, also outside the MIDI range
    let midi = if note.oct.is_some() {
        note.height
    } else {
        note.chroma
    };

    midi_to_note_name(
        midi,
        Some(ToNoteNameOptions {
            sharps: Some(note.alt > 0),
            pitch_class: Some(note.oct.is_none()),
        }),
    )
}

/// Get the enharmonic equivalent of a note.
///
/// With `dest = None`, returns the simplest enharmonic spelling. With a
/// destination pitch class, respells the note as that pitch class if they are
/// enharmonically equal, keeping the octave.
///
/// Returns an empty string if the notes are not enharmonically equal.
///
/// ```rust
/// use tonal_rs::note;
/// assert_eq!(note::enharmonic("C#", None), "Db");
/// assert_eq!(note::enharmonic("B2", Some("Cb")), "Cb3");
/// assert_eq!(note::enharmonic("F2", Some("Eb")), "");
/// ```
pub fn enharmonic(note: &str, dest: Option<&str>) -> String {
    let Some(src) = note.into_note() else {
        return String::new();
    };

    let dest = match dest {
        Some(d) => d.into_note(),
        None => midi_to_note_name(
            src.midi.unwrap_or(src.chroma),
            Some(ToNoteNameOptions {
                sharps: Some(src.alt < 0),
                pitch_class: Some(true),
            }),
        )
        .into_note(),
    };

    let Some(dest) = dest else {
        return String::new();
    };

    if dest.chroma != src.chroma {
        return String::new();
    }

    let Some(src_oct) = src.oct else {
        return dest.pc;
    };

    let src_chroma = src.chroma - src.alt;
    let dest_chroma = dest.chroma - dest.alt;
    let dest_oct_offset = if src_chroma > 11 || dest_chroma < 0 {
        -1
    } else if src_chroma < 0 || dest_chroma > 11 {
        1
    } else {
        0
    };
    let dest_oct = src_oct + dest_oct_offset;
    format!("{}{}", dest.pc, dest_oct)
}

/// Options for [`fold`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FoldOptions {
    /// Move each note on its own instead of the whole figure. Default
    /// `false`.
    pub each: bool,
}

// The octave moves that put the notes from `lowest` to `highest` (heights)
// in `[low, high]`, as `(from, to)`; there are none if `from > to`.
fn octaves_into(low: i32, high: i32, lowest: i32, highest: i32) -> (i32, i32) {
    (
        -(lowest - low).div_euclid(12),
        (high - highest).div_euclid(12),
    )
}

// The move of fewest octaves in `[from, to]`.
fn fewest(from: i32, to: i32) -> i32 {
    if from > 0 {
        from
    } else if to < 0 {
        to
    } else {
        0
    }
}

/// Move notes by octaves into a range of notes, `(low, high)` (both
/// included), keeping their spelling.
///
/// By default the whole figure moves together, so it keeps its shape: it
/// moves by the fewest octaves that put every note in the range, and doesn't
/// move if it's already there. A figure too wide for the range has its lowest
/// note put in the lowest octave at or above `low`. With
/// [`FoldOptions::each`], each note moves on its own by the fewest octaves
/// that put it in the range. In a range under an octave a note may have no
/// octave there: it goes to the octave nearest the range (ties go up).
///
/// A pitch class has no octave to keep, so it goes on its own to the lowest
/// octave at or above `low` (or, in a range under an octave, to the octave
/// nearest the range), in either mode.
///
/// Returns an empty vector if `notes` is empty or holds an invalid note, or
/// if the range isn't two notes with octave from low to high.
///
/// ```rust
/// use tonal_rs::note::{self, FoldOptions};
/// let notes = ["C2", "E2", "G2", "Bb2"];
/// assert_eq!(
///     note::fold(&notes, ("E2", "G3"), FoldOptions::default()),
///     ["C3", "E3", "G3", "Bb3"]
/// );
/// assert_eq!(
///     note::fold(&notes, ("E2", "G3"), FoldOptions { each: true }),
///     ["C3", "E2", "G2", "Bb2"]
/// );
/// assert_eq!(
///     note::fold(&["D", "G", "C"], ("E2", "D3"), FoldOptions::default()),
///     ["D3", "G2", "C3"]
/// );
/// ```
pub fn fold(notes: &[&str], range: (&str, &str), options: FoldOptions) -> Vec<String> {
    if notes.is_empty() {
        return Vec::new();
    }
    let (Some(low), Some(high)) = (get(range.0), get(range.1)) else {
        return Vec::new();
    };
    let (Some(low_oct), Some(_)) = (low.oct, high.oct) else {
        return Vec::new();
    };
    if low.height > high.height {
        return Vec::new();
    }
    let Some(list) = notes.iter().map(|n| get(n)).collect::<Option<Vec<_>>>() else {
        return Vec::new();
    };

    let move_by = |n: &Note, octaves: i32| {
        if octaves == 0 {
            n.name.clone()
        } else {
            transpose_octaves(&n.name, octaves)
        }
    };
    // one note on its own, by the fewest octaves
    let fold_note = |n: &Note| {
        let (from, to) = octaves_into(low.height, high.height, n.height, n.height);
        if from <= to {
            return move_by(n, fewest(from, to));
        }
        // no octave in the range: the nearest one, below or above it
        let below = low.height - (n.height + 12 * (from - 1));
        let above = n.height + 12 * from - high.height;
        move_by(n, if above <= below { from } else { from - 1 })
    };
    // a pitch class starts in the octave of `low`, so the fewest octaves from
    // there is the lowest octave at or above it
    let fold_pitch_class = |n: &Note| {
        get(&format!("{}{}", n.pc, low_oct))
            .map(|n| fold_note(&n))
            .unwrap_or_default()
    };

    if options.each {
        return list
            .iter()
            .map(|n| {
                if n.oct.is_some() {
                    fold_note(n)
                } else {
                    fold_pitch_class(n)
                }
            })
            .collect();
    }
    let heights = list.iter().filter(|n| n.oct.is_some()).map(|n| n.height);
    let (from, to) = match (heights.clone().min(), heights.max()) {
        (Some(lowest), Some(highest)) => octaves_into(low.height, high.height, lowest, highest),
        _ => (0, 0),
    };
    let octaves = if from <= to { fewest(from, to) } else { from };
    list.iter()
        .map(|n| {
            if n.oct.is_some() {
                move_by(n, octaves)
            } else {
                fold_pitch_class(n)
            }
        })
        .collect()
}

/// Where [`nearest`] looks for the note, relative to the reference.
///
/// Its `Display` prints tonal's string (`"nearest"`, `"up"` or `"down"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NearestDirection {
    /// The nearest octave, either way. A tritone either way goes up, and the
    /// reference's own pitch class stays in its octave.
    #[default]
    Nearest,
    /// The nearest octave strictly above the reference.
    Up,
    /// The nearest octave strictly below the reference.
    Down,
}

impl std::fmt::Display for NearestDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NearestDirection::Nearest => "nearest",
            NearestDirection::Up => "up",
            NearestDirection::Down => "down",
        })
    }
}

/// Options for [`nearest`].
#[derive(Debug, Clone, Default)]
pub struct NearestOptions {
    /// Where to look, relative to the reference. Default
    /// [`NearestDirection::Nearest`].
    pub direction: NearestDirection,
    /// The lowest and highest notes the result can be (both included).
    pub range: Option<(String, String)>,
}

/// Place a note near another: the octave of a note (or pitch class) nearest
/// a reference note, keeping its spelling. For a line built one note at a
/// time, where each note goes near the one before.
///
/// See [`NearestDirection`] for the directions. With a `range`, the result is
/// in `[low, high]`: when the direction has no octave in the range, the
/// nearest octave in the range is used instead, so a line turns around at the
/// edges; when the range has no octave of the note, the result is empty.
///
/// Only the pitch class of the note counts (`"Eb4"` is placed like `"Eb"`).
/// Returns an empty string if the note isn't valid, the reference has no
/// octave, or the range isn't two notes with octave from low to high.
///
/// ```rust
/// use tonal_rs::note::{self, NearestDirection, NearestOptions};
/// assert_eq!(note::nearest("Eb", "C3", NearestOptions::default()), "Eb3");
/// assert_eq!(note::nearest("A", "C3", NearestOptions::default()), "A2");
/// let up = NearestOptions { direction: NearestDirection::Up, ..Default::default() };
/// assert_eq!(note::nearest("A", "C3", up.clone()), "A3");
/// assert_eq!(note::nearest("C", "C3", up), "C4");
/// let down_in_range = NearestOptions {
///     direction: NearestDirection::Down,
///     range: Some(("E1".into(), "G3".into())),
/// };
/// assert_eq!(note::nearest("D", "F1", down_in_range), "D2");
/// ```
pub fn nearest(note: &str, reference: &str, options: NearestOptions) -> String {
    let (Some(n), Some(reference)) = (get(note), get(reference)) else {
        return String::new();
    };
    let Some(ref_oct) = reference.oct else {
        return String::new();
    };
    let (mut low, mut high) = (i32::MIN, i32::MAX);
    // two octaves either side: a spelling like B#2 or Cb3 crosses the octave
    let mut octaves = (ref_oct - 2, ref_oct + 2);
    if let Some((l, h)) = &options.range {
        let (Some(l), Some(h)) = (get(l), get(h)) else {
            return String::new();
        };
        let (Some(l_oct), Some(h_oct)) = (l.oct, h.oct) else {
            return String::new();
        };
        if l.height > h.height {
            return String::new();
        }
        (low, high) = (l.height, h.height);
        octaves = (ref_oct.min(l_oct) - 2, ref_oct.max(h_oct) + 2);
    }
    // every octave of the note in the range, from low to high
    let candidates: Vec<Note> = (octaves.0..=octaves.1)
        .filter_map(|oct| get(&format!("{}{}", n.pc, oct)))
        .filter(|c| (low..=high).contains(&c.height))
        .collect();
    let dist = |c: &Note| c.height - reference.height;
    let towards = match options.direction {
        NearestDirection::Up => candidates.iter().find(|c| dist(c) > 0),
        NearestDirection::Down => candidates.iter().rev().find(|c| dist(c) < 0),
        NearestDirection::Nearest => None,
    };
    let chosen = towards.or_else(|| {
        candidates.iter().reduce(|best, c| {
            let (d, b) = (dist(c).abs(), dist(best).abs());
            if d < b || (d == b && dist(c) > 0) {
                c
            } else {
                best
            }
        })
    });
    chosen.map(|c| c.name.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // split a space-separated string into words — mirrors the TS `$` helper.
    fn words(s: &str) -> Vec<&str> {
        s.split(' ').collect()
    }

    // apply f to each space-separated name, collecting results.
    fn map_words<F: Fn(&str) -> String>(s: &str, f: F) -> Vec<String> {
        s.split(' ').map(f).collect()
    }

    #[test]
    fn test_get() {
        let n = get("C4").unwrap();
        assert_eq!(n.parts().name, "C4");
        assert_eq!(n.parts().pc, "C");
        assert_eq!(n.parts().letter, 'C');
        assert_eq!(n.parts().acc, "");
        assert_eq!(n.parts().alt, 0);
        assert_eq!(n.parts().oct, Some(4));
        assert_eq!(n.parts().chroma, 0);
        assert_eq!(n.parts().height, 60);
        assert_eq!(n.parts().midi, Some(60));
        assert_eq!(n.parts().step, 0);
        assert!(get("x").is_none());
    }

    #[test]
    fn test_property_shorthands() {
        assert_eq!(name("db"), "Db");
        assert_eq!(pitch_class("Ax4"), "A##");
        assert_eq!(chroma("db4"), Some(1));
        assert_eq!(midi("db4"), Some(61));
        assert_eq!(freq("A4"), Some(440.0));
    }

    #[test]
    fn test_simplify() {
        assert_eq!(simplify("C#"), "C#");
        assert_eq!(simplify("C##"), "D");
        assert_eq!(simplify("C###"), "D#");
        assert_eq!(simplify("B#4"), "C5");
        assert_eq!(
            map_words("C## C### F##4 Gbbb5 B#4 Cbb4", |n| simplify(n)),
            words("D D# G4 E5 C5 Bb3")
        );
        assert_eq!(simplify("x"), "");
    }

    #[test]
    fn test_simplify_keeps_the_octave_outside_the_midi_range() {
        assert_eq!(simplify("C10"), "C10");
        assert_eq!(simplify("B#9"), "C10");
        assert_eq!(simplify("G#9"), "G#9");
        assert_eq!(simplify("Fb10"), "E10");
        assert_eq!(simplify("Cb-1"), "B-2");
        assert_eq!(simplify("Ab-2"), "Ab-2");
    }

    #[test]
    fn test_name_minus_sign_without_octave() {
        assert_eq!(name("C-"), "");
        assert_eq!(name("C-1"), "C-1");
    }

    #[test]
    fn test_from_midi() {
        assert_eq!(from_midi(70), "Bb4");
        assert_eq!(
            [60, 61, 62].map(from_midi),
            ["C4", "Db4", "D4"].map(String::from)
        );
        assert_eq!(
            [60, 61, 62].map(from_midi_sharps),
            ["C4", "C#4", "D4"].map(String::from)
        );
    }

    #[test]
    fn test_names() {
        assert_eq!(names::<&str>(None), words("C D E F G A B"));
        // TS passes a mixed array with numbers/objects/null; here just note-ish
        // strings — the invalid ones are filtered out.
        assert_eq!(
            names(Some(&["fx", "bb", "nothing", "x"][..])),
            words("F## Bb")
        );
    }

    #[test]
    fn test_sorted_names() {
        assert_eq!(sorted_names(&words("c f g a b h j"), None), words("C F G A B"));
        assert_eq!(
            sorted_names(&words("c f g a b h j j h b a g f c"), None),
            words("C C F F G G A A B B")
        );
        assert_eq!(
            sorted_names(&words("c2 c5 c1 c0 c6 c"), None),
            words("C C0 C1 C2 C5 C6")
        );
        assert_eq!(
            sorted_names(&words("c2 c5 c1 c0 c6 c"), Some(descending)),
            words("C6 C5 C2 C1 C0 C")
        );
    }

    #[test]
    fn test_sorted_uniq_names() {
        assert_eq!(
            sorted_uniq_names(&words("a b c2 1p p2 c2 b c c3")),
            words("C A B C2 C3")
        );
    }

    #[test]
    fn test_sorted_uniq_with_enharmonic_notes_in_between() {
        assert_eq!(
            sorted_uniq_names(&words("C4 B#3 C4 Dbb4")),
            words("C4 B#3 Dbb4")
        );
        assert_eq!(
            sorted_uniq_names(&words("Dbb4 C4 B#3 C4")),
            words("Dbb4 C4 B#3")
        );
    }

    fn fold_all(notes: &str, range: (&str, &str)) -> Vec<String> {
        fold(&words(notes), range, FoldOptions::default())
    }

    fn fold_each(notes: &str, range: (&str, &str)) -> Vec<String> {
        fold(&words(notes), range, FoldOptions { each: true })
    }

    #[test]
    fn test_fold_the_whole_figure() {
        assert_eq!(
            fold_all("C2 E2 G2 Bb2", ("E2", "G3")),
            words("C3 E3 G3 Bb3")
        );
        assert_eq!(fold_all("C5 E5 G5", ("C3", "C5")), words("C4 E4 G4"));
        // already in the range: it doesn't move
        assert_eq!(fold_all("E3 G3", ("C3", "C5")), words("E3 G3"));
        // the fewest octaves
        assert_eq!(fold_all("C1 E1", ("C3", "C6")), words("C3 E3"));
        assert_eq!(fold_all("C7 E7", ("C3", "C6")), words("C5 E5"));
        // too wide: the lowest note in the lowest octave at or above low
        assert_eq!(fold_all("C2 E4", ("E2", "G3")), words("C3 E5"));
        // the spelling is kept
        assert_eq!(fold_all("Cb1 E#1", ("C2", "C4")), words("Cb3 E#3"));
    }

    #[test]
    fn test_fold_each_note() {
        assert_eq!(
            fold_each("C2 E2 G2 Bb2", ("E2", "G3")),
            words("C3 E2 G2 Bb2")
        );
        assert_eq!(fold_each("C1 G5 E3", ("C3", "C4")), words("C3 G3 E3"));
        // a range under an octave: the octave nearest the range
        assert_eq!(fold_each("C4 F#4 A4", ("D4", "G4")), words("C4 F#4 A4"));
        assert_eq!(fold_each("C5 A2", ("D4", "G4")), words("C4 A4"));
        // a tie goes up
        assert_eq!(fold_each("C4", ("D4", "Bb4")), ["C5"]);
        // each: false is the whole figure
        assert_eq!(fold_all("C2 E2", ("E2", "G3")), words("C3 E3"));
    }

    #[test]
    fn test_fold_pitch_classes() {
        // the lowest octave at or above low
        assert_eq!(fold_all("D G C", ("E2", "D3")), words("D3 G2 C3"));
        assert_eq!(fold_all("E", ("E2", "D3")), ["E2"]);
        assert_eq!(fold_each("Cb F#", ("C3", "C5")), words("Cb4 F#3"));
        // a range under an octave: the nearest octave (ties go up)
        assert_eq!(fold_all("C A", ("D4", "G4")), words("C4 A4"));
        // with notes: the notes move together, the pitch classes on their own
        assert_eq!(fold_all("C2 E2 G", ("E2", "G3")), words("C3 E3 G2"));
        assert_eq!(fold_each("C2 E2 G", ("E2", "G3")), words("C3 E2 G2"));
    }

    #[test]
    fn test_fold_invalid() {
        let default = FoldOptions::default();
        assert!(fold(&[], ("C3", "C4"), default).is_empty());
        assert!(fold(&["x"], ("C3", "C4"), default).is_empty());
        assert!(fold(&["C4", "x"], ("C3", "C4"), default).is_empty());
        assert!(fold(&["C4"], ("C4", "C3"), default).is_empty());
        assert!(fold(&["C4"], ("C", "C4"), default).is_empty());
        assert!(fold(&["C4"], ("C3", "x"), default).is_empty());
        assert_eq!(fold(&["C4"], ("C3", "C5"), default), ["C4"]);
    }

    fn near(note: &str, reference: &str) -> String {
        nearest(note, reference, NearestOptions::default())
    }

    fn near_dir(note: &str, reference: &str, direction: NearestDirection) -> String {
        let options = NearestOptions {
            direction,
            ..Default::default()
        };
        nearest(note, reference, options)
    }

    fn near_in(
        note: &str,
        reference: &str,
        range: (&str, &str),
        direction: NearestDirection,
    ) -> String {
        let options = NearestOptions {
            direction,
            range: Some((range.0.into(), range.1.into())),
        };
        nearest(note, reference, options)
    }

    #[test]
    fn test_nearest_octave() {
        assert_eq!(near("Eb", "C3"), "Eb3");
        assert_eq!(near("A", "C3"), "A2");
        assert_eq!(near("C", "C3"), "C3");
        // a tritone either way goes up
        assert_eq!(near("F#", "C3"), "F#3");
        assert_eq!(near("Gb", "C3"), "Gb3");
    }

    #[test]
    fn test_nearest_up_and_down_are_strict() {
        use NearestDirection::*;
        assert_eq!(near_dir("A", "C3", Up), "A3");
        assert_eq!(near_dir("E", "C3", Down), "E2");
        assert_eq!(near_dir("C", "C3", Up), "C4");
        assert_eq!(near_dir("C", "C3", Down), "C2");
    }

    #[test]
    fn test_nearest_keeps_the_spelling() {
        assert_eq!(near("Eb4", "C3"), "Eb3");
        assert_eq!(near("D#", "C3"), "D#3");
        assert_eq!(near("Cb", "C3"), "Cb3");
        assert_eq!(near("B#", "C3"), "B#2");
        assert_eq!(near("Fx", "E3"), "F##3");
    }

    #[test]
    fn test_nearest_in_a_range() {
        use NearestDirection::*;
        assert_eq!(near_in("G", "F1", ("E1", "G3"), Nearest), "G1");
        // no D below F1 in the range: the nearest in the range
        assert_eq!(near_in("D", "F1", ("E1", "G3"), Down), "D2");
        assert_eq!(near_in("A", "F3", ("E1", "G3"), Up), "A2");
        assert_eq!(near_in("E", "C3", ("E5", "G6"), Nearest), "E5");
        // ends included
        assert_eq!(near_in("E", "F1", ("E1", "G3"), Nearest), "E1");
        // no octave of the note in the range
        assert_eq!(near_in("C", "C3", ("D3", "E3"), Nearest), "");
    }

    #[test]
    fn test_nearest_line() {
        let mut line = vec![String::from("C3")];
        for pc in ["E", "G", "B", "D", "F", "A"] {
            let next = near(pc, line.last().unwrap());
            line.push(next);
        }
        assert_eq!(line, words("C3 E3 G3 B3 D4 F4 A4"));
    }

    #[test]
    fn test_nearest_every_pitch_class_from_every_reference() {
        let height = |n: &str| get(n).unwrap().height;
        let pcs = words("C C# Db D D# Eb E F F# Gb G G# Ab A A# Bb B Cb B# E# Fb");
        for reference in words("C3 C#3 Eb3 F#3 G3 B2 Cb3 B#2 A1") {
            let r = height(reference);
            for pc in &pcs {
                let near = near(pc, reference);
                let up = near_dir(pc, reference, NearestDirection::Up);
                let down = near_dir(pc, reference, NearestDirection::Down);
                for result in [&near, &up, &down] {
                    assert_eq!(pitch_class(result.as_str()), *pc, "{pc} near {reference}");
                }
                let d = height(&near) - r;
                assert!(-6 < d && d <= 6, "{pc} near {reference}: {near}");
                assert!((1..=12).contains(&(height(&up) - r)), "{pc} up {reference}");
                assert!(
                    (1..=12).contains(&(r - height(&down))),
                    "{pc} down {reference}"
                );
            }
        }
    }

    #[test]
    fn test_nearest_invalid() {
        assert_eq!(near("X", "C3"), "");
        assert_eq!(near("C", "C"), "");
        assert_eq!(near("C", "X"), "");
        use NearestDirection::*;
        assert_eq!(near_in("C", "C3", ("C4", "C3"), Nearest), "");
        assert_eq!(near_in("C", "C3", ("C", "C4"), Nearest), "");
    }

    #[test]
    fn test_nearest_direction_display() {
        assert_eq!(NearestDirection::Nearest.to_string(), "nearest");
        assert_eq!(NearestDirection::Up.to_string(), "up");
        assert_eq!(NearestDirection::Down.to_string(), "down");
    }

    #[test]
    fn test_transpose() {
        assert_eq!(transpose("A4", "3M"), "C#5");
        assert_eq!(tr("A4", "3M"), "C#5");
    }

    #[test]
    fn test_transpose_from() {
        assert_eq!(transpose_from("C4")("5P"), "G4");
        let f = transpose_from("C");
        assert_eq!(
            ["1P", "3M", "5P"].map(&f),
            ["C", "E", "G"].map(String::from)
        );
    }

    #[test]
    fn test_transpose_by() {
        assert_eq!(transpose_by("5P")("C4"), "G4");
        let f = transpose_by("5P");
        assert_eq!(
            ["C", "D", "E"].map(&f),
            ["G", "A", "B"].map(String::from)
        );
    }

    #[test]
    fn test_enharmonic() {
        assert_eq!(enharmonic("C#", None), "Db");
        assert_eq!(enharmonic("C##", None), "D");
        assert_eq!(enharmonic("C###", None), "Eb");
        assert_eq!(enharmonic("B#4", None), "C5");
        assert_eq!(
            map_words("C## C### F##4 Gbbb5 B#4 Cbb4", |n| enharmonic(n, None)),
            words("D Eb G4 E5 C5 A#3")
        );
        assert_eq!(enharmonic("x", None), "");
        assert_eq!(enharmonic("F2", Some("E#")), "E#2");
        assert_eq!(enharmonic("B2", Some("Cb")), "Cb3");
        assert_eq!(enharmonic("C2", Some("B#")), "B#1");
        assert_eq!(enharmonic("F2", Some("Eb")), "");
    }

    #[test]
    fn test_transpose_fifths() {
        assert_eq!(transpose_fifths("G4", 3), "E6");
        assert_eq!(transpose_fifths("G", 3), "E");
        let ns: Vec<String> = (0..=5).map(|n| transpose_fifths("C2", n)).collect();
        assert_eq!(ns, words("C2 G2 D3 A3 E4 B4"));
        let sharps: Vec<String> = (0..=6).map(|n| transpose_fifths("F#", n)).collect();
        assert_eq!(sharps, words("F# C# G# D# A# E# B#"));
        let flats: Vec<String> = [0, -1, -2, -3, -4, -5, -6]
            .iter()
            .map(|&n| transpose_fifths("Bb", n))
            .collect();
        assert_eq!(flats, words("Bb Eb Ab Db Gb Cb Fb"));
    }

    #[test]
    fn test_transpose_octaves() {
        let up: Vec<String> = (0..=4).map(|o| transpose_octaves("C4", o)).collect();
        assert_eq!(up.join(" "), "C4 C5 C6 C7 C8");
        let down: Vec<String> = [-1, -2, -3, -4, -5]
            .iter()
            .map(|&o| transpose_octaves("C4", o))
            .collect();
        assert_eq!(down.join(" "), "C3 C2 C1 C0 C-1");
    }

    #[test]
    fn test_from_freq() {
        assert_eq!(from_freq(440.0), "A4");
        assert_eq!(from_freq(444.0), "A4");
        assert_eq!(from_freq(470.0), "Bb4");
        assert_eq!(from_freq_sharps(470.0), "A#4");
        assert_eq!(from_freq(0.0), "");
        assert_eq!(from_freq(f32::NAN), "");
    }
}
