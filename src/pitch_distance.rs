//! Distance and transposition — the arithmetic linking notes and intervals.
//!
//! [`distance`] returns the interval between two notes; [`transpose`] moves a
//! note by an interval. Both operate through coordinates on the line of fifths,
//! so enharmonic spelling is preserved. These are re-exported by the
//! [`note`](crate::note) and [`interval`](crate::interval) modules.

use crate::{
    pitch::{Fifths, Named, NoteCoordinates, Octaves, Pitch, PitchCoordinates},
    pitch_interval::{IntoInterval, coord_to_interval, pitch_class_interval},
    pitch_note::IntoNote,
};

/// Get the interval between two notes.
///
/// The written letters decide the interval number and its direction, even
/// when the sound goes the other way: `C4` to `B#3` is `-2d` and `B#3` to
/// `Cb4` is `2dd`. Only a unison takes its direction from the sound: `C4` to
/// `Cb4` is `-1A`.
///
/// If either note is a pitch class, the distance is between pitch classes: a
/// simple interval, ascending by letter (`C#` to `Dbb` is `2dd`, `C` to `Cb`
/// is `1d`). Returns an empty string if either note is invalid.
///
/// ```rust
/// use tonal_rs::pitch_distance::distance;
/// assert_eq!(distance("C4", "G4"), "5P");
/// assert_eq!(distance("G4", "C4"), "-5P");
/// assert_eq!(distance("C4", "B#3"), "-2d");
/// assert_eq!(distance("C", "Cb"), "1d");
/// assert_eq!(distance("one", "two"), "");
/// ```
pub fn distance<F: IntoNote, T: IntoNote>(from_note: F, to_note: T) -> String {
    let (Some(from), Some(to)) = (from_note.into_note(), to_note.into_note()) else {
        return String::new();
    };

    let (from_fifth, from_oct, _) = (&from.coord).into();
    let (to_fifth, to_oct, _) = (&to.coord).into();

    let fifths = to_fifth - from_fifth;

    let interval = match (from_oct, to_oct) {
        (Some(fo), Some(to)) => coord_to_interval(
            &PitchCoordinates::Note(NoteCoordinates(fifths, to - fo)),
            false,
        ),
        _ => pitch_class_interval(fifths),
    };
    interval.map(|i| i.name).unwrap_or_default()
}

/// Transpose a note by an interval.
///
/// Returns an empty string if either argument is invalid.
///
/// ```rust
/// use tonal_rs::pitch_distance::transpose;
/// assert_eq!(transpose("C4", "5P"), "G4");
/// assert_eq!(transpose("D", "3M"), "F#");
/// ```
pub fn transpose<N: IntoNote, I: IntoInterval>(note: N, interval: I) -> String {
    let interval = interval.into_interval();
    match interval {
        Some(i) => transpose_with_coord(note, i.coord()),
        None => String::new(),
    }
}

/// Transpose a note by raw `(fifths, octaves)` coordinates.
///
/// The building block behind [`transpose`] and the fifths/octave transposers in
/// the [`note`](crate::note) module. Returns an empty string for an invalid
/// note.
///
/// ```rust
/// use tonal_rs::pitch_distance::transpose_with_coord;
/// assert_eq!(transpose_with_coord("C4", (1, 0)), "G4");
/// assert_eq!(transpose_with_coord("C4", (0, 1)), "C5");
/// ```
pub fn transpose_with_coord<N: IntoNote, C: Into<(Fifths, Octaves)>>(note: N, coord: C) -> String {
    let (fifths, octaves) = coord.into();
    let Some(note) = note.into_note() else {
        return String::new();
    };
    let (note_fifths, note_oct, _) = (&note.coord).into();
    let tr: PitchCoordinates = if let Some(note_oct) = note_oct {
        (note_fifths + fifths, Some(note_oct + octaves), None).into()
    } else {
        (note_fifths + fifths, None, None).into()
    };
    let pitch: Pitch = (&tr).into();
    if let Some(note) = (&pitch).into_note() {
        note.name().into_owned()
    } else {
        String::new()
    }
}

pub(crate) fn tonic_intervals_transposer(
    intervals: Vec<String>,
    tonic: Option<String>,
) -> impl Fn(i32) -> String {
    let len = intervals.len() as i32;
    move |normalized: i32| -> String {
        let Some(tonic) = tonic.as_deref() else {
            return String::new();
        };
        let index = normalized.rem_euclid(len) as usize;
        let octaves = normalized.div_euclid(len);
        let root = transpose_with_coord(tonic, (0, octaves));
        transpose(root.as_str(), intervals[index].as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // distance(from, n) for each space-separated name, rejoined.
    fn all_from(from: &str, names: &str) -> String {
        names
            .split(' ')
            .map(|n| distance(from, n))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn test_interval_between_notes() {
        assert_eq!(all_from("C3", "C3 e3 e4 c2 e2"), "1P 3M 10M -8P -6m");
    }

    #[test]
    fn test_unison_edge_case_243() {
        assert_eq!(distance("Db4", "C#5"), "7A");
        assert_eq!(distance("Db4", "C#4"), "-2d");
        assert_eq!(distance("Db", "C#"), "7A");
        assert_eq!(distance("C#", "Db"), "2d");
    }

    #[test]
    fn test_adjacent_octaves_428() {
        assert_eq!(distance("B#4", "C4"), "-7A");
        assert_eq!(distance("B#4", "C6"), "9d");
        assert_eq!(distance("B#4", "C5"), "2d");
        assert_eq!(distance("B##4", "C#5"), "2d");
        assert_eq!(distance("B#5", "C6"), "2d");
    }

    #[test]
    fn test_descending_across_the_octave_line_514() {
        assert_eq!(distance("C4", "B#3"), "-2d");
        assert_eq!(distance("Cb4", "B3"), "-2d");
        assert_eq!(distance("Cbb4", "A#3"), "-3ddd");
        assert_eq!(distance("B#3", "C4"), "2d");
        assert_eq!(distance("C4", "B#4"), "7A");
        assert_eq!(transpose("C4", distance("C4", "B#3").as_str()), "B#3");
    }

    #[test]
    fn test_letters_decide_the_direction() {
        assert_eq!(distance("C4", "B##3"), "-2dd");
        assert_eq!(distance("Cb4", "B#3"), "-2dd");
        assert_eq!(distance("B#3", "Cb4"), "2dd");
        assert_eq!(distance("C#4", "Dbb4"), "2dd");
        assert_eq!(distance("C10", "B#9"), "-2d");
        assert_eq!(distance("Cb-1", "B-2"), "-2d");
    }

    #[test]
    fn test_unison_direction_from_the_sound() {
        assert_eq!(distance("C4", "C#4"), "1A");
        assert_eq!(distance("C4", "Cb4"), "-1A");
    }

    #[test]
    fn test_pitch_classes_simple_ascending_by_letter() {
        assert_eq!(distance("C#", "Dbb"), "2dd");
        assert_eq!(distance("Cbb", "A#"), "6AAA");
        assert_eq!(distance("C", "Cb"), "1d");
        assert_eq!(distance("C#", "C"), "1d");
    }

    #[test]
    fn test_pitch_classes_always_ascending() {
        assert_eq!(distance("C", "D"), "2M");
        assert_eq!(all_from("C", "c d e f g a b"), "1P 2M 3M 4P 5P 6M 7M");
        assert_eq!(all_from("G", "c d e f g a b"), "4P 5P 6M 7m 1P 2M 3M");
    }

    #[test]
    fn test_pitch_class_distance_is_between_pitch_classes() {
        assert_eq!(distance("C", "C2"), "1P");
        assert_eq!(distance("C2", "C"), "1P");
    }

    #[test]
    fn test_notes_must_be_valid() {
        assert_eq!(distance("one", "two"), "");
    }

    // transpose is new here too; cover the index.ts doc examples.
    #[test]
    fn test_transpose() {
        assert_eq!(transpose("d3", "3M"), "F#3");
        assert_eq!(transpose("D", "3M"), "F#");
        assert_eq!(transpose("C4", "5P"), "G4");
        assert_eq!(transpose("x", "3M"), "");
        // a perfectable number can't be minor
        assert_eq!(transpose("C4", "5m"), "");
        let mapped: Vec<String> = ["C", "D", "E", "F", "G"]
            .iter()
            .map(|pc| transpose(*pc, "3M"))
            .collect();
        assert_eq!(mapped, ["E", "F#", "G#", "A", "B"]);
    }
}
