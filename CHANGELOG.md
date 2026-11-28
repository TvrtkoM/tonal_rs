# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html), for results as well
as for the Rust API: a minor version only adds items and accepts input that used to be invalid,
and a patch version only fixes panics and wrong results nobody could rely on. Anything that
changes a valid result (a spelling, a chord name, a ranking) or removes or changes an item waits
for the next major version.

## [Unreleased]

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
