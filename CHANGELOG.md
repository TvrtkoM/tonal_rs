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
- `chord_detect::DetectOptions::missing_fifth` (a `bool`, `true` by default) and
  `chord_detect::DetectOptions::exclude`, a list of chord type names or aliases to leave out:
  `detect(["E", "G", "C"], DetectOptions { exclude: vec!["minor augmented".into()], .. })` is
  `["CM/E"]`.
- `chord::IntoChord::written_tonic`, a provided method: the tonic as written in
  `(tonic, type[, bass])` tokens, which `chord::steps` and `chord::degrees` start from.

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
- **Breaking** The chord dictionary is the one of tonal 6.18: `chord_type::all()` has 115
  entries (was 106) and `chord_type::names()` has 44 (was 36). New types: `maj11` (`major
  eleventh`), `maj7#9`, `mMaj11`, `mMaj13`, `mb6` (`minor flat sixth`), `m7b6`, `m9b6`, `Madd4`
  (`1P 3M 4P 5P`) and `7susadd3` (`1P 3M 4P 5P 7m`). `chord::get("Cmaj11")` is a chord (it was
  `None`), and `chord::extended("CMaj7")` now also lists `Cmaj7#9` and `Cmaj11`.
- **Breaking** Chord types whose first alias changes, which changes `chord::get(..).symbol` and
  the names `chord_detect::detect` returns: `mMaj7` (was `m/ma7`), so `detect(["C", "Eb", "G",
  "B"])` is `CmMaj7` (was `Cm/ma7`); `7b9sus4` (was `b9sus`); `quartal` (was `4`). The old
  symbols are still aliases, so `chord_type::get("m/ma7")` finds the same type.
- **Breaking** A `b5` in a chord symbol lowers the fifth, so these aliases are removed from the
  `#11` chord types: `chord_type::get("7b5b9")`, `"7b9b5"`, `"7b5b13"`, `"7b5#9"`, `"7#9b5"`,
  `"9b5b13"`, `"7b5b9b13"`, `"M6b5"` and `"6b5"` are `None` (they named `7b9#11`, `7#11b13`,
  `7#9#11`, `9#11b13`, `7b9b13#11` and `M6#11`, where the `#11` was an added note, not a
  replacement of the fifth).
- **Breaking** `m9b5` is `1P 3m 5d 7m 9M` (was `1P 2M 3m 5d 7m`, a second): `chord::get("Cm9b5")`
  has the notes `C Eb Gb Bb D` (was `C D Eb Gb Bb`). It gains the aliases `h9` and `ø9`, and its
  `ChordType::family` is still `HalfDiminished`.
- **Breaking** `7#5` is named `seventh augmented fifth` (it had no name), so
  `chord::get("C7#5").name` is `C seventh augmented fifth` (was `C`) and `chord_type::names()`
  lists it.
- **Breaking** Chord types gain aliases: `^13#11`, `maj7b5` and `^7b5` (`M7b5`), `-add4`
  (`madd4`), `madd2`, `-add9` and `-add2` (`madd9`), `o^7` (`oM7`), `7susb9` (`7b9sus4`) and
  `7susb9b13` (`7sus4b9b13`).
- **Breaking** The scale dictionary is the one of tonal 6.18: `scale_type::all()` has 110
  entries (was 92). `balinese` is an alias of the new name `neapolitan minor`:
  `scale_type::get("balinese").unwrap().name` is `neapolitan minor`, `scale_type::names()` no
  longer lists `balinese`, and `scale::get("C balinese")` is named `C neapolitan minor`.
- **Breaking** New scale types complete the modes of four families, so `ScaleType::family`
  and `ScaleType::degree` are `Some` for every mode. `harmonic major`: `dorian b5`, `phrygian
  b4`, `mixolydian b2` (alias `mixolydian b9`), `lydian augmented #2` (alias `lydian #2 #5`) and
  `locrian bb7`. `neapolitan major`: `lydian augmented dominant`, `locrian #2 b4` and `altered
  bb3`. `neapolitan minor`: `lydian #6`, `mixolydian augmented`, `aeolian #4`, `locrian
  dominant`, `ionian #2` and `ultralocrian bb3`. `double harmonic major`: `lydian #2 #6`,
  `ultraphrygian`, `ionian augmented #2` and `locrian bb3 bb7`. Scale detection and
  `chord::chord_scales` can now return them: `chord::chord_scales("C7b9", ..)` also lists
  `phrygian b4` and `mixolydian b2`, and `chord::chord_scale("C7#9b13", ..)` is `C phrygian
  b4` (was `C spanish heptatonic`).
- **Breaking** Scale types gain aliases: `lydian b3` (`lydian diminished`), `lydian augmented
  #6` (`leading whole tone`), `freygish` and `spanish gypsy` (`phrygian dominant`), `byzantine`
  and `gypsy major` (`double harmonic major`).
- **Breaking** `voicing_dictionary::LEFTHAND` (and `voicing_dictionary::all`) fixes three
  voicings that held a wrong note: `69` is `3M 5P 6M 9M` (was `3M 5P 6A 9M`, so `C69` had `A#`
  and now has `A`), `o7` is `1P 3m 5d 7d` and `5d 7d 8P 10m` (was `... 6M ...`, so `Co7` has
  `Bbb`, not `A`), and `7#11` is `7m 9M 11A 13M` (was `... 13A`).
  `voicing::get_default` returns the fixed notes.
- **Breaking** `chord::get` and `chord::get_chord` name a chord type without a long name by its
  symbol: `Cadd9` is named `Cadd9` (was `C `), as are `C2`, `C4` and `C7b9#9`, `Cadd9/E` is
  `Cadd9 over E` (was `C  over E`), and `add9` without tonic is `add9` (was `""`). No name has
  a leading or trailing space.
- **Breaking** With the `b5` aliases gone from the `#11` chord types, `chord::get("C7b5b9")` is a
  composed chord with a lowered fifth: `C E Gb Bb Db` (was `C E G Bb Db F#`), named `C7b5b9`
  (was `C `). The same goes for `C7b9b5`, `C7b5#9`, `C7#9b5`, `C7b5b13`, `C9b5b13`,
  `C7b5b9b13`, `C6b5` and `CM6b5`.
- **Breaking** `chord::steps` and `chord::degrees` keep the octave of a tonic given in tokens:
  `degrees(("C4", "M"), None)` gives `C4 E4 G4 C5` (was `C E G C`), and
  `steps(("C4", "aug"), None)(-1)` is `G#3` (was `G#`). A symbol (`"C4aug"`) has no octave.
- **Breaking** `chord_detect::detect` ranks and names chords as tonal does:
  - When every note has an octave, the lowest note is the bass, whatever the order:
    `detect(["A3", "C4", "F3"])` is `["FM", "Am#5/F"]` (was `["Am#5", "FM/A"]`). Without
    octaves the first note still is.
  - Unusual readings go after the inversions: `detect(["E", "G", "C"])` is `["CM/E", "Em#5"]`
    (was `["Em#5", "CM/E"]`), and `detect(["C", "F", "Bb", "Eb"])` is `["F7sus4/C",
    "Bbsus24/C", "Cquartal"]` (was `["C4", "F7sus4/C", "Bbsus24/C"]`).
  - Among names with the same notes and root, the one that spells the given notes goes first:
    `detect(["Eb", "G", "B", "D"])` starts with `Ebmaj7#5` (was `EbM7b6`).
  - A chord with a third and a seventh but no perfect fifth, with no name of its own, is named
    after the chord with the fifth, with `no5`: `detect(["C", "E", "B"])` is `["Cmaj7no5"]` and
    `detect(["D", "F", "C"])` is `["Dm7no5"]` (both were `[]`). Use `missing_fifth: false` to
    leave them out.
  - Every name parses back with `chord::get` to the same notes and bass.
- **Breaking** `chord_detect::DetectOptions` gains the fields `missing_fifth` (`true` in
  `DetectOptions::default()`) and `exclude` and is no longer `Copy`: build it with
  `DetectOptions { assume_perfect_fifth: true, ..Default::default() }`, and clone it to reuse
  it.
- **Breaking** `roman_numeral::tokenize` returns the 5-tuple `(name, acc, roman, chord_type, of)`
  (was a 4-tuple without `of`): take the fifth element too, or ignore it with `_`. `of` is an
  `Option<String>`, `None` when the numeral isn't applied (`"V7"`); the other four stay
  `String`s.
- **Breaking** `roman_numeral::tokenize_applied` (deprecated) returns the same tuple as
  `tokenize`: its fifth element `of` is an `Option<String>` (was a `String`, `""` when the numeral
  isn't applied).
- **Breaking** `roman_numeral::RomanNumeralParts` gains `pub of: Option<&str>`, the degree an
  applied chord is built on, `None` when the numeral isn't applied: a struct literal or an
  exhaustive pattern of it needs the field (or `..`). `RomanNumeral::of()` returns
  `Option<&str>` the same way.
- **Breaking** `progression::from_roman_numerals` makes a lowercase numeral a minor chord:
  `ii` is `Dm` (was `D`), `ii7` is `Dm7` (was `D7`), `iimaj7` is `DmMaj7` (was `Dmaj7`), `i/Eb`
  is `Cm/Eb` (was `C/Eb`), and in Eb `I V7/ii ii V7 I` is `Eb C7 Fm Bb7 Eb` (was `... F ...`). A
  chord type with its own quality is kept (`viio7` is `Bo7`, `ii+` is `D+`), and every spelling
  of a chord type gives the same chord (`iimaj7`, `iiM7` and `ii^7` are minor-major sevenths).
- **Breaking** `progression::from_roman_numerals` gives `""` for a numeral whose chord type isn't
  a chord type, listed or composed: `V65`, `It6`, `VIIb5`, `bIIImaj4`, `I/b3`, `V7/`, `V7/x`
  (were `G65`, `Ct6`, `Bb5`, `Ebmaj4`, `C/b3`, `G7/`, `G7/x`), and `INC` (was `CNC`). An empty
  tonic gives `""` too: `from_roman_numerals("", ["V7"])` is `[""]` (was `["7"]`).
- **Breaking** `chord::chord_scales` takes a `chord::ChordScaleOptions` (`key`, `tensions`) and
  ranks the scales in `key` when one is given: write `chord_scales("C7b9", Default::default())`
  for the order of the scale dictionary, and `chord_scales("D7", ChordScaleOptions { key:
  Some("C major".into()), ..Default::default() })` to rank them.
- **Breaking** `scale::tokenize` reads the type after the first space, also when the tonic's name
  is longer than the text it was read from: `tokenize("Cx major")` is `("C##", "major")` (was
  `("C##", "ajor")`). `scale::get("Cx  major")` and `scale::get("Cx xmajor")` are `None` (were
  `C## major`).
- **Breaking** `scale::chords` names the stacked chords with the chord types and the
  `chord_detect::detect` of tonal 6.18, which prefers the type that spells the notes:
  `C melodic minor` with `size: 4` is `CmMaj7 Dm7 Ebmaj7#5 F7 G7 Am7b5 Bm7b5` (was
  `"" Dm7 EbM7b6 ...`), `C harmonic minor` starts `CmMaj7 Dm7b5 Ebmaj7#5` (was `"" Dm7b5
  EbM7b6`), `C harmonic major` is `Cmaj7 Dm7b5 Em7 FmMaj7 G7 Abmaj7#5 Bdim7` (was `... ""
  ... AbM7b6 ...`), and the fourths `D G C F` are `Dquartal` (was `D4`).
- **Breaking** `scale::scale_chords` and `scale::chords` with `all` list the new chord types and
  use the new first symbols: `scale_chords("major")` gains `Madd4` and `maj11`, and degree 7 of
  `C major` with `all` is `Bdim Bm7b5 Bm7#5 Bmb6b9 Bquartal Bm#5 B7#5sus4` (`Bquartal` was
  `B4`).
- **Breaking** `scale::mode_names` lists the new modes, seven for each seven-note family:
  `mode_names("C harmonic major")` is `C harmonic major`, `D dorian b5`, `E phrygian b4`,
  `F lydian diminished`, `G mixolydian b2`, `Ab lydian augmented #2`, `B locrian bb7`.
- **Breaking** `scale::scale_notes` removes every duplicate: `scale_notes(&["C4", "B#3", "C5",
  "E4"])` is `C B# E` (was `C B# C E`).
- **Breaking** `key::major_key` and `key::minor_key`: `secondary_dominant_supertonics` holds the
  m7b5 before a minor or diminished target and the m7 before a major one (it was the other way
  round): C major is `- Em7b5 F#m7b5 Gm7 Am7 Bm7b5 -` (was `- Em7 F#m7 Gm7b5 Am7b5 Bm7 -`;
  `-` is a degree without a chord, `None`).
- **Breaking** `key::major_key` and `key::minor_key`: `substitute_dominants` are spelled as
  `chord::tritone_substitute` spells them, without double flats or `Cb`/`Fb` roots: Eb major is
  `- Gb7 Ab7 A7 B7 Db7 -` (was `- Gb7 Ab7 Bbb7 Cb7 Db7 -`).
- **Breaking** `key::major_key` and `key::minor_key`: `substitute_dominant_supertonics` is always
  an m7, on the root a 5th above the new substitute dominant: C major is `- Bbm7 Cm7 Dbm7 Ebm7
  Fm7 -` (was `- Bbm7 Cm7 Dbm7b5 Ebm7b5 Fm7 -`), Eb major is `- Dbm7 Ebm7 Em7 F#m7 Abm7 -`
  (was `- Dbm7 Ebm7 Fbm7b5 Gbm7b5 Abm7 -`).
- **Breaking** `key::major_key_chords` and `key::minor_key_chords` follow these supertonics and
  substitute dominants: in C, `Em7` is `T` only (was also `ii/II`), `Am7` is `T` and `ii/V`, and
  the `ii/` chords are `Em7b5 F#m7b5 Gm7 Am7 Bm7b5` (were `Em7 F#m7 Gm7b5 Am7b5 Bm7`).
- **Breaking** `key::minor_key`: the harmonic minor IV chord scale is `dorian #4` (was
  `lydian diminished`, which has a note outside the key): `F dorian #4` in C minor.
- **Breaking** `key::analyze_chord` (`numeral` and `degree`), `key::borrowed_chords` (`numeral`)
  and `key::pivot_chords` (`from` and `to`) write a minor or diminished chord's numeral as tonal
  does, in lowercase with the chord type without its leading `m`: `ii7`, `ii9`, `ii7b5`, `iMaj7`,
  `iii`, `iv7`, `iv6`, `v7` (were `iim7`, `iim9`, `iih`, `imM7`, `iiim`, `ivm7`, `ivm6`, `vm7`).
  `pivot_chords("C", "G", ..)` is `C: I IV`, `Em: iii vi`, `G: V I`, `Am: vi ii`.
- **Breaking** `rhythm_pattern::euclid(steps, 0)` is all rests: `euclid(4, 0)` is `[false, false,
  false, false]` (was `[true, false, false, false]`).
- **Breaking** A time signature with a lower number that is a power of two of at least 8 and an
  upper number divisible by 3 is compound: `time_signature::get("6/16")`, `"9/16"`, `"12/16"` and
  `"6/32"` are `Compound` (were `Irregular`). Only a lower number of 8 was compound.
- **Breaking** An additive part of 0 is invalid: `time_signature::get("3+0/8")`, `"0+3/8"` and
  `get(("3+0", "8"))` are `None` (were `Compound`).
- **Breaking** `voicing::get` takes a `voicing::VoicingOptions` and voices any chord by rules, as
  `voicing::get_with` does: the dictionary form `get(chord, range, dictionary, voice_leading,
  last_voicing)` is removed. Use `get(chord, VoicingOptions { range, previous, .. })`, or
  `voicing::get_default(chord)` for the default dictionary voicing.
- **Breaking** `voicing::search` takes a `voicing::VoicingOptions` and returns every voicing that
  fits by rules, best first, as `voicing::search_with` does: the dictionary form `search(chord,
  range, dictionary)` is removed. Use `search(chord, VoicingOptions { range, .. })`.
- **Breaking** `voicing::sequence` takes `&[VoicingChord]` and a `voicing::SequenceOptions`, voices
  the progression along the smoothest path and returns `Vec<Option<Vec<String>>>`, as
  `voicing::sequence_with` does: the dictionary form `sequence(chords, range, dictionary,
  voice_leading, last_voicing)` is removed. Use `sequence(&["C".into(), "F".into()],
  SequenceOptions { options: VoicingOptions { range, previous, .. }, .. })`.
- **Breaking** `pcset::num` and `IntoPcset::pcset_num` return `Option<i32>`: `None` for an invalid
  set (was `0`, which is also the empty set's number). `pcset::chroma` returns `Option<String>`:
  `None` for an invalid set (was `"000000000000"`, which is also the empty set's chroma). Write
  `num(set) == Some(0)` to test for the empty set.
- **Breaking** `voice_leading::get` returns `Option<VoiceLeadingMapping>`, `None` when no voice
  leading can be computed (was a mapping with `distance: None` and no moves), and
  `VoiceLeadingMapping::distance` is an `f64`: write `get(..).map(|m| m.distance)`, or use
  `voice_leading::distance`.
- **Breaking** `voicing::VoicingOptions::range` and `bass_range` are `NoteRange`, not
  `Option<NoteRange>`, and default to `("C3", "C5")` and `("C2", "C3")`: write `range:
  ("C3".into(), "C6".into())` instead of `range: Some(..)`, and drop the field to keep the
  default.
- **Breaking** `scale::ScaleChordsOptions::size` and `step` are `u32` (default 3 and 2), not
  `Option<u32>`: write `size: 4` instead of `size: Some(4)`.
- **Breaking** `midi::ToNoteNameOptions::pitch_class` and `sharps` are `bool` (default `false`),
  and `midi::midi_to_note_name` and `range::chromatic` take `ToNoteNameOptions` by value: write
  `ToNoteNameOptions { sharps: true, ..Default::default() }` instead of `Some(ToNoteNameOptions {
  sharps: Some(true), pitch_class: None })`, and `Default::default()` instead of `None`.
- **Breaking** `scale::approaches` returns `Option<ApproachNotes>`, `None` for an invalid target
  or one without octave (was `ApproachNotes::default()`), and `ApproachNotes::scale_below`,
  `scale_above` and `enclosure` are `Option<String>` / `Option<Vec<String>>`, `None` when there is
  no scale (were empty). `ApproachNotes` no longer implements `Default`.
- **Breaking** `key::KeyScaleParts::secondary_dominants`, `secondary_dominant_supertonics`,
  `substitute_dominants` and `substitute_dominant_supertonics` are `&[Option<String>]`, `None` for
  a degree without a chord (was `""`), and `chords_harmonic_function` is
  `&[Option<key::HarmonicFunction>]`, `None` where the degree has none (was `""`; the others were
  `"T"`, `"SD"` and `"D"`).
- **Breaking** `key::ChordReading::scale` and `target` are `Option<String>`, `None` when the
  reading has none (was `""`): write `reading.scale.as_deref() == Some("C major")`.
- **Breaking** `scale::ScaleChord::symbol` is an `Option<String>`, `None` when no chord type has
  the notes (was `""`).
- **Breaking** `chord::FitOptions::keep` and `chord::FitKeep` are removed: write `FitOptions {
  keep_non_chord: true, .. }` instead of `FitOptions { keep: Some(FitKeep::NonChord), .. }`.
- **Breaking** `scale::RankOptions::types` and `scale::ScaleChordsOptions::types` are
  `Option<Vec<String>>`: `None` means the default set (the common scale types, or every chord
  type), and `Some(vec![])` means no type and gives an empty result (it was the default set).
  Write `types: Some(vec!["major".into()])` instead of `types: vec!["major".into()]`, and `types:
  None` instead of `types: vec![]`.
- **Breaking** `chord::ChordParts::tonic`, `root` and `bass`, and `scale::ScaleParts::tonic`, are
  `Option<&str>`, `None` when the chord or scale has none (was `""`).
- **Breaking** `duration_value::value` returns `Option<f64>` and `duration_value::fraction`
  returns `Option<Fraction>`, `None` for an unknown duration (was `0.0` and `(0.0, 0.0)`).
- **Breaking** `voice_leading::VoiceLeadingPath::voicings` is a `Vec<Option<Vec<String>>>`, `None`
  for a chord without candidates (was an empty `Vec`). Its `steps` entry for that chord is still
  `0.0`.
- **Breaking** `voicing::VoicingAnalysis::degrees` is an `Option<Vec<Option<String>>>`: `None`
  without a chord (was empty), and an entry is `None` where the chord gives no degree (was `""`).
- **Breaking** `note::names` takes the notes as a slice, not an `Option`: write `names(&["fx",
  "bb"])` instead of `names(Some(&["fx", "bb"][..]))`, and `note::natural_names()` instead of
  `names::<&str>(None)`. `note::sorted_names` takes the comparator, not an `Option`: write
  `sorted_names(&notes, note::ascending)` instead of `sorted_names(&notes, None)`.
- **Breaking** `chord::SubstitutesOptions::minor` and `key::KeySubstitutesOptions::minor` are
  replaced by `supertonic`, a `chord::SupertonicQuality` (`Auto`, the default, `Minor7` or
  `HalfDiminished`; also exported from `key`): write `supertonic:
  SupertonicQuality::HalfDiminished` instead of `minor: Some(true)`, `Minor7` instead of `minor:
  Some(false)`, and drop the field instead of `minor: None`.
- **Breaking** `pitch::semitones`, `pitch::chroma` and `pitch::coordinates` take a `Direction`,
  not an `Option<Direction>`: pass `Direction::Up` where you passed `None`. `Direction` implements
  `Default` (`Up`).
- **Breaking** `rhythm_pattern::RhythmPattern` is a `Vec<bool>` (`true` is an onset), not a
  `Vec<u8>` of `0` and `1`, and the functions that take a pattern take a `&[bool]`: write `[true,
  false, false, true]` instead of `[1, 0, 0, 1]`. A pattern can't hold other values any more, so
  the functions no longer return an empty value for them (`to_onsets(&[1, 2])` was empty).

### Deprecated

- `roman_numeral::tokenize_applied`: use `roman_numeral::tokenize`, which returns the same
  5-tuple.
- `chord::chord_scales_with`: use `chord::chord_scales`, which takes the same options.
- `voicing::get_with`, `voicing::search_with` and `voicing::sequence_with`: use `voicing::get`,
  `voicing::search` and `voicing::sequence`, which take the same options.

### Removed

- **Breaking** `voicing::DEFAULT_RANGE`, the range of the dictionary voicings: write `["C3", "C5"]`.
  The rules use the same range when `VoicingOptions::range` isn't set.

## [1.11.0] - 2026-12-29

### Added

- `voicing::sequence_with(chords, SequenceOptions)` voices a progression along the smoothest path
  through the voicings `voicing::search_with` gives for each chord. It returns one
  `Option<Vec<String>>` per chord, `None` for a chord without voicings, and the next chord is led
  from the last voicing. `C`, `Am`, `F`, `G` is `C4 E4 G4`, `A3 C4 E4`, `F3 A3 C4`, `G3 B3 D4`.
- `voicing::SequenceOptions` (`options`, the `VoicingOptions` of every chord, whose `previous` leads
  the first one; `max_leap`, the largest move of a voice in semitones).
- `voicing::VoicingChord`, a chord with its own options over the shared ones:
  `VoicingChord { chord: "G7".into(), voices: Some(Voices::Count(5)), ..Default::default() }`. A
  `&str` converts to one without options of its own.

### Deprecated

- `voicing::sequence`, the dictionary voicings: use `voicing::sequence_with`. Its results don't
  change.
- `voicing_dictionary` (`TRIADS`, `LEFTHAND`, `DEFAULT_DICTIONARY`, `all`, `lookup` and the type
  `VoicingDictionary`) and `voice_leading::VoiceLeadingFunction`: voicings are generated by rules
  and templates, with `voicing::get_with`, `voicing::search_with` and `voicing::sequence_with`.

## [1.10.0] - 2026-12-28

### Added

- `voicing::get_with(chord, VoicingOptions)` voices any chord by rules: by default the notes of
  the symbol in root position near the middle of `C3`–`C5` (`get_with("C7", Default::default())`
  is `["C4", "E4", "G4", "Bb4"]`), with a slash chord's bass at the bottom. It returns `[]` for an
  invalid chord or when no voicing fits.
- `voicing::search_with(chord, VoicingOptions)` returns every voicing that fits, best first, ranked
  by a cost of the voice leading from `previous` (or the distance from `anchor`, or the register),
  inversion, spacing, minor 9ths, the lowest voice of rootless voicings and tensions below chord
  tones. `get_with` is its first result.
- `voicing::VoicingOptions` (`voices`, `extensions`, `bass`, `range`, `bass_range`, `top`,
  `degrees`, `anchor`, `mode`, `previous`, `metric`, `low_intervals`, `template`, `spacing`), with
  the enums `voicing::Voices` (`Count`, `Ranges`), `voicing::Extensions` (`Degrees`,
  `Available`), `voicing::VoicingBass` (`None`, `Root`, `External`), `voicing::Top` (`Note`,
  `Range`), `voicing::AnchorMode` (`Below`, `Above`, `Duck`, `Root`) and `voicing::Template`
  (`Name`, `Forms`). `VoicingBass` and `AnchorMode` display as tonal's names (`"external"`).
  A rootless ii-V-I: `get_with("Dm7", VoicingOptions { voices: Some(Voices::Count(4)),
  extensions: Some(Extensions::Available), bass: VoicingBass::External, .. })` is
  `["F3", "A3", "C4", "E4"]`, and `G7` with that as `previous` is `["F3", "A3", "B3", "E4"]`.

### Deprecated

- `voicing::get` and `voicing::search`, the dictionary voicings: use the options form,
  `voicing::get_with(chord, VoicingOptions { range, previous, .. })` and `voicing::search_with`.
  Their results don't change.
- `voicing::get_default`: use `voicing::get_with(chord, Default::default())`, which voices any
  chord (`Dm7` is `["D3", "F3", "A3", "C4"]` there, `["F3", "A3", "C4", "E4"]` here).
- `voice_leading::top_note_diff`, which only looks at the top note: use `voice_leading::path`, or
  `voicing::get_with` with `previous`.

## [1.9.0] - 2026-12-28

### Added

- `voicing::analyze(notes, chord)` describes a voicing as a `voicing::VoicingAnalysis` (`notes`
  from the bottom, `bass`, `top`, `span`, `steps`, `spacing`, `degrees`):
  `analyze(&["G3", "C4", "E4", "B4"], Some("Cmaj7"))` has spacing `drop2`, steps `[2, 1, 2]` and
  degrees `5 1 3 7`. A voicing that is empty or has a note without octave gives `None`.
- `voicing::VoicingSpacing` (`Close`, `Open`, `Drop2`, `Drop3`, `Drop24`, `Spread`, `Block`,
  `Steps`), which displays and parses as tonal's names (`"drop24"`), and the type alias
  `voicing::NoteRange`.
- `voicing::invert(notes, n)` moves every voice `n` chord steps along the voicing's own notes,
  keeping its spacing (`["C4", "G4", "E5"]` becomes `["E4", "C5", "G5"]`).
- `voicing::drop(notes, voices)` lowers voices, counted from the top, an octave
  (`drop(&["C4", "E4", "G4", "B4"], &[2])` is `["G3", "C4", "E4", "B4"]`).
- `voicing::steps(notes)` returns a function from a position to a note of the voicing, repeating
  it above and below itself, so a note pattern plays over it (`[0, 1, 2, 3]` over
  `["C4", "E4", "G4"]` is `C4 E4 G4 C5`).
- `voicing::templates()` lists the names of the voicing templates: `shell`, `guide-tones`,
  `rootless`, `rootless-spread`, `so-what`, `fourths`, `upper-structure` and its variants, and
  `triad-over-root`.

## [1.8.0] - 2026-12-09

### Added

- Voice-leading measures in `voice_leading`, after Tymoczko's *A Geometry of Music*:
  `get` returns a `voice_leading::VoiceLeadingMapping` (`distance`, `moves`): the smallest voice
  leading between two voicings, matching the voices from the bottom and doubling notes of the
  smaller one (`get(&["C4", "E4", "G4"], &["B3", "D4", "G4"], ..)` has distance `3.0` and moves
  `C4→B3`, `E4→D4`, `G4→G4`). `distance` returns only its size, and `pc_distance` the size
  between pitch-class sets, each voice taking the shortest way around the octave
  (`Dm7` to `G7` is `3.0`). An empty list or an invalid note gives `None`, as does a note
  without octave for `get` and `distance`.
- `voice_leading::VoiceLeadingMetric` (`L1`, the default sum of the moves; `L2`; `Linf`, the
  largest move) in `voice_leading::VoiceLeadingOptions`.
- `voice_leading::path` with `voice_leading::VoiceLeadingPathOptions` (`metric`, `previous`,
  `max_leap`, `costs`), returning a `voice_leading::VoiceLeadingPath` (`voicings`, `cost`,
  `steps`): the smoothest path through the candidate voicings of each chord, one voicing per
  chord, found exactly with the Viterbi algorithm. `max_leap` skips candidates that need a
  larger move of a voice, unless every candidate of the chord does.
- `voice_leading::VoiceLeadingMove`, a `(from, to)` pair of note names.

## [1.7.0] - 2026-12-03

### Added

- `rhythm_pattern::from_durations` and `rhythm_pattern::from_onsets` build a pattern from
  durations (`from_durations(&[3, 3, 2])` is `[1, 0, 0, 1, 0, 0, 1, 0]`) or from onset
  positions counted from 0 (`from_onsets(&[0, 3, 6], Some(8))`; the length defaults to the last
  position + 1). `rhythm_pattern::to_onsets` and `rhythm_pattern::to_durations` read a pattern
  back; the durations treat it as a loop.
- Toussaint's rhythm measures in `rhythm_pattern`: `complement`, `necklace`, `interval_vector`,
  `is_maximally_even`, `evenness`, `is_deep`, `has_oddity`, `oddity` and `offbeatness`, and
  `distance` with `rhythm_pattern::RhythmDistanceMetric` (`Hamming`, the default, or `Swap`).
  A pattern with a value other than 0 and 1 gives the empty value: `[]`, `None` or `false`.
- `time_signature::get` reads the symbols `"C"` and `"c"` as `4/4`, and `"C|"` and `"¢"` as `2/2`.

### Deprecated

- `rhythm_pattern::onsets`: its numbers are gaps, not onsets. Use `rhythm_pattern::from_durations`
  with each number + 1 (`onsets(&[1, 2])` is `from_durations(&[2, 3])`).

## [1.6.1] - 2026-12-01

### Changed

- **Breaking** `chord::SubstitutesOptions::kinds` is an `Option<Vec<SubstituteKind>>`: `None`
  (the default) means every kind and `Some(vec![])` means none, as in tonal (an empty vec meant
  every kind). Wrap the kinds in `Some(..)`; use `None` instead of an empty vec for every kind.
  This is an exception to the policy above, made alike in 1.4.1, 1.5.1 and 1.6.1.

## [1.6.0] - 2026-12-01

### Added

- `key::analyze_chord` with `key::AnalyzeChordOptions` (`previous`, `next`), returning
  `key::ChordReading`s (`chord`, `numeral`, `degree`, `source`, `function`, `scale`, `target`,
  `resolution`, `chord_scale`): every reading of a chord in a key, ranked
  (`analyze_chord("C major", "A7", ..)` before `Dm7` is `V7/ii`, a functioning secondary
  dominant). The key is `"C major"`, `"A minor"` or a tonic alone. With `key::ChordSource`
  (`Diatonic`, `SecondaryDominant`, `TritoneSubstitute`, `RelatedTwo`, `Borrowed`, `Backdoor`,
  `PassingDiminished`, `CommonToneDiminished`, `Chromatic`), `key::HarmonicFunction` (`T`, `SD`,
  `D`) and `key::Resolution` (`Functioning`, `NonFunctioning`).
- `key::borrowed_chords` and `key::BorrowedChord` (`chord`, `numeral`, `from`, `replaces`): the
  chords a key borrows from its parallel scales (`C major` borrows `Ebmaj7` from `C minor`, for
  `IV` or `V7`).
- `key::substitutes` with `key::KeySubstitutesOptions` (`next`, `kinds`, `minor`), returning
  `key::KeySubstitute`s of a `key::KeySubstituteKind` (a `chord::SubstituteKind`, `Diatonic` or
  `Borrowed`): `chord::substitutes`, then the key's chords with the same function and the
  borrowed chords that replace it (`Fmaj7` in C gives `Am`, `Dm7`, `Ebmaj7`, `Fm7`, `Fm6`,
  `Bbmaj7`).
- `key::pivot_chords` with `key::PivotChordsOptions` (`sevenths`, `chromatic`), returning
  `key::PivotChord`s (`chord`, `from`, `to`, `from_source`, `to_source`): the chords two keys
  share, with their numeral in each (`C major` and `G major` share `C Em G Am`; with
  `chromatic`, also `D`, `V/V` in C).
- `key::major_tonic_from_key_signature("")` is `Some("C")` (was `None`).

## [1.5.1] - 2026-12-01

### Changed

- **Breaking** `chord::SubstitutesOptions::kinds` is an `Option<Vec<SubstituteKind>>`: `None`
  (the default) means every kind and `Some(vec![])` means none, as in tonal (an empty vec meant
  every kind). Wrap the kinds in `Some(..)`; use `None` instead of an empty vec for every kind.
  This is an exception to the policy above, made alike in 1.4.1, 1.5.1 and 1.6.1.

## [1.5.0] - 2026-12-01

### Added

- `scale::chords` with `scale::ScaleChordsOptions` (`size`, `step`, `all`, `types`, `order`),
  `scale::ScaleChordOrder` (`Common`, `Dictionary`) and `scale::ScaleChord`: the chord stacked on
  each degree of a scale (`C major` is `C Dm Em F G Am Bdim`, with `size: Some(4)`
  `Cmaj7 Dm7 Em7 Fmaj7 G7 Am7 Bm7b5`), or with `all` every chord type whose notes are in the
  scale, by degree and the common chords first (`B minor` with `M m 7 m7 maj7` is
  `Bm Bm7 D Dmaj7 Em Em7 F#m F#m7 G Gmaj7 A A7`).
- `scale::scale_chords`: the chord types whose notes fit in a scale, by their first symbol
  (`pentatonic` is `5 M 6 sus2 Madd9`).
- `scale::outside` and `scale::outside_notes`: the notes of a chord that are not in a scale,
  for names or lists of notes (`outside("C major", "Bb7")` is `Bb Ab`).
- `scale::transpose_by_steps`: a scale note moved by scale steps, spelled as in the scale
  (`transpose_by_steps("C major", "E4", 2)` is `G4`, `B#3` is the `C4` of C major).
- `scale::nearest`: the scale note closest to a note, ties going up
  (`nearest("C major", "F#4")` is `G4`).
- `scale::altered_degrees` and `scale::altered_steps`: `scale::degrees` and `scale::steps` for
  degrees written with accidentals after the number (`altered_degrees("C major")("7b")` is
  `Bb`, `altered_degrees("A major")("7b")` is `G`).
- `scale::approaches` and `scale::ApproachNotes`: the notes that lead to a target note (the
  half steps below and above, the scale notes below and above, the fifth below and above, and
  the enclosures and double approaches made of them): `approaches("G mixolydian", "G2")` has
  `F#2` below and the enclosure `A2 F#2`.
- `scale::rank`, `scale::RankOptions` (`chords`, `types`, `limit`) and `scale::RankedScale`:
  the scales that fit a set of notes and chords, best first (`F G A Bb C D E` gives `F major`
  then `D minor`; the chords `Am Dm E7` give `A harmonic minor`).
- `Scale::family` and `Scale::degree`, from the scale type (`D dorian` is degree 2 of the
  `major` family).
- `scale::get` and the functions that take a scale name read a tonic written with `x`:
  `Cx major` is `C## major` and `Fx4 minor` is `F##4 minor` (were `None`).

### Changed

- The fields of `scale::ScaleDetectOptions` (`tonic`, `exact_match`) are public, so
  `scale::detect` can be called with options from outside the crate (they were private).

## [1.4.1] - 2026-12-01

### Changed

- **Breaking** `chord::SubstitutesOptions::kinds` is an `Option<Vec<SubstituteKind>>`: `None`
  (the default) means every kind and `Some(vec![])` means none, as in tonal (an empty vec meant
  every kind). Wrap the kinds in `Some(..)`; use `None` instead of an empty vec for every kind.
  This is an exception to the policy above, made alike in 1.4.1, 1.5.1 and 1.6.1.

## [1.4.0] - 2026-11-30

### Added

- `chord::formula`: the degree names of a chord, from the root, as in chord symbols (`Cm7` is
  `1 b3 5 b7`; a slash bass doesn't change it).
- `chord::degree_of` and `chord::note_of`: the degree of a note in a chord and back
  (`degree_of("C7b9", "Db")` is `b9`, `note_of("C7b9", "b9")` is `Db`). A note outside the chord
  gets its most probable degree: `degree_of("C7", "F")` is `11`, `degree_of("C", "A")` is `6`.
- `chord::degrees_by_importance`: a chord's degrees in the order jazz voicings keep them
  (`C13` is `3 b7 13 1 9 5`, `Cm7b5` is `b3 b7 b5 1`).
- `chord::bass`: the slash bass or the tonic, optionally with an octave (`bass("C7/E", Some(2))`
  is `E2`).
- `chord::tensions`: the available tensions of a chord, without those it already has (`C7` is
  `b9 9 #9 #11 b13 13`, `C9` is `#11 b13 13`).
- `chord::classify` with `chord::ClassifyOptions` (`key`, `tensions`, `scale`) and
  `chord::NoteClass` (`ChordTone`, `Tension`, `Avoid`, `Outside`): `classify("C7", "F", ..)` is
  `Some(Avoid)`.
- `chord::chord_scales_with` and `chord::ChordScaleOptions` (`key`, `tensions`): the scales of
  `chord::chord_scales`, ranked in a key (`D7` in `C major` starts with `mixolydian`,
  `lydian dominant`, `mixolydian b6`). Without `key` it is `chord::chord_scales`.
- `chord::chord_scale`: the best scale for a chord, alone or in a key (`Cm7b5` is `C locrian`,
  `Dm7b5` in `C major` is `D locrian #2`).
- `chord::fit_degree`, `chord::fit_note`, `chord::FitOptions` (`scale`, `bass`, `keep`) and
  `chord::FitKeep`: the degree or note that plays the same role in another chord
  (`fit_note("E4", "C7", "Fm7b5", ..)` is `Ab4`).
- `chord::substitutes` with `chord::SubstitutesOptions` (`next`, `kinds`, `minor`),
  `chord::Substitute` and `chord::SubstituteKind`: tritone substitute, backdoor, contained
  chords, related ii, and with `next` the secondary and substitute dominants and the passing
  diminished chord (`G7` gives `Db7`, `Bb7`, `Bdim` and `Dm7 G7`).
- `chord::tritone_substitute` (`G7` → `Db7`, `F#7` → `C7`).
- `chord::containing` and `chord::ContainingChord`: the chords (by default maj7, 7 and m7) that
  have a note as a chord tone or tension, with its degree (`C` is the `3` of `Abmaj7`).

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
