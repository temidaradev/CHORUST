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
    /// Ascending melodic minor degrees with raised 6th (`IIu`, `IVu`) and natural minor v (`Vd`).
    IIu,
    IVu,
    Vd,
}

impl Degree {
    pub const ALL: [Degree; 11] = [
        Degree::I,
        Degree::II,
        Degree::III,
        Degree::IV,
        Degree::V,
        Degree::VI,
        Degree::VII,
        Degree::I64,
        Degree::IIu,
        Degree::IVu,
        Degree::Vd,
    ];

    pub fn is_melodic_minor_only(self) -> bool {
        matches!(self, Degree::IIu | Degree::IVu | Degree::Vd)
    }

    /// Scale step 0..6 of the root in the current key.
    pub fn root_step(self) -> u8 {
        match self {
            Degree::I | Degree::I64 => 0,
            Degree::II | Degree::IIu => 1,
            Degree::III => 2,
            Degree::IV | Degree::IVu => 3,
            Degree::V | Degree::Vd => 4,
            Degree::VI => 5,
            Degree::VII => 6,
        }
    }

    pub fn roman(self, mode: Mode, kind: ChordKind, inv: Inversion, picardy: bool) -> String {
        let base = match (mode, self) {
            (Mode::Major, Degree::I | Degree::I64) => "I",
            (Mode::Major, Degree::II | Degree::IIu) => "ii",
            (Mode::Major, Degree::III) => "iii",
            (Mode::Major, Degree::IV | Degree::IVu) => "IV",
            (Mode::Major, Degree::V | Degree::Vd) => "V",
            (Mode::Major, Degree::VI) => "vi",
            (Mode::Major, Degree::VII) => "vii°",
            (Mode::Minor, Degree::I) if picardy => "I",
            (Mode::Minor, Degree::I | Degree::I64) => "i",
            (Mode::Minor, Degree::II) => "ii°",
            (Mode::Minor, Degree::IIu) => "ii",
            (Mode::Minor, Degree::III) => "III",
            (Mode::Minor, Degree::IV) => "iv",
            (Mode::Minor, Degree::IVu) => "IV",
            (Mode::Minor, Degree::V) => "V",
            (Mode::Minor, Degree::Vd) => "v",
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
        let p_pc = p.pitch_class() as i16;
        let eq = |la: (u8, Accidental)| pc(la) == p_pc;
        eq(self.root)
            || eq(self.third)
            || eq(self.fifth)
            || self.seventh.map_or(false, eq)
    }

    pub fn member_index(self, p: Pitch) -> Option<u8> {
        let p_pc = p.pitch_class() as i16;
        if pc(self.root) == p_pc {
            Some(0)
        } else if pc(self.third) == p_pc {
            Some(1)
        } else if pc(self.fifth) == p_pc {
            Some(2)
        } else if self.seventh.map_or(false, |s| pc(s) == p_pc) {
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
        } else if key.mode == Mode::Minor && self.degree == Degree::IVu {
            key.raised_sixth()
        } else if key.mode == Mode::Minor && self.degree == Degree::I && self.picardy {
            spell_interval_above(root, 2, 4) // major 3rd (Picardy third)
        } else {
            key.scale_degree_accidental((step + 2) % 7)
        };

        let fifth = if key.mode == Mode::Minor && self.degree == Degree::IIu {
            key.raised_sixth()
        } else {
            key.scale_degree_accidental((step + 4) % 7)
        };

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
        Degree::II | Degree::IIu => matches!(curr, Degree::V | Degree::VII | Degree::I64 | Degree::I),
        Degree::III => match mode {
            Mode::Major => matches!(curr, Degree::VI | Degree::IV | Degree::II | Degree::I),
            Mode::Minor => matches!(curr, Degree::VI | Degree::IV | Degree::VII | Degree::I),
        },
        Degree::IV | Degree::IVu => matches!(
            curr,
            Degree::V | Degree::VII | Degree::II | Degree::IIu | Degree::I | Degree::I64
        ),
        Degree::V => matches!(curr, Degree::I | Degree::VI | Degree::VII | Degree::IV),
        Degree::Vd => matches!(curr, Degree::IV | Degree::VI | Degree::I | Degree::II),
        Degree::VI => matches!(
            curr,
            Degree::II | Degree::IV | Degree::V | Degree::III | Degree::VII | Degree::I
        ),
        Degree::VII => matches!(curr, Degree::I | Degree::III | Degree::V),
    }
}

/// Declarative BSL-style table of Ebcioğlu's 10 Bachian Clichés (RC12628 §1.1.5, pp. 255–258).
/// Matches 3-beat soprano scale-degree patterns (0=tonic..6=leading) to characteristic Bach progressions.
#[derive(Debug, Clone, Copy)]
pub struct BachCliche {
    pub id: u8,
    pub name: &'static str,
    pub is_cadence: bool,
    pub sop_degrees: [u8; 3],
    pub chords: [(Degree, Inversion); 3],
    pub force_suspension_at_step2: bool,
}

pub const BACH_CLICHES: [BachCliche; 10] = [
    // Cadence clichés #1–#8 (RC12628 §1.1.5)
    BachCliche { id: 1, name: "Cliche #1: ii6-V-I (3-2-1)", is_cadence: true, sop_degrees: [2, 1, 0], chords: [(Degree::II, Inversion::First), (Degree::V, Inversion::Root), (Degree::I, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 2, name: "Cliche #2: I6/4-V-I (3-2-1)", is_cadence: true, sop_degrees: [2, 1, 0], chords: [(Degree::I64, Inversion::Second), (Degree::V, Inversion::Root), (Degree::I, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 3, name: "Cliche #3: IV-V-I (1-7-1)", is_cadence: true, sop_degrees: [0, 6, 0], chords: [(Degree::IV, Inversion::Root), (Degree::V, Inversion::Root), (Degree::I, Inversion::Root)], force_suspension_at_step2: true },
    BachCliche { id: 4, name: "Cliche #4: ii6-V-I (2-2-1)", is_cadence: true, sop_degrees: [1, 1, 0], chords: [(Degree::II, Inversion::First), (Degree::V, Inversion::Root), (Degree::I, Inversion::Root)], force_suspension_at_step2: true },
    BachCliche { id: 5, name: "Cliche #5: IV6-V-I (6-7-1)", is_cadence: true, sop_degrees: [5, 6, 0], chords: [(Degree::IV, Inversion::First), (Degree::V, Inversion::Root), (Degree::I, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 6, name: "Cliche #6: IV-V-vi deceptive (1-7-1)", is_cadence: true, sop_degrees: [0, 6, 0], chords: [(Degree::IV, Inversion::Root), (Degree::V, Inversion::Root), (Degree::VI, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 7, name: "Cliche #7: ii6-I6/4-V half (6-5-5)", is_cadence: true, sop_degrees: [5, 4, 4], chords: [(Degree::II, Inversion::First), (Degree::I64, Inversion::Second), (Degree::V, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 8, name: "Cliche #8: iv6-V Phrygian half (6-5-5)", is_cadence: true, sop_degrees: [5, 4, 4], chords: [(Degree::IV, Inversion::First), (Degree::V, Inversion::Root), (Degree::V, Inversion::Root)], force_suspension_at_step2: true },
    // Mid-phrase clichés #9–#10 (RC12628 §1.1.5 p. 257)
    BachCliche { id: 9, name: "Cliche #9: IV-V6-I (6-7-1 mid)", is_cadence: false, sop_degrees: [5, 6, 0], chords: [(Degree::IV, Inversion::Root), (Degree::V, Inversion::First), (Degree::I, Inversion::Root)], force_suspension_at_step2: false },
    BachCliche { id: 10, name: "Cliche #10: I-vii°6-I6 passing (1-2-3)", is_cadence: false, sop_degrees: [0, 1, 2], chords: [(Degree::I, Inversion::Root), (Degree::VII, Inversion::First), (Degree::I, Inversion::First)], force_suspension_at_step2: false },
];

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
