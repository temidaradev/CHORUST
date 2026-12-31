# CHORUST

A clean-room **Rust** implementation of **Dr. Kemal Ebcioğlu's CHORAL** (1986–1988) rule-based expert system for harmonizing four-part chorales in the style of **Johann Sebastian Bach**, paired with a native **Qt6 / QML** desktop GUI.

> **Credit:** CHORAL was conceived, designed, and built by **Dr. Kemal Ebcioğlu** (Ph.D. dissertation at S.U.N.Y. at Buffalo, 1986; expanded at IBM T.J. Watson Research Center, 1987–1990). His original papers documenting CHORAL's rules, viewpoints, and BSL language are included in [`papers/`](./papers/README.md).
>
> The previous GPU-accelerated x86-64 superoptimizer is preserved on the [`legacy-superoptimizer`](../../tree/legacy-superoptimizer) branch.

## Original Papers Included ([`papers/`](./papers/README.md))

- [`papers/RC12628.pdf`](./papers/RC12628.pdf) — K. Ebcioğlu, *Report on the CHORAL Project: An Expert System for Harmonizing Four-Part Chorales* (IBM Research Report RC 12628, 328 pp., 1987)
- [`papers/Ebcioglu-CMJ88.pdf`](./papers/Ebcioglu-CMJ88.pdf) — K. Ebcioğlu, *An Expert System for Harmonizing Four-Part Chorales* (*Computer Music Journal*, 1988)
- [`papers/Ebcioglu-JLP90.pdf`](./papers/Ebcioglu-JLP90.pdf) — K. Ebcioğlu, *An Expert System for Harmonizing Chorales in the Style of J. S. Bach* (*Journal of Logic Programming*, 1990)

## Architecture (6 Interlocking CHORAL Viewpoints)

Faithful to Ebcioğlu's IBM Research Report **RC 12628** (*Report on the CHORAL Project: An Expert System for Harmonizing Four-Part Chorales*, 1987) and *Journal of Logic Programming* (1990):

1. **Chord Skeleton View** (`crates/chorust_core/src/skeleton.rs`, `chord.rs`): Generate-and-test solver with backtracking and priority-ranked heuristics (RC12628 §1.1.6–§1.1.7) enforcing Bach voice ranges (`S: C4–A5`, `A: F3–D5`, `T: C3–A4`, `B: E2–D4`), voice spacing, cadence tables, modulations, seventh preparation/resolution, cadential/passing 6/4 rules, and zero parallel/contrary/exposed 5ths and 8ves.
2. **Fill-In View** (`crates/chorust_core/src/fillin.rs`): Four lockstep voice state machines (`Normal`, `Suspension`, `Descending`) inserting passing notes, dissonant suspensions, accented descending passing notes, and neighbor tones at eighth-note resolution.
3. **Melodic String View**: Per-voice note streams auditing melodic spans, intervals, and note counts.
4. **Merged Melodic String View**: Pitch-merged streams detecting local melodic peaks (high corners).
5. **Time-Slice View**: Eighth-note vertical verification ensuring zero voice crossings, false relations, or parallel 5ths/8ves after ornamentation.
6. **Schenkerian Analysis View** (`crates/chorust_core/src/schenker.rs`): Bottom-up stack parser for the Descant (Urlinie `3-2-1` / `5-4-3-2-1` / `8-7-…-1`) and Bass (Bassbrechung `I–V–I` & linear progressions), rendered as nested slurs in the GUI.

## Qt6 / QML GUI Features

- **Interactive Soprano Melody Editor + 4-Part SATB Score Canvas**: Switch between **Piano Roll** (click Soprano band `C4–A5` to edit notes, right-click to toggle fermatas) and **Grand Staff** notation with live Roman numeral analysis and nested **Schenkerian Slurs**.
- **Built-In Baroque Audio Playback**: Real-time synthesized 4-part playback via `Qt6::Multimedia` (`Pipe Organ`, `Harpsichord`, `Choir Pad`) with BPM control, SATB voice solo/mute toggles, and synchronized playhead.
- **Original CHORAL BSL Solfège Editor**: Edit melodies in Ebcioğlu's original fixed-do solfège syntax (`anacrusis`, `tonic`, `fundprog`, `choralno`, `%%`, `do/re/mi/fa/sol/la/si`, `!`, `(a b)`, `'`), preloaded with 5 Bach chorales including RC12628's Chorale No. 33 (*Befiehl du deine Wege*).
- **Export**: Standard 4-track MIDI (`.mid`), MusicXML 4.0 (`.musicxml`), and 16-bit PCM WAV (`.wav`).
- **CHORAL 6-Viewpoint Inspector**: Inspect per-beat voicings, active RC12628 heuristics, hard-constraint pruning counts, backtracking statistics, and Schenkerian slurs.

## Building & Running

### With Nix (recommended)

```sh
nix develop
cmake -B build -G Ninja
cmake --build build
./build/gui/chorust-gui
```

### CLI Tool

```sh
cargo test --workspace
cargo run --release --bin chorust -- --list
cargo run --release --bin chorust -- --preset 0 --midi out.mid --musicxml out.musicxml --wav out.wav
```

## Layout

- `crates/chorust_core/` — Pure-Rust CHORAL engine (zero external crate dependencies)
- `crates/chorust_ffi/` — C ABI static library (`libchorust_ffi.a`) bridging Rust to Qt6
- `crates/chorust_cli/` — Command-line harmonizer & exporter
- `gui/` — Native Qt6 / QML desktop application (`chorust-gui`)
