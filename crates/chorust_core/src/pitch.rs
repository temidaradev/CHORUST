use std::fmt;

/// Accidental value matching CHORAL's encoding (-1 flat, 0 natural, +1 sharp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    Flat = -1,
    Natural = 0,
    Sharp = 1,
}

impl Accidental {
    pub fn semitones(self) -> i16 {
        self as i16
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Accidental::Flat => "b",
            Accidental::Natural => "",
            Accidental::Sharp => "#",
        }
    }

    pub fn musicxml_alter(self) -> i8 {
        self as i8
    }
}

/// Four-part SATB voices in Ebcioğlu's ordering (bass < tenor < alto < soprano).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Voice {
    Bass = 0,
    Tenor = 1,
    Alto = 2,
    Soprano = 3,
}

impl Voice {
    pub const ALL: [Voice; 4] = [Voice::Bass, Voice::Tenor, Voice::Alto, Voice::Soprano];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Voice::Bass => "Bass",
            Voice::Tenor => "Tenor",
            Voice::Alto => "Alto",
            Voice::Soprano => "Soprano",
        }
    }

    /// Allowable diatonic ranges from RC12628 §1.1.6.2.2:
    /// Soprano: C4..A5, Alto: F3..D5, Tenor: C3..A4, Bass: E2..D4.
    pub fn diatonic_range(self) -> (i16, i16) {
        match self {
            Voice::Soprano => (diatonic(4, 0), diatonic(5, 5)), // C4..A5
            Voice::Alto => (diatonic(3, 3), diatonic(5, 1)),    // F3..D5
            Voice::Tenor => (diatonic(3, 0), diatonic(4, 5)),   // C3..A4
            Voice::Bass => (diatonic(2, 2), diatonic(4, 1)),    // E2..D4
        }
    }
}

/// Construct Ebcioğlu's diatonic pitch integer: `7 * octave + letter` (C=0..B=6).
pub const fn diatonic(octave: i16, letter: u8) -> i16 {
    octave * 7 + letter as i16
}

/// Semitone offset of each diatonic letter C..B within an octave.
pub const LETTER_SEMITONES: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];
pub const LETTER_NAMES: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
pub const SOLFEGE_NAMES: [&str; 7] = ["do", "re", "mi", "fa", "sol", "la", "si"];

/// Spelled musical pitch using Ebcioğlu's diatonic + accidental representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pitch {
    /// 7 * octave + letter (C4 = 28, A4 = 33, C5 = 35).
    pub diatonic: i16,
    pub accidental: Accidental,
}

impl Pitch {
    pub const ABS_MIN_DIATONIC: i16 = diatonic(2, 0); // C2
    pub const ABS_MAX_DIATONIC: i16 = diatonic(6, 0); // C6

    pub const fn new(octave: i16, letter: u8, accidental: Accidental) -> Self {
        Self {
            diatonic: diatonic(octave, letter),
            accidental,
        }
    }

    pub const fn from_diatonic(diatonic: i16, accidental: Accidental) -> Self {
        Self {
            diatonic,
            accidental,
        }
    }

    pub fn letter(self) -> u8 {
        self.diatonic.rem_euclid(7) as u8
    }

    pub fn octave(self) -> i16 {
        self.diatonic.div_euclid(7)
    }

    /// Standard MIDI note number (C4 = 60).
    pub fn midi(self) -> i16 {
        (self.octave() + 1) * 12 + LETTER_SEMITONES[self.letter() as usize] + self.accidental.semitones()
    }

    /// Pitch class 0..12 (C=0, C#=1, ..., B=11).
    pub fn pitch_class(self) -> u8 {
        self.midi().rem_euclid(12) as u8
    }

    /// Signed diatonic step difference (`other - self`).
    pub fn diatonic_diff(self, other: Pitch) -> i16 {
        other.diatonic - self.diatonic
    }

    /// Signed semitone difference (`other - self`).
    pub fn semitone_diff(self, other: Pitch) -> i16 {
        other.midi() - self.midi()
    }

    /// Unsigned generic interval size (0 = unison, 1 = 2nd, 2 = 3rd, 4 = 5th, 7 = octave).
    pub fn generic_interval(self, other: Pitch) -> i16 {
        (other.diatonic - self.diatonic).abs()
    }

    /// Unsigned semitone distance.
    pub fn semitone_distance(self, other: Pitch) -> i16 {
        (other.midi() - self.midi()).abs()
    }

    /// True if the vertical or melodic interval is a perfect 5th (7 semitones mod 12, enharmonic-proof).
    pub fn is_perfect_fifth(self, other: Pitch) -> bool {
        let s = self.semitone_distance(other);
        s > 0 && s % 12 == 7
    }

    /// True if the interval is a diminished 5th / tritone (6 semitones mod 12).
    pub fn is_diminished_fifth(self, other: Pitch) -> bool {
        let g = self.generic_interval(other);
        let s = self.semitone_distance(other);
        g > 0 && g % 7 == 4 && s % 12 == 6
    }

    /// True if the interval is a unison or perfect octave (enharmonic-proof).
    pub fn is_perfect_octave_or_unison(self, other: Pitch) -> bool {
        self.semitone_distance(other) % 12 == 0
    }

    /// True if the melodic interval is augmented (e.g. aug 2nd = 3 semitones, aug 4th = 6 semitones, aug 5th = 8 semitones).
    pub fn is_augmented_melodic(self, other: Pitch) -> bool {
        let g = self.generic_interval(other);
        let s = self.semitone_distance(other);
        match g {
            0 => s == 1, // chromatic semitone handled separately
            1 => s == 3, // augmented 2nd
            2 => s == 5, // augmented 3rd
            3 => s == 6, // augmented 4th (tritone)
            4 => s == 8, // augmented 5th
            5 => s == 10, // augmented 6th
            6 => s == 12, // augmented 7th
            7 => s == 13, // augmented octave
            _ => false,
        }
    }

    /// True if the melodic interval is a diminished 4th or diminished 5th.
    pub fn is_diminished_fourth_or_fifth(self, other: Pitch) -> bool {
        let g = self.generic_interval(other);
        let s = self.semitone_distance(other);
        (g == 3 && s == 4) || (g == 4 && s == 6)
    }

    /// True if the interval is a diminished interval (dim 3rd, dim 4th, dim 5th, dim 7th, dim 8ve).
    pub fn is_diminished_melodic(self, other: Pitch) -> bool {
        let g = self.generic_interval(other);
        let s = self.semitone_distance(other);
        match g {
            2 => s == 2,
            3 => s == 4,
            4 => s == 6,
            6 => s == 9,
            7 => s == 11,
            _ => false,
        }
    }

    /// True if the interval is a tritone (6 semitones mod 12).
    pub fn is_tritone(self, other: Pitch) -> bool {
        let s = self.semitone_distance(other);
        s == 6
    }

    /// True if two pitches share the same letter (mod 7) with different accidentals (cross/false relation).
    pub fn is_false_relation(self, other: Pitch) -> bool {
        self.letter() == other.letter() && self.accidental != other.accidental
    }

    /// Convert a MIDI note to a spelled Pitch (using flats if `prefer_flats`).
    pub fn from_midi(midi: i16, prefer_flats: bool) -> Self {
        let octave = midi.div_euclid(12) - 1;
        let pc = midi.rem_euclid(12);
        let (letter, acc) = match pc {
            0 => (0, Accidental::Natural),
            1 => {
                if prefer_flats {
                    (1, Accidental::Flat)
                } else {
                    (0, Accidental::Sharp)
                }
            }
            2 => (1, Accidental::Natural),
            3 => {
                if prefer_flats {
                    (2, Accidental::Flat)
                } else {
                    (1, Accidental::Sharp)
                }
            }
            4 => (2, Accidental::Natural),
            5 => (3, Accidental::Natural),
            6 => {
                if prefer_flats {
                    (4, Accidental::Flat)
                } else {
                    (3, Accidental::Sharp)
                }
            }
            7 => (4, Accidental::Natural),
            8 => {
                if prefer_flats {
                    (5, Accidental::Flat)
                } else {
                    (4, Accidental::Sharp)
                }
            }
            9 => (5, Accidental::Natural),
            10 => {
                if prefer_flats {
                    (6, Accidental::Flat)
                } else {
                    (5, Accidental::Sharp)
                }
            }
            11 => (6, Accidental::Natural),
            _ => unreachable!(),
        };
        Pitch::new(octave, letter, acc)
    }

    pub fn name(self) -> String {
        format!(
            "{}{}{}",
            LETTER_NAMES[self.letter() as usize],
            self.accidental.symbol(),
            self.octave()
        )
    }

    pub fn solfege_name(self) -> String {
        format!(
            "{}{}{}",
            SOLFEGE_NAMES[self.letter() as usize],
            self.accidental.symbol(),
            self.octave()
        )
    }

    pub fn freq_hz(self) -> f64 {
        440.0 * 2.0_f64.powf((self.midi() as f64 - 69.0) / 12.0)
    }

    pub fn transpose(self, semitones: i16, prefer_flats: bool) -> Self {
        if semitones == 0 {
            self
        } else {
            Self::from_midi(self.midi() + semitones, prefer_flats)
        }
    }
}

impl Ord for Pitch {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.midi()
            .cmp(&other.midi())
            .then_with(|| self.diatonic.cmp(&other.diatonic))
    }
}

impl PartialOrd for Pitch {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Major,
    Minor,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Major => "major",
            Mode::Minor => "minor",
        }
    }
}

/// A tonal key (e.g., C major, A minor, G major, D minor, E minor, F major).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// Tonic letter 0..6 (C=0, D=1, E=2, F=3, G=4, A=5, B=6).
    pub tonic_letter: u8,
    pub tonic_acc: Accidental,
    pub mode: Mode,
}

impl Key {
    pub const C_MAJOR: Key = Key::new(0, Accidental::Natural, Mode::Major);
    pub const G_MAJOR: Key = Key::new(4, Accidental::Natural, Mode::Major);
    pub const F_MAJOR: Key = Key::new(3, Accidental::Natural, Mode::Major);
    pub const D_MAJOR: Key = Key::new(1, Accidental::Natural, Mode::Major);
    pub const A_MINOR: Key = Key::new(5, Accidental::Natural, Mode::Minor);
    pub const D_MINOR: Key = Key::new(1, Accidental::Natural, Mode::Minor);
    pub const E_MINOR: Key = Key::new(2, Accidental::Natural, Mode::Minor);
    pub const B_MINOR: Key = Key::new(6, Accidental::Natural, Mode::Minor);

    pub const fn new(tonic_letter: u8, tonic_acc: Accidental, mode: Mode) -> Self {
        Self {
            tonic_letter,
            tonic_acc,
            mode,
        }
    }

    pub fn tonic_pc(self) -> u8 {
        (LETTER_SEMITONES[self.tonic_letter as usize] + self.tonic_acc.semitones()).rem_euclid(12)
            as u8
    }

    /// Closely related keys permitted by CHORAL for a chorale in C major or A minor
    /// (RC12628 §1.1.2 — tonic, dominant, subdominant, relative, and secondary-dominant keys).
    pub fn closely_related_keys(home: Key) -> Vec<Key> {
        match (home.tonic_letter, home.mode) {
            (0, Mode::Major) => vec![
                Key::C_MAJOR,
                Key::G_MAJOR,
                Key::F_MAJOR,
                Key::A_MINOR,
                Key::D_MINOR,
                Key::E_MINOR,
            ],
            (5, Mode::Minor) => vec![
                Key::A_MINOR,
                Key::C_MAJOR,
                Key::D_MINOR,
                Key::E_MINOR,
                Key::G_MAJOR,
                Key::F_MAJOR,
            ],
            _ => vec![home],
        }
    }

    /// Extended Bach tonicization keys (6 closely related + Bach secondary dominants V/ii..V/vi & bVII)
    /// — keeps search fast while covering chromatic Bach passages under 100% strict counterpoint.
    pub fn extended_bach_keys(home: Key) -> Vec<Key> {
        let mut keys = Self::closely_related_keys(home);
        let extras = [
            Key::D_MAJOR,
            Key::from_pc_mode(9, Mode::Major),  // A major (V/ii in C, V/iv in a)
            Key::from_pc_mode(4, Mode::Major),  // E major (V/vi in C, V in a)
            Key::from_pc_mode(10, Mode::Major), // Bb major (bVII in C, bII in a)
            Key::from_pc_mode(3, Mode::Major),  // Eb major (bIII in C)
            Key::from_pc_mode(8, Mode::Major),  // Ab major (bVI modal mixture in C)
            Key::from_pc_mode(1, Mode::Major),  // Db major (Neapolitan bII in C)
            Key::B_MINOR,
        ];
        for k in extras {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        keys
    }

    /// Natural scale degree pitch class and accidental for scale step `step` (0..6, 0 = tonic).
    /// For minor keys, returns natural minor (harmonic/melodic alterations applied by chord builder).
    pub fn scale_degree_accidental(self, step: u8) -> (u8, Accidental) {
        let letter = (self.tonic_letter + step) % 7;
        let major_offsets = [0i16, 2, 4, 5, 7, 9, 11];
        let minor_offsets = [0i16, 2, 3, 5, 7, 8, 10];
        let target_offset = match self.mode {
            Mode::Major => major_offsets[(step % 7) as usize],
            Mode::Minor => minor_offsets[(step % 7) as usize],
        };
        let target_pc = (self.tonic_pc() as i16 + target_offset).rem_euclid(12);
        let natural_pc = LETTER_SEMITONES[letter as usize];
        let mut diff = target_pc - natural_pc;
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        let acc = match diff {
            -1 => Accidental::Flat,
            0 => Accidental::Natural,
            1 => Accidental::Sharp,
            _ => Accidental::Natural,
        };
        (letter, acc)
    }

    /// Leading tone letter and accidental in this key (raised 7th in minor).
    pub fn leading_tone(self) -> (u8, Accidental) {
        let letter = (self.tonic_letter + 6) % 7;
        let target_pc = (self.tonic_pc() as i16 + 11).rem_euclid(12);
        let natural_pc = LETTER_SEMITONES[letter as usize];
        let mut diff = target_pc - natural_pc;
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        let acc = match diff {
            -1 => Accidental::Flat,
            0 => Accidental::Natural,
            1 => Accidental::Sharp,
            _ => Accidental::Natural,
        };
        (letter, acc)
    }

    /// Raised 6th scale degree in melodic minor.
    pub fn raised_sixth(self) -> (u8, Accidental) {
        let letter = (self.tonic_letter + 5) % 7;
        let target_pc = (self.tonic_pc() as i16 + 9).rem_euclid(12);
        let natural_pc = LETTER_SEMITONES[letter as usize];
        let mut diff = target_pc - natural_pc;
        if diff > 6 {
            diff -= 12;
        } else if diff < -6 {
            diff += 12;
        }
        let acc = match diff {
            -1 => Accidental::Flat,
            0 => Accidental::Natural,
            1 => Accidental::Sharp,
            _ => Accidental::Natural,
        };
        (letter, acc)
    }

    /// Scale degree 0..6 of a given letter in this key.
    pub fn degree_of_letter(self, letter: u8) -> u8 {
        (letter + 7 - self.tonic_letter) % 7
    }

    /// True if `pitch` is the leading tone of this key.
    pub fn is_leading_tone(self, pitch: Pitch) -> bool {
        let (lt_letter, lt_acc) = self.leading_tone();
        pitch.letter() == lt_letter && pitch.accidental == lt_acc
    }

    /// Short display label: uppercase for Major ("C", "G"), lowercase for Minor ("a", "d").
    pub fn label(self) -> String {
        let base = LETTER_NAMES[self.tonic_letter as usize];
        match self.mode {
            Mode::Major => format!("{}{}", base, self.tonic_acc.symbol()),
            Mode::Minor => format!("{}{}", base.to_lowercase(), self.tonic_acc.symbol()),
        }
    }

    /// Construct any of the 24 standard major/minor keys from tonic pitch class (0..12) and mode.
    pub fn from_pc_mode(pc: u8, mode: Mode) -> Self {
        let (letter, acc) = match (pc % 12, mode) {
            (0, _) => (0, Accidental::Natural),
            (1, Mode::Major) => (1, Accidental::Flat),  // Db
            (1, Mode::Minor) => (0, Accidental::Sharp), // c#
            (2, _) => (1, Accidental::Natural),
            (3, _) => (2, Accidental::Flat),            // Eb / eb
            (4, _) => (2, Accidental::Natural),
            (5, _) => (3, Accidental::Natural),
            (6, _) => (3, Accidental::Sharp),           // F# / f#
            (7, _) => (4, Accidental::Natural),
            (8, Mode::Major) => (5, Accidental::Flat),  // Ab
            (8, Mode::Minor) => (4, Accidental::Sharp), // g#
            (9, _) => (5, Accidental::Natural),
            (10, _) => (6, Accidental::Flat),           // Bb / bb
            (11, _) => (6, Accidental::Natural),
            _ => (0, Accidental::Natural),
        };
        Key::new(letter, acc, mode)
    }

    /// True if this key conventionally spells accidentals with flats.
    pub fn prefers_flats(self) -> bool {
        match self.mode {
            Mode::Major => matches!(self.tonic_pc(), 1 | 3 | 5 | 8 | 10),
            Mode::Minor => matches!(self.tonic_pc(), 0 | 2 | 3 | 5 | 7 | 10),
        }
    }

    /// Shortest semitone shift `[-6..=+6]` to map this key to CHORAL's canonical C major or A minor.
    pub fn shift_to_canonical(self) -> i16 {
        let target = match self.mode {
            Mode::Major => 0i16,
            Mode::Minor => 9i16,
        };
        let mut d = (target - self.tonic_pc() as i16).rem_euclid(12);
        if d > 6 {
            d -= 12;
        }
        d
    }

    /// Circle-of-fifths fifths count (`-7..=+7`) for MusicXML key signatures.
    pub fn fifths(self) -> i8 {
        match (self.tonic_pc(), self.mode) {
            (0, Mode::Major) | (9, Mode::Minor) => 0,
            (7, Mode::Major) | (4, Mode::Minor) => 1,
            (2, Mode::Major) | (11, Mode::Minor) => 2,
            (9, Mode::Major) | (6, Mode::Minor) => 3,
            (4, Mode::Major) | (1, Mode::Minor) => 4,
            (11, Mode::Major) | (8, Mode::Minor) => 5,
            (6, Mode::Major) | (3, Mode::Minor) => 6,
            (5, Mode::Major) | (2, Mode::Minor) => -1,
            (10, Mode::Major) | (7, Mode::Minor) => -2,
            (3, Mode::Major) | (0, Mode::Minor) => -3,
            (8, Mode::Major) | (5, Mode::Minor) => -4,
            (1, Mode::Major) | (10, Mode::Minor) => -5,
            _ => 0,
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}
