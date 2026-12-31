use crate::pitch::{Accidental, Key, Mode, Pitch};

/// Soprano beat-level fill-in state override from CHORAL's preprocessor (RC12628 §2.1.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SopranoStateHint {
    Normal,
    Suspension,
    Descending,
}

/// Schenkerian Urlinie fundamental progression type (`fundprog` in RC12628 §2.1.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FundamentalProgression {
    Third,  // 3-2-1
    Fifth,  // 5-4-3-2-1
    Octave, // 8-7-6-5-4-3-2-1
}

impl FundamentalProgression {
    pub fn as_str(self) -> &'static str {
        match self {
            FundamentalProgression::Third => "third",
            FundamentalProgression::Fifth => "fifth",
            FundamentalProgression::Octave => "octave",
        }
    }
}

/// One quarterbeat of soprano input for CHORAL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SopranoBeat {
    /// Pitch on the strong (first) eighth of this quarterbeat.
    pub strong: Pitch,
    /// Optional pitch on the weak (second) eighth if subdivided into two eighths.
    /// `None` means the strong note is held through the whole quarterbeat.
    pub weak: Option<Pitch>,
    /// True if the strong note continues (ties) the previous quarterbeat's note.
    pub tied_from_prev: bool,
    /// True if a fermata (phrase ending) sits on this beat.
    pub fermata: bool,
    /// State hint for fill-in (NORM / SUSP / DESC).
    pub state_hint: SopranoStateHint,
}

impl SopranoBeat {
    /// The harmonic skeletal soprano pitch for this quarterbeat.
    pub fn skeletal_pitch(&self) -> Pitch {
        self.strong
    }
}

/// Complete chorale melody input in CHORAL format.
#[derive(Debug, Clone)]
pub struct ChoraleInput {
    pub title: String,
    pub choral_no: u32,
    pub anacrusis: bool,
    pub tonic_pitch: Pitch,
    pub key: Key,
    pub fund_prog: FundamentalProgression,
    pub bpm: u32,
    pub beats: Vec<SopranoBeat>,
}

impl ChoraleInput {
    /// Serialize back to Kemal Ebcioğlu's original CHORAL BSL preprocessor syntax (RC12628 §2.1.2.2).
    pub fn to_choral_solfege(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("anacrusis {}\n", if self.anacrusis { 1 } else { 0 }));
        out.push_str(&format!("tonic {}\n", self.tonic_pitch.solfege_name()));
        out.push_str(&format!("fundprog {}\n", self.fund_prog.as_str()));
        out.push_str(&format!("choralno {}\n", self.choral_no));
        out.push_str("%%\n");

        for (idx, beat) in self.beats.iter().enumerate() {
            if beat.state_hint == SopranoStateHint::Suspension {
                out.push_str("SUSP ");
            } else if beat.state_hint == SopranoStateHint::Descending {
                out.push_str("DESC ");
            }
            if beat.fermata {
                out.push_str("! ");
            }
            if let Some(weak) = beat.weak {
                if beat.tied_from_prev {
                    out.push_str(&format!("(' {}) ", weak.solfege_name()));
                } else {
                    out.push_str(&format!(
                        "({} {}) ",
                        beat.strong.solfege_name(),
                        weak.solfege_name()
                    ));
                }
            } else if beat.tied_from_prev {
                out.push_str("' ");
            } else {
                out.push_str(&format!("{} ", beat.strong.solfege_name()));
            }
            if beat.fermata && idx + 1 < self.beats.len() {
                out.push('\n');
            }
        }
        out.push('\n');
        out
    }
}

/// Parse a fixed-do solfège note symbol like `do5`, `fa#5`, `sib4`, `la4`.
pub fn parse_solfege_note(tok: &str) -> Result<Pitch, String> {
    let s = tok.trim().to_ascii_lowercase();
    let (letter, rest) = if let Some(r) = s.strip_prefix("sol") {
        (4u8, r)
    } else if let Some(r) = s.strip_prefix("do") {
        (0u8, r)
    } else if let Some(r) = s.strip_prefix("re") {
        (1u8, r)
    } else if let Some(r) = s.strip_prefix("mi") {
        (2u8, r)
    } else if let Some(r) = s.strip_prefix("fa") {
        (3u8, r)
    } else if let Some(r) = s.strip_prefix("la") {
        (5u8, r)
    } else if let Some(r) = s.strip_prefix("si") {
        (6u8, r)
    } else {
        // Also accept letter notation like c5, f#4, bb4 for user convenience
        let mut chars = s.chars();
        let first = chars
            .next()
            .ok_or_else(|| "empty note token".to_string())?;
        let letter = match first {
            'c' => 0,
            'd' => 1,
            'e' => 2,
            'f' => 3,
            'g' => 4,
            'a' => 5,
            'b' => 6,
            _ => return Err(format!("unknown pitch token: {tok}")),
        };
        (letter, chars.as_str())
    };

    let (acc, oct_str) = if let Some(r) = rest.strip_prefix('#') {
        (Accidental::Sharp, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (Accidental::Flat, r)
    } else {
        (Accidental::Natural, rest)
    };

    let octave: i16 = oct_str
        .parse()
        .map_err(|_| format!("invalid octave in note token: {tok}"))?;

    Ok(Pitch::new(octave, letter, acc))
}

/// Parse Kemal Ebcioğlu's original CHORAL BSL preprocessor input (RC12628 §2.1.2.2).
pub fn parse_choral_solfege(input: &str) -> Result<ChoraleInput, String> {
    let mut anacrusis = false;
    let mut tonic_pitch = Pitch::new(4, 0, Accidental::Natural); // C4
    let mut fund_prog = FundamentalProgression::Fifth;
    let mut choral_no = 0u32;
    let mut title = String::from("Custom Chorale");

    let (header, body) = match input.split_once("%%") {
        Some((h, b)) => (h, b),
        None => ("", input),
    };

    for line in header.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        match parts[0].to_ascii_lowercase().as_str() {
            "anacrusis" => anacrusis = parts[1] != "0",
            "tonic" => tonic_pitch = parse_solfege_note(parts[1])?,
            "fundprog" => {
                fund_prog = match parts[1].to_ascii_lowercase().as_str() {
                    "third" => FundamentalProgression::Third,
                    "fifth" => FundamentalProgression::Fifth,
                    "octave" => FundamentalProgression::Octave,
                    other => return Err(format!("unknown fundprog: {other}")),
                };
            }
            "choralno" => {
                choral_no = parts[1]
                    .parse()
                    .map_err(|_| format!("invalid choralno: {}", parts[1]))?;
            }
            "title" => {
                title = parts[1..].join(" ");
            }
            _ => {}
        }
    }

    let mode = if tonic_pitch.letter() == 5 {
        Mode::Minor
    } else {
        Mode::Major
    };
    let key = Key::new(tonic_pitch.letter(), tonic_pitch.accidental, mode);

    // Tokenize body while keeping `(`, `)`, `!`, `'` as separate tokens
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in body.chars() {
        match ch {
            '(' | ')' | '!' | '\'' => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                tokens.push(ch.to_string());
            }
            c if c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    let mut beats: Vec<SopranoBeat> = Vec::new();
    let mut i = 0usize;
    let mut next_fermata = false;
    let mut next_hint = SopranoStateHint::Normal;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "!" => {
                next_fermata = true;
                i += 1;
            }
            "NORM" => {
                next_hint = SopranoStateHint::Normal;
                i += 1;
            }
            "SUSP" => {
                next_hint = SopranoStateHint::Suspension;
                i += 1;
            }
            "DESC" => {
                next_hint = SopranoStateHint::Descending;
                i += 1;
            }
            "'" => {
                let prev = beats
                    .last()
                    .ok_or_else(|| "continuation `'` without preceding note".to_string())?;
                let carry_pitch = prev.weak.unwrap_or(prev.strong);
                // If the previous beat had a fermata and this is just extending the fermata hold,
                // keep the fermata on the held note (or mark tied quarterbeat).
                let is_fermata_hold = prev.fermata && !next_fermata;
                if is_fermata_hold {
                    // In RC12628, `! mi5 ' '` denotes a dotted half note fermata:
                    // keep one skeletal chord on the fermata beat (matching CHORAL's preprocessor).
                    i += 1;
                    continue;
                }
                beats.push(SopranoBeat {
                    strong: carry_pitch,
                    weak: None,
                    tied_from_prev: true,
                    fermata: next_fermata,
                    state_hint: next_hint,
                });
                next_fermata = false;
                next_hint = SopranoStateHint::Normal;
                i += 1;
            }
            "(" => {
                // Eighth-note pair: `(note1 note2)` or `(' note2)`
                if i + 3 >= tokens.len() || tokens[i + 3] != ")" {
                    return Err("malformed eighth-note pair `( ... )`".to_string());
                }
                let (strong, tied) = if tokens[i + 1] == "'" {
                    let prev = beats
                        .last()
                        .ok_or_else(|| "continuation `(' ...)` without preceding note".to_string())?;
                    (prev.weak.unwrap_or(prev.strong), true)
                } else {
                    (parse_solfege_note(&tokens[i + 1])?, false)
                };
                let weak = parse_solfege_note(&tokens[i + 2])?;
                beats.push(SopranoBeat {
                    strong,
                    weak: Some(weak),
                    tied_from_prev: tied,
                    fermata: next_fermata,
                    state_hint: next_hint,
                });
                next_fermata = false;
                next_hint = SopranoStateHint::Normal;
                i += 4;
            }
            tok => {
                let pitch = parse_solfege_note(tok)?;
                beats.push(SopranoBeat {
                    strong: pitch,
                    weak: None,
                    tied_from_prev: false,
                    fermata: next_fermata,
                    state_hint: next_hint,
                });
                next_fermata = false;
                next_hint = SopranoStateHint::Normal;
                i += 1;
            }
        }
    }

    if beats.len() < 2 {
        return Err("chorale must contain at least 2 beats".to_string());
    }

    // Ensure the last beat has a fermata so cadence logic always closes cleanly.
    if let Some(last) = beats.last_mut() {
        last.fermata = true;
    }

    Ok(ChoraleInput {
        title,
        choral_no,
        anacrusis,
        tonic_pitch,
        key,
        fund_prog,
        bpm: 82,
        beats,
    })
}

/// Built-in classic Lutheran chorale melodies (in C major and A minor, including RC12628's No. 33).
pub fn builtin_presets() -> Vec<ChoraleInput> {
    let sources = [
        (
            "BWV 270 — Befiehl du deine Wege (RC12628 No. 33)",
            r#"title BWV 270 — Befiehl du deine Wege (RC12628 No. 33)
anacrusis 1
tonic la4
fundprog fifth
choralno 33
%%
(la4 si4) do5 si4 do5 re5 ! mi5 ' '
sol5 fa#5 mi5 mi5 re#5 ! mi5 ' '
mi5 fa#5 sol5 (la5 sol5) fa#5 sol5 (' fa5) ! mi5
mi5 re5 do5 NORM do5 si4 ! do5 ' '
(mi5 re5) do5 re5 mi5 re5 do5 ' ! si4
do5 re5 do5 si4 si4 ! la4 ' '
"#,
        ),
        (
            "BWV 227 — Jesu, meine Freude (A minor)",
            r#"title BWV 227 — Jesu, meine Freude
anacrusis 0
tonic la4
fundprog fifth
choralno 210
%%
mi5 mi5 re5 do5 si4 ! la4 '
mi5 fa5 sol5 fa5 mi5 ! mi5 '
mi5 fa5 sol5 la5 sol5 fa5 ! mi5 '
re5 do5 si4 si4 ! la4 '
"#,
        ),
        (
            "BWV 269 — Aus meines Herzens Grunde (C major)",
            r#"title BWV 269 — Aus meines Herzens Grunde
anacrusis 1
tonic do5
fundprog fifth
choralno 29
%%
do5 mi5 sol5 fa5 mi5 re5 ! do5 '
mi5 fa5 sol5 la5 sol5 fa5 ! mi5 '
sol5 la5 sol5 fa5 mi5 re5 ! do5 '
re5 mi5 fa5 mi5 re5 re5 ! do5 '
"#,
        ),
        (
            "BWV 314 — Gelobet seist du, Jesu Christ (C major)",
            r#"title BWV 314 — Gelobet seist du, Jesu Christ
anacrusis 1
tonic do5
fundprog third
choralno 106
%%
sol4 do5 do5 re5 mi5 re5 ! do5 '
mi5 fa5 sol5 la5 sol5 fa5 ! mi5 '
sol5 fa5 mi5 re5 do5 re5 ! mi5 '
fa5 mi5 re5 do5 re5 si4 ! do5 '
"#,
        ),
        (
            "BWV 434 — Wer nur den lieben Gott lässt walten (A minor)",
            r#"title BWV 434 — Wer nur den lieben Gott lässt walten
anacrusis 1
tonic la4
fundprog fifth
choralno 370
%%
mi4 la4 si4 do5 si4 la4 si4 sol#4 ! mi4 '
si4 do5 re5 do5 si4 ! la4 '
do5 re5 mi5 mi5 re5 do5 ! si4 '
mi5 re5 do5 si4 si4 ! la4 '
"#,
        ),
    ];

    sources
        .iter()
        .filter_map(|(_, src)| parse_choral_solfege(src).ok())
        .collect()
}
