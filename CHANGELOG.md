# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html), for results as well
as for the Rust API. A minor version only adds or deprecates items and accepts input that used
to be invalid; a patch version only fixes panics. Anything that changes a valid result (a
spelling, a chord name, a ranking, a bug fix included) or removes or changes an item waits for
the next major version.

## [Unreleased]

### Added

- `interval::pitch_class` (`-3M` → `6m`), `interval::negate` (`3M` → `-3M`), `interval::abs`
  (`-3M` → `3M`) and `interval::multiply` (`multiply("2M", 3)` → `4A`).

### Changed

- **Breaking** `note::distance` (also `interval::dist` and `pitch_distance::distance`): the
  written letters decide the interval number and direction. `distance("C4", "B#3")` is `-2d`
  (was `7A`) and `B#3` to `Cb4` is `2dd`. A unison takes its direction from the sound: `C4` to
  `Cb4` is `-1A`.
- **Breaking** `note::distance` between pitch classes is a simple interval ascending by letter:
  `C` to `Cb` is `1d`, `C#` to `Dbb` is `2dd`, `Cbb` to `A#` is `6AAA`.
- **Breaking** `interval::add`, `interval::subtract` and `interval::transpose_fifths` follow the
  same letter rule: `subtract("2d", "1A")` is `2dd` (was `-7AA`), `subtract("1P", "1A")` is
  `-1A`.
- **Breaking** `interval::simplify` keeps the octave: `15P` → `8P` (was `1P`). The `simple`
  field of `Interval::parts()` changes the same way.
- **Breaking** `interval::invert` simplifies compound intervals first and swaps unison and
  octave: `9M` → `7m` (was `14m`), `1P` → `8P` (was `1P`), `8P` → `1P` (was `8P`).
- **Breaking** `note::simplify` keeps the octave outside the MIDI range: `C10` stays `C10` (was
  `C`), `B#9` → `C10`.
- **Breaking** `note::sorted_uniq_names` removes every duplicate, not only adjacent ones:
  `["C4", "B#3", "C4"]` → `["C4", "B#3"]`.
- **Breaking** Unisons, fourths, fifths and octaves can't be major or minor: `interval::get("5m")`
  and `interval::get("4M")` are `None`, and `note::transpose("C4", "5m")` is `""` (was `G4`).
- **Breaking** A minus sign without octave is not a note: `note::name("C-")` is `""` (was `C`),
  and `notation_scientific::parse("C-")` is `None`.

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
