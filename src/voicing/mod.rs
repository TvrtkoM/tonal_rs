//! Generate chord voicings and describe them.
//!
//! A voicing is a list of notes with octave, from the bottom.
//!
//! [`search`] returns every voicing of a chord that fits within a note range,
//! using a [`VoicingDictionary`](crate::voicing_dictionary::VoicingDictionary).
//! [`get`] picks one voicing (optionally via voice leading from a previous
//! voicing) and [`sequence`] voices a whole progression. [`get_default`] uses
//! sensible defaults.
//!
//! Voicings can also be described and reshaped by their spacing:
//!
//! - [`analyze`] tells the notes, the span, the chord steps between neighbour
//!   voices and the named spacing ([`VoicingSpacing`]) of a voicing.
//! - [`invert`] and [`drop`] reshape a voicing without leaving its notes.
//! - [`steps`] reads a voicing by position, so a note pattern plays over it.
//! - [`templates`] lists the names of the voicing templates, such as
//!   `"rootless"` and `"so-what"`.

mod dictionary;
mod notes;
mod spacing;
mod templates;

pub use dictionary::{DEFAULT_RANGE, get, get_default, search, sequence};
pub use notes::{analyze, drop, invert, steps};
pub use templates::templates;

use std::fmt;
use std::str::FromStr;

use crate::error::TonalParseError;

/// A range of notes, from the lowest to the highest.
///
/// ```rust
/// use tonal_rs::voicing::NoteRange;
/// let range: NoteRange = ("C3".to_string(), "C5".to_string());
/// assert_eq!(range.0, "C3");
/// ```
pub type NoteRange = (String, String);

/// A named spacing of a voicing, or the chord steps between neighbour voices.
///
/// Chord steps are counted along the voicing's own pitch classes.
///
/// - `Close`: each voice one chord step above the one below (`C4 E4 G4 B4`)
/// - `Open`: each voice two chord steps above (`C4 G4 E5`)
/// - `Drop2`, `Drop3`: a close voicing with the 2nd or 3rd voice from the top
///   an octave lower (`G3 C4 E4 B4`, `E3 C4 G4 B4`)
/// - `Drop24`: the 2nd and 4th voices from the top an octave lower
/// - `Spread`: the root at the bottom, then a wide interval (a 5th, 7th or
///   10th, or a 3rd followed by a 4th or more), then intervals from a minor
///   2nd to a major 6th; more than an octave in all
/// - `Block`: close voicing under the top note, with the top note doubled an
///   octave lower at the bottom
/// - `Steps`: the chord steps between each pair of neighbour voices
///
/// The named variants display and parse as tonal's names (`"close"`, `"open"`,
/// `"drop2"`, `"drop3"`, `"drop24"`, `"spread"`, `"block"`). `Steps` displays as
/// its numbers separated by commas, and has no name to parse.
///
/// ```rust
/// use tonal_rs::voicing::VoicingSpacing;
/// assert_eq!("drop24".parse::<VoicingSpacing>(), Ok(VoicingSpacing::Drop24));
/// assert_eq!(VoicingSpacing::Drop2.to_string(), "drop2");
/// assert_eq!(VoicingSpacing::Steps(vec![2, 1, 2]).to_string(), "2,1,2");
/// assert!("wide".parse::<VoicingSpacing>().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingSpacing {
    /// Each voice one chord step above the one below.
    Close,
    /// Each voice two chord steps above the one below.
    Open,
    /// A close voicing with the 2nd voice from the top an octave lower.
    Drop2,
    /// A close voicing with the 3rd voice from the top an octave lower.
    Drop3,
    /// A close voicing with the 2nd and 4th voices from the top an octave lower.
    Drop24,
    /// The root at the bottom, a wide interval, then smaller ones.
    Spread,
    /// Close voicing under the top note, which is doubled an octave lower.
    Block,
    /// The chord steps between each pair of neighbour voices.
    Steps(Vec<u32>),
}

impl fmt::Display for VoicingSpacing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Close => f.write_str("close"),
            Self::Open => f.write_str("open"),
            Self::Drop2 => f.write_str("drop2"),
            Self::Drop3 => f.write_str("drop3"),
            Self::Drop24 => f.write_str("drop24"),
            Self::Spread => f.write_str("spread"),
            Self::Block => f.write_str("block"),
            Self::Steps(steps) => {
                for (i, step) in steps.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{step}")?;
                }
                Ok(())
            }
        }
    }
}

impl FromStr for VoicingSpacing {
    type Err = TonalParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "close" => Ok(Self::Close),
            "open" => Ok(Self::Open),
            "drop2" => Ok(Self::Drop2),
            "drop3" => Ok(Self::Drop3),
            "drop24" => Ok(Self::Drop24),
            "spread" => Ok(Self::Spread),
            "block" => Ok(Self::Block),
            _ => Err(TonalParseError {
                entity: "voicing spacing".to_string(),
                input: s.to_string(),
            }),
        }
    }
}

/// What [`analyze`] tells about a voicing.
///
/// ```rust
/// use tonal_rs::voicing::{self, VoicingSpacing};
/// let a = voicing::analyze(&["G3", "C4", "E4", "B4"], Some("Cmaj7")).unwrap();
/// assert_eq!(a.bass, "G3");
/// assert_eq!(a.spacing, Some(VoicingSpacing::Drop2));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct VoicingAnalysis {
    /// The notes, from the bottom.
    pub notes: Vec<String>,
    /// The lowest note.
    pub bass: String,
    /// The highest note.
    pub top: String,
    /// The interval from the lowest to the highest note.
    pub span: String,
    /// The chord steps between neighbour voices (1 is close position).
    pub steps: Vec<u32>,
    /// The first named spacing that fits (block, close, open, drop2, drop3,
    /// drop24, spread), if any. It is never [`VoicingSpacing::Steps`].
    pub spacing: Option<VoicingSpacing>,
    /// With a chord: the chord degree of each note, from the bottom.
    pub degrees: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_names_round_trip() {
        for name in [
            "close", "open", "drop2", "drop3", "drop24", "spread", "block",
        ] {
            assert_eq!(name.parse::<VoicingSpacing>().unwrap().to_string(), name);
        }
        let err = "Close".parse::<VoicingSpacing>().unwrap_err();
        assert_eq!(err.input, "Close");
        assert!("".parse::<VoicingSpacing>().is_err());
        assert_eq!(VoicingSpacing::Steps(vec![]).to_string(), "");
    }

    #[test]
    fn acceptance() {
        let names = templates();
        for name in ["shell", "guide-tones", "rootless", "so-what"] {
            assert!(names.contains(&name));
        }
        assert_eq!(
            analyze(&["C4", "E4", "G4"], None).unwrap().spacing,
            Some(VoicingSpacing::Close)
        );
    }
}
