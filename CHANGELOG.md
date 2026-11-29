# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html), for results as well
as for the Rust API. A minor version only adds or deprecates items and accepts input that used
to be invalid; a patch version only fixes panics. Anything that changes a valid result (a
spelling, a chord name, a ranking, a bug fix included) or removes or changes an item waits for
the next major version.

## [Unreleased]

## [1.3.0] - 2026-11-29

### Added

- `chord::get` and `chord::get_chord` read a symbol that isn't listed but is a listed type
  followed by alteration tokens, bare or in parentheses: `Cm7b5b9`, `C7(b9,#9)`, `C7(no3)`, `Cdim(maj7)`,
  `C(add9)`, `Cmaj7sus4`, `C7sus2`. `Co9` and `Cdim11` are diminished ninth and eleventh chords
  (`Co9` is `C Eb Gb Bbb D`), and qualifiers can be separated by spaces (`Cm7 b9` is `Cm7b9`).
  These were `None`. A composed symbol is kept as written, and a composed type without a long
  name is named by its symbol (`Cm7b5b9`). The functions that take a chord name
  (`chord::notes`, `chord::chord_scales`, `chord::degrees`, `voicing_dictionary::lookup`, …)
  accept them too.
- `chord::get("N.C.")` (also `NC`, `n.c.`) is "no chord": a `Chord` of kind `no chord` with
  symbol `N.C.`, no notes and no intervals (was `None`).
- `Chord::family` and `Chord::complexity`, computed from the chord type (`None` for `N.C.`).
- `roman_numeral::get` reads applied chords: `V7/V` is the `2M` degree, with chord type `7` and
  the new `RomanNumeral::of` `V`; they can nest (`V/V/V` is `6M`). It also reads chord types
  that contain an `i` or a `v` (`viidim7`, `iimin7`). These were `None`, and
  `roman_numeral::tokenize` gave empty strings for them.
- `roman_numeral::tokenize_applied`: `(name, acc, roman, chord_type, of)`.
- `progression::from_roman_numerals` builds applied chords and numerals with an `i` or a `v` in
  the chord type, which gave `""`: `V7/V` is `D7`, `V7(b9)/V` is `D7(b9)`, `viidim7` is `Bdim7`,
  `Idim/E` is `Cdim/E`. In those, a lowercase numeral is minor when its chord type has a minor
  form (`ii/V` is `Am`, `viio7/V` is `F#o7`), and an unknown chord type gives `""`.

## [1.2.0] - 2026-11-29

### Added

- `chord_type::ChordFamily` (`Major`, `Minor`, `Dominant`, `HalfDiminished`, `Diminished`,
  `Augmented`, `Suspended`, `Power`), with `chord_type::family` for a list of intervals and
  `ChordType::family`. `m7b5` is `HalfDiminished`, and the `10m` of `quartal` makes it `Minor`.
- `chord_type::complexity` and `ChordType::complexity`: how far a chord is from a plain triad,
  counting each pitch class beyond three and each interval spelled outside the seven-step window
  of the line of fifths that holds most of them. `m` is 0, `maj7` is 1, `7b9` is 4.
- `ScaleType::family` and `ScaleType::degree`: the parent scale a scale type is a mode of
  (`dorian` is the 2nd degree of `major`, `ritusen` the 4th of `major pentatonic`) and its
  position in that family. Both are `None` for a scale that is no mode of a listed family
  (`chromatic`).

## [1.1.0] - 2026-11-28

### Added

- `interval::consonance` and `interval::is_consonant`, with `interval::Consonance`
  (`Perfect`, `Imperfect`, `Dissonant`) and `interval::ConsonanceOptions` (`consonant_fourth`).
- `note::fold` and `note::FoldOptions`: move notes by octaves into a range, as a whole figure or
  each on its own (`each`).
- `note::nearest`, `note::NearestOptions` and `note::NearestDirection`: the octave of a note
  nearest a reference note, optionally only up or down and within a range.
- `midi::is_midi`.
- Intervals take any number of augmented or diminished qualities, up to 255, in both notations:
  `4AAAAA`, `ddd5`, `AAA5`. `interval::add("4AAAA", "1A")` is `4AAAAA` (was `None`), and
  `note::distance` and `note::transpose` give a name where they gave `""`.

### Fixed

- `interval::get` returns `None` for interval number 0 (`0P`, `P0`) instead of panicking, and so
  do the functions that take an interval name.
- `interval::get` returns `None`, instead of panicking, for an interval number that doesn't fit
  in an `i32` or spans more semitones than an `i32` holds. `interval::transpose_fifths` returns
  `None` when the result is too large.

## [1.0.0] - 2026-11-28

### Added

- Initial release: a Rust port of [tonal](https://github.com/tonaljs/tonal) 6.4.3. It has
  modules for notes, intervals, chords (types, detection), scales (types, modes), keys, MIDI,
  pitch-class sets, roman numerals, progressions, voicings (dictionaries, voice leading), ranges,
  collections, duration values, rhythm patterns, time signatures, and ABC and scientific
  notation.
- An optional `random` feature for the random rhythm patterns.
