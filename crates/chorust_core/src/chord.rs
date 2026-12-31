use crate::pitch::{Accidental, Key, Mode, Pitch, LETTER_SEMITONES};

/// Harmonic chord degree in CHORAL's Chord Skeleton view (RC12628 §1.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Degree {
    I,
    II,
    III,
    IV,
    V,
    VI,
    VII,
    /// Cadential tonic 6/4 treated as its own degree (RC12628 §1.1.6.3.18).
    I64,
}

impl Degree {
    pub const ALL: [Degree; 8] = [
        Degree::I,
        Degree::II,
        Degree::III,
        Degree::IV,
        Degree::V,
        Degree::VI,
        Degree::VII,
        Degree::I64,
    ];

    /// Scale step 0..6 of the root in the current key.
    pub fn root_step(self) -> u8 {
        match self {
            Degree::I | Degree::I64 => 0,
            Degree::II => 1,
            Degree::III => 2,
            Degree::IV => 3,
            Degree::V => 4,
            Degree::VI => 5,
            Degree::VII => 6,
        }
    }

    pub fn roman(self, mode: Mode, kind: ChordKind, inv: Inversion, picardy: bool) -> String {
        let base = match (mode, self) {
            (Mode::Major, Degree::I) => "I",
            (Mode::Major, Degree::I64) => "I",
            (Mode::Major, Degree::II) => "ii",
            (Mode::Major, Degree::III) => "iii",
            (Mode::Major, Degree::IV) => "IV",
            (Mode::Major, Degree::V) => "V",
            (Mode::Major, Degree::VI) => "vi",
            (Mode::Major, Degree::VII) => "vii°",
            (Mode::Minor, Degree::I) if picardy => "I",
            (Mode::Minor, Degree::I) => "i",
            (Mode::Minor, Degree::I64) => "i",
            (Mode::Minor, Degree::II) => "ii°",
            (Mode::Minor, Degree::III) => "III",
            (Mode::Minor, Degree::IV) => "iv",
            (Mode::Minor, Degree::V) => "V",
            (Mode::Minor, Degree::VI) => "VI",
            (Mode::Minor, Degree::VII) => "vii°",
        };
        let fig = match (kind, inv) {
            (ChordKind::Triad, Inversion::Root) => "",
            (ChordKind::Triad, Inversion::First) => "6",
            (ChordKind::Triad, Inversion::Second) => "6/4",
            (ChordKind::Triad, Inversion::Third) => "",
            (ChordKind::Seventh, Inversion::Root) => "7",
            (ChordKind::Seventh, Inversion::First) => "6/5",
            (ChordKind::Seventh, Inversion::Second) => "4/3",
            (ChordKind::Seventh, Inversion::Third) => "4/2",
        };
        format!("{base}{fig}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordKind {
    Triad,
    Seventh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Inversion {
    Root = 0,
    First = 1,
    Second = 2,
    Third = 3,
}

/// Chord quality for harmony constraints (diminished triad, dominant 7th, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    DominantSeventh,
    MinorSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    MajorSeventh,
}

impl ChordQuality {
    pub fn is_diminished(self) -> bool {
        matches!(
            self,
            ChordQuality::DiminishedTriad
                | ChordQuality::DiminishedSeventh
                | ChordQuality::HalfDiminishedSeventh
        )
    }

    pub fn is_major_or_dom(self) -> bool {
        matches!(self, ChordQuality::MajorTriad | ChordQuality::DominantSeventh)
    }
}

/// Abstract chord specification before voice realization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChordSpec {
    pub key: Key,
    pub degree: Degree,
    pub kind: ChordKind,
    pub inversion: Inversion,
    pub picardy: bool,
}

/// Spelled chord members (letter 0..6, accidental) for Root, Third, Fifth, optional Seventh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordTones {
    pub root: (u8, Accidental),
    pub third: (u8, Accidental),
    pub fifth: (u8, Accidental),
    pub seventh: Option<(u8, Accidental)>,
    pub quality: ChordQuality,
}

impl ChordTones {
    pub fn bass_member(self, inv: Inversion) -> Option<(u8, Accidental)> {
        match inv {
            Inversion::Root => Some(self.root),
            Inversion::First => Some(self.third),
            Inversion::Second => Some(self.fifth),
            Inversion::Third => self.seventh,
        }
    }

    pub fn contains_pitch(self, p: Pitch) -> bool {
        let pair = (p.letter(), p.accidental);
        pair == self.root
            || pair == self.third
            || pair == self.fifth
            || self.seventh == Some(pair)
    }

    pub fn member_index(self, p: Pitch) -> Option<u8> {
        let pair = (p.letter(), p.accidental);
        if pair == self.root {
            Some(0)
        } else if pair == self.third {
            Some(1)
        } else if pair == self.fifth {
            Some(2)
        } else if self.seventh == Some(pair) {
            Some(3)
        } else {
            None
        }
    }

    pub fn all_members(self) -> Vec<(u8, Accidental)> {
        let mut v = vec![self.root, self.third, self.fifth];
        if let Some(s) = self.seventh {
            v.push(s);
        }
        v
    }
}

fn spell_interval_above(root: (u8, Accidental), steps: u8, semitones: i16) -> (u8, Accidental) {
    let letter = (root.0 + steps) % 7;
    let root_pc = (LETTER_SEMITONES[root.0 as usize] + root.1.semitones()).rem_euclid(12);
    let target_pc = (root_pc + semitones).rem_euclid(12);
    let nat_pc = LETTER_SEMITONES[letter as usize];
    let mut diff = target_pc - nat_pc;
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

impl ChordSpec {
    /// Compute exact spelled chord tones and quality according to Bach chorale tonal harmony.
    pub fn tones(self) -> ChordTones {
        let key = self.key;
        let step = self.degree.root_step();

        // In minor keys, V has raised leading tone (major triad / dom7) and VII is vii° / vii°7 on raised 7th.
        let root = if key.mode == Mode::Minor && self.degree == Degree::VII {
            key.leading_tone()
        } else {
            key.scale_degree_accidental(step)
        };

        let third = if key.mode == Mode::Minor && self.degree == Degree::V {
            key.leading_tone()
        } else if key.mode == Mode::Minor && self.degree == Degree::I && self.picardy {
            spell_interval_above(root, 2, 4) // major 3rd (Picardy third)
        } else {
            key.scale_degree_accidental((step + 2) % 7)
        };

        let fifth = key.scale_degree_accidental((step + 4) % 7);

        let seventh = if self.kind == ChordKind::Seventh {
            if key.mode == Mode::Minor && self.degree == Degree::VII {
                // Diminished seventh: minor 6th of key (e.g. F in A minor over G#)
                Some(key.scale_degree_accidental(5))
            } else {
                Some(key.scale_degree_accidental((step + 6) % 7))
            }
        } else {
            None
        };

        let quality = classify_quality(root, third, fifth, seventh);
        ChordTones {
            root,
            third,
            fifth,
            seventh,
            quality,
        }
    }

    pub fn roman_label(self) -> String {
        format!(
            "{}:{}",
            self.key.label(),
            self.degree
                .roman(self.key.mode, self.kind, self.inversion, self.picardy)
        )
    }

    pub fn root_letter_acc(self) -> (u8, Accidental) {
        self.tones().root
    }
}

fn pc(la: (u8, Accidental)) -> i16 {
    (LETTER_SEMITONES[la.0 as usize] + la.1.semitones()).rem_euclid(12)
}

fn classify_quality(
    root: (u8, Accidental),
    third: (u8, Accidental),
    fifth: (u8, Accidental),
    seventh: Option<(u8, Accidental)>,
) -> ChordQuality {
    let r = pc(root);
    let i3 = (pc(third) - r).rem_euclid(12);
    let i5 = (pc(fifth) - r).rem_euclid(12);
    match seventh {
        None => match (i3, i5) {
            (4, 7) => ChordQuality::MajorTriad,
            (3, 7) => ChordQuality::MinorTriad,
            (3, 6) => ChordQuality::DiminishedTriad,
            (4, 8) => ChordQuality::AugmentedTriad,
            _ => ChordQuality::MajorTriad,
        },
        Some(s) => {
            let i7 = (pc(s) - r).rem_euclid(12);
            match (i3, i5, i7) {
                (4, 7, 10) => ChordQuality::DominantSeventh,
                (3, 7, 10) => ChordQuality::MinorSeventh,
                (3, 6, 10) => ChordQuality::HalfDiminishedSeventh,
                (3, 6, 9) => ChordQuality::DiminishedSeventh,
                (4, 7, 11) => ChordQuality::MajorSeventh,
                _ => ChordQuality::DominantSeventh,
            }
        }
    }
}

/// Realized 4-part skeletal chord for a quarterbeat (View 1 output).
#[derive(Debug, Clone)]
pub struct SkeletalChord {
    pub beat: usize,
    pub spec: ChordSpec,
    /// Pitches indexed by `Voice` (`[Bass, Tenor, Alto, Soprano]`).
    pub pitches: [Pitch; 4],
    pub is_fermata: bool,
    pub is_phrase_start: bool,
    /// Metric position within a 4/4 measure (0 = beat 1 strong, 1 = beat 2 weak, 2 = beat 3 med-strong, 3 = beat 4 weak).
    pub metric_pos: u8,
    pub heuristic_score: i32,
    pub applied_heuristics: Vec<String>,
}

impl SkeletalChord {
    pub fn is_strong_beat(&self) -> bool {
        self.metric_pos == 0 || self.metric_pos == 2
    }
}

/// Check functional progression validity within the same key (RC12628 §1.1.3 & §1.1.6).
pub fn is_valid_same_key_progression(prev: Degree, curr: Degree, mode: Mode) -> bool {
    if prev == curr && prev != Degree::I64 && prev != Degree::VII {
        return true;
    }
    match prev {
        Degree::I => true,
        Degree::I64 => curr == Degree::V, // RC12628 §1.1.6.3.18: I6/4 must go to V
        Degree::II => matches!(curr, Degree::V | Degree::VII | Degree::I64 | Degree::I),
        Degree::III => match mode {
            Mode::Major => matches!(curr, Degree::VI | Degree::IV | Degree::II | Degree::I),
            Mode::Minor => matches!(curr, Degree::VI | Degree::IV | Degree::VII | Degree::I),
        },
        Degree::IV => matches!(
            curr,
            Degree::V | Degree::VII | Degree::II | Degree::I | Degree::I64
        ),
        Degree::V => matches!(curr, Degree::I | Degree::VI | Degree::VII | Degree::IV),
        Degree::VI => matches!(
            curr,
            Degree::II | Degree::IV | Degree::V | Degree::III | Degree::VII | Degree::I
        ),
        Degree::VII => matches!(curr, Degree::I | Degree::III | Degree::V),
    }
}

/// Check whether a `(prev, curr)` pair forms a valid CHORAL cadence (RC12628 §1.1.6.1).
/// Valid cadences: V-I, VII6-I, I-V, II-V, IV-V, V-VI (V in root pos), IV-I (plagal when sop 6->5 in major).
pub fn is_valid_cadence(
    prev: ChordSpec,
    curr: ChordSpec,
    prev_sop: Pitch,
    curr_sop: Pitch,
    is_final_phrase: bool,
    is_penultimate_phrase: bool,
    home_key: Key,
) -> bool {
    // Phrases must end on a root-position triad (RC12628 §1.1.6.1 p. 252).
    if curr.kind != ChordKind::Triad || curr.inversion != Inversion::Root {
        return false;
    }
    if curr.degree == Degree::I64 || curr.degree == Degree::VII {
        return false;
    }

    // Final phrase of the chorale must end V(root) -> I(root) in the home tonic key.
    if is_final_phrase {
        return prev.key == home_key
            && curr.key == home_key
            && prev.degree == Degree::V
            && prev.inversion == Inversion::Root
            && curr.degree == Degree::I;
    }

    // RC12628 §1.1.6.1: Penultimate phrase should not end on I in the tonic key.
    if is_penultimate_phrase && curr.key == home_key && curr.degree == Degree::I {
        return false;
    }

    // Picardy third only allowed at the final phrase ending (RC12628 §1.1.6.1 p. 253).
    if curr.picardy && !is_final_phrase {
        return false;
    }

    // Standard same-key cadences
    if prev.key == curr.key {
        let k = curr.key;
        return match (prev.degree, curr.degree) {
            // Authentic V -> I (penultimate V in root or first inversion)
            (Degree::V, Degree::I) => {
                matches!(prev.inversion, Inversion::Root | Inversion::First)
            }
            // VII6 -> I (VII must be in first inversion)
            (Degree::VII, Degree::I) => prev.inversion == Inversion::First,
            // Half cadences: I-V, II-V, IV-V (ending on root-position V triad)
            (Degree::I | Degree::II | Degree::IV | Degree::VI, Degree::V) => true,
            // Deceptive cadence: V(root) -> VI
            (Degree::V, Degree::VI) => prev.inversion == Inversion::Root,
            // Plagal cadence: IV -> I in major when soprano moves 6 -> 5
            (Degree::IV, Degree::I) => {
                k.mode == Mode::Major
                    && k.degree_of_letter(prev_sop.letter()) == 5
                    && k.degree_of_letter(curr_sop.letter()) == 4
            }
            _ => false,
        };
    }

    // Phrygian / key-change half-cadence exception (RC12628 §1.1.6.1 p. 251):
    // e.g., entering V of relative minor or dominant key via its own V or VII.
    if curr.degree == Degree::V && prev.degree == Degree::V {
        return prev.inversion == Inversion::Root;
    }

    false
}
