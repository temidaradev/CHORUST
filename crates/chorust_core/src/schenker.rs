use crate::chord::{Degree, Inversion, SkeletalChord};
use crate::notation::{ChoraleInput, FundamentalProgression};
use crate::pitch::Pitch;

/// Symbol kind emitted by CHORAL's Schenkerian bottom-up parser (RC12628 §2.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchenkerSlurKind {
    /// `(s x y)` — stepwise or local structural connection.
    Step,
    /// `(lp x y)` — linear progression span (Zug).
    LinearProgression,
    /// `(td x y)` — tonic-to-dominant bass arpeggiation (Bassbrechung).
    TonicDominant,
    /// `(dt x y)` — dominant-to-tonic bass resolution.
    DominantTonic,
    /// Fundamental line (Urlinie) structural tone connection (e.g. 5-4-3-2-1).
    Urlinie,
}

impl SchenkerSlurKind {
    pub fn symbol(self) -> &'static str {
        match self {
            SchenkerSlurKind::Step => "s",
            SchenkerSlurKind::LinearProgression => "lp",
            SchenkerSlurKind::TonicDominant => "td",
            SchenkerSlurKind::DominantTonic => "dt",
            SchenkerSlurKind::Urlinie => "urlinie",
        }
    }
}

/// A hierarchical slur between two skeletal beat indices (`from_beat` .. `to_beat`).
#[derive(Debug, Clone)]
pub struct SchenkerSlur {
    pub kind: SchenkerSlurKind,
    pub from_beat: usize,
    pub to_beat: usize,
    pub from_pitch: Pitch,
    pub to_pitch: Pitch,
    /// Nesting level (0 = foreground/surface, higher = deeper structural level).
    pub level: u8,
    pub label: String,
}

/// Complete View 6 (Schenkerian Analysis) output for Soprano (Descant) and Bass.
#[derive(Debug, Clone)]
pub struct SchenkerAnalysis {
    pub fundamental_progression: String,
    pub descant_slurs: Vec<SchenkerSlur>,
    pub bass_slurs: Vec<SchenkerSlur>,
    /// Beat indices forming the detected Urlinie descent (e.g. 5-4-3-2-1 or 3-2-1).
    pub urlinie_beats: Vec<(usize, u8)>,
    /// Summary lines for the inspector.
    pub summary: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState {
    Uncommitted,
    LinearProgression { dir: i16, tilted: bool },
    Dominant,
}

#[derive(Debug, Clone, Copy)]
struct StackFrame {
    state: ParserState,
    begin_beat: usize,
    last_beat: usize,
    last_pitch: Pitch,
}

/// Run CHORAL View 6 (Schenkerian Analysis) on the realized Descant (Soprano) and Bass lines
/// following the stack-based bottom-up parser described in RC12628 §2.2.
pub fn analyze_schenker(input: &ChoraleInput, skeleton: &[SkeletalChord]) -> SchenkerAnalysis {
    let descant_slurs = parse_voice_line(skeleton, 3, false);
    let bass_slurs = parse_voice_line(skeleton, 0, true);
    let (urlinie_beats, mut urlinie_slurs) = extract_urlinie(input, skeleton);

    let mut all_descant = descant_slurs;
    all_descant.append(&mut urlinie_slurs);

    let lp_sop = all_descant
        .iter()
        .filter(|s| s.kind == SchenkerSlurKind::LinearProgression)
        .count();
    let lp_bass = bass_slurs
        .iter()
        .filter(|s| s.kind == SchenkerSlurKind::LinearProgression)
        .count();
    let bass_arp = bass_slurs
        .iter()
        .filter(|s| matches!(s.kind, SchenkerSlurKind::TonicDominant | SchenkerSlurKind::DominantTonic))
        .count();

    let urlinie_desc = if urlinie_beats.is_empty() {
        "none detected".to_string()
    } else {
        urlinie_beats
            .iter()
            .map(|(b, deg)| format!("^{deg}@b{}", b + 1))
            .collect::<Vec<_>>()
            .join(" → ")
    };

    let summary = vec![
        format!(
            "Target Urlinie ({}): {}",
            input.fund_prog.as_str(),
            urlinie_desc
        ),
        format!(
            "Descant (Soprano): {} linear progressions (lp), {} total slurs",
            lp_sop,
            all_descant.len()
        ),
        format!(
            "Bass (Bassbrechung): {} linear progressions (lp), {} I–V–I arpeggiations (td/dt)",
            lp_bass, bass_arp
        ),
    ];

    SchenkerAnalysis {
        fundamental_progression: input.fund_prog.as_str().to_string(),
        descant_slurs: all_descant,
        bass_slurs,
        urlinie_beats,
        summary,
    }
}

fn parse_voice_line(skeleton: &[SkeletalChord], voice_idx: usize, is_bass: bool) -> Vec<SchenkerSlur> {
    if skeleton.len() < 2 {
        return Vec::new();
    }

    let mut slurs: Vec<SchenkerSlur> = Vec::new();
    let mut stack: Vec<StackFrame> = vec![StackFrame {
        state: ParserState::Uncommitted,
        begin_beat: 0,
        last_beat: 0,
        last_pitch: skeleton[0].pitches[voice_idx],
    }];

    for b in 1..skeleton.len() {
        let curr_pitch = skeleton[b].pitches[voice_idx];
        let curr_chord = &skeleton[b];
        let top = *stack.last().unwrap();
        let diff = top.last_pitch.diatonic_diff(curr_pitch);

        // Bass register transfer (octave jump treated as pitch repetition per RC12628 §2.2.4.5)
        let is_repeat = diff == 0 || (is_bass && diff.abs() == 7);

        // Check whether current note satisfies expectation of stack[top - 1]
        let pops_to_parent = if stack.len() >= 2 {
            let parent = stack[stack.len() - 2];
            let p_diff = parent.last_pitch.diatonic_diff(curr_pitch);
            p_diff.abs() <= 1 || (is_bass && p_diff.abs() == 7)
        } else {
            false
        };

        if pops_to_parent && stack.len() >= 2 {
            let finished = stack.pop().unwrap();
            if finished.begin_beat < finished.last_beat {
                let kind = match finished.state {
                    ParserState::Dominant => SchenkerSlurKind::DominantTonic,
                    _ => SchenkerSlurKind::LinearProgression,
                };
                slurs.push(SchenkerSlur {
                    kind,
                    from_beat: finished.begin_beat,
                    to_beat: b,
                    from_pitch: skeleton[finished.begin_beat].pitches[voice_idx],
                    to_pitch: curr_pitch,
                    level: (stack.len() as u8).min(4),
                    label: format!(
                        "({} b{} b{})",
                        kind.symbol(),
                        finished.begin_beat + 1,
                        b + 1
                    ),
                });
            }
            if let Some(parent) = stack.last_mut() {
                parent.last_beat = b;
                parent.last_pitch = curr_pitch;
            }
            continue;
        }

        // Bass I-V and V-I structural Bassbrechung (RC12628 §2.2.3.4.3 & §2.2.3.5.2)
        if is_bass {
            let prev_chord = &skeleton[top.last_beat];
            let is_iv = prev_chord.spec.degree == Degree::I
                && prev_chord.spec.inversion == Inversion::Root
                && curr_chord.spec.degree == Degree::V
                && curr_chord.spec.inversion == Inversion::Root
                && prev_chord.spec.key == curr_chord.spec.key;
            let is_vi = matches!(top.state, ParserState::Dominant)
                && curr_chord.spec.degree == Degree::I
                && curr_chord.spec.inversion == Inversion::Root
                && prev_chord.spec.key == curr_chord.spec.key;

            if is_vi {
                slurs.push(SchenkerSlur {
                    kind: SchenkerSlurKind::DominantTonic,
                    from_beat: top.last_beat,
                    to_beat: b,
                    from_pitch: top.last_pitch,
                    to_pitch: curr_pitch,
                    level: 2,
                    label: format!("(dt b{} b{})", top.last_beat + 1, b + 1),
                });
                if stack.len() > 1 {
                    stack.pop();
                }
                if let Some(parent) = stack.last_mut() {
                    parent.state = ParserState::Uncommitted;
                    parent.last_beat = b;
                    parent.last_pitch = curr_pitch;
                }
                continue;
            } else if is_iv && stack.len() < 6 {
                slurs.push(SchenkerSlur {
                    kind: SchenkerSlurKind::TonicDominant,
                    from_beat: top.last_beat,
                    to_beat: b,
                    from_pitch: top.last_pitch,
                    to_pitch: curr_pitch,
                    level: 2,
                    label: format!("(td b{} b{})", top.last_beat + 1, b + 1),
                });
                stack.push(StackFrame {
                    state: ParserState::Dominant,
                    begin_beat: top.last_beat,
                    last_beat: b,
                    last_pitch: curr_pitch,
                });
                continue;
            }
        }

        if is_repeat {
            let frame = stack.last_mut().unwrap();
            frame.last_beat = b;
            frame.last_pitch = curr_pitch;
        } else if diff.abs() == 1 {
            // Stepwise motion
            match top.state {
                ParserState::Uncommitted | ParserState::Dominant => {
                    let frame = stack.last_mut().unwrap();
                    frame.state = ParserState::LinearProgression {
                        dir: diff.signum(),
                        tilted: false,
                    };
                    frame.last_beat = b;
                    frame.last_pitch = curr_pitch;
                }
                ParserState::LinearProgression { dir, tilted } => {
                    if diff.signum() == dir {
                        let frame = stack.last_mut().unwrap();
                        frame.last_beat = b;
                        frame.last_pitch = curr_pitch;
                    } else if !tilted {
                        // Tilted linear progression (RC12628 §2.2.3.6.3)
                        if top.begin_beat < top.last_beat {
                            slurs.push(SchenkerSlur {
                                kind: SchenkerSlurKind::LinearProgression,
                                from_beat: top.begin_beat,
                                to_beat: top.last_beat,
                                from_pitch: skeleton[top.begin_beat].pitches[voice_idx],
                                to_pitch: top.last_pitch,
                                level: 1,
                                label: format!("(lp b{} b{})", top.begin_beat + 1, top.last_beat + 1),
                            });
                        }
                        let frame = stack.last_mut().unwrap();
                        frame.state = ParserState::LinearProgression {
                            dir: diff.signum(),
                            tilted: true,
                        };
                        frame.begin_beat = top.last_beat;
                        frame.last_beat = b;
                        frame.last_pitch = curr_pitch;
                    } else if stack.len() < 6 {
                        stack.push(StackFrame {
                            state: ParserState::LinearProgression {
                                dir: diff.signum(),
                                tilted: false,
                            },
                            begin_beat: top.last_beat,
                            last_beat: b,
                            last_pitch: curr_pitch,
                        });
                    }
                }
            }
        } else {
            // Skip > 2nd: close active linear progression if >= 2 notes and push new uncommitted frame
            if let ParserState::LinearProgression { .. } = top.state {
                if top.begin_beat < top.last_beat {
                    slurs.push(SchenkerSlur {
                        kind: SchenkerSlurKind::LinearProgression,
                        from_beat: top.begin_beat,
                        to_beat: top.last_beat,
                        from_pitch: skeleton[top.begin_beat].pitches[voice_idx],
                        to_pitch: top.last_pitch,
                        level: 1,
                        label: format!("(lp b{} b{})", top.begin_beat + 1, top.last_beat + 1),
                    });
                }
            }
            if stack.len() < 6 {
                stack.push(StackFrame {
                    state: ParserState::Uncommitted,
                    begin_beat: b,
                    last_beat: b,
                    last_pitch: curr_pitch,
                });
            } else if let Some(frame) = stack.last_mut() {
                frame.state = ParserState::Uncommitted;
                frame.begin_beat = b;
                frame.last_beat = b;
                frame.last_pitch = curr_pitch;
            }
        }
    }

    // Flush remaining linear progressions on stack
    while let Some(frame) = stack.pop() {
        if let ParserState::LinearProgression { .. } = frame.state {
            if frame.begin_beat < frame.last_beat {
                slurs.push(SchenkerSlur {
                    kind: SchenkerSlurKind::LinearProgression,
                    from_beat: frame.begin_beat,
                    to_beat: frame.last_beat,
                    from_pitch: skeleton[frame.begin_beat].pitches[voice_idx],
                    to_pitch: frame.last_pitch,
                    level: 1,
                    label: format!("(lp b{} b{})", frame.begin_beat + 1, frame.last_beat + 1),
                });
            }
        }
    }

    slurs.sort_by_key(|s| (s.from_beat, s.to_beat));
    slurs
}

/// Detect the descending fundamental line (Urlinie: 3-2-1, 5-4-3-2-1, or 8-7-6-5-4-3-2-1)
/// resolving to the tonic on the final chord (RC12628 §2.2.4.4 & §2.2.4.8).
fn extract_urlinie(
    input: &ChoraleInput,
    skeleton: &[SkeletalChord],
) -> (Vec<(usize, u8)>, Vec<SchenkerSlur>) {
    let target_degrees: Vec<u8> = match input.fund_prog {
        FundamentalProgression::Third => vec![3, 2, 1],
        FundamentalProgression::Fifth => vec![5, 4, 3, 2, 1],
        FundamentalProgression::Octave => vec![8, 7, 6, 5, 4, 3, 2, 1],
    };

    let tonic_d = input.tonic_pitch.diatonic;
    let mut found: Vec<(usize, u8)> = Vec::new();
    let mut next_idx = 0usize;

    for (b, chord) in skeleton.iter().enumerate() {
        if next_idx >= target_degrees.len() {
            break;
        }
        let wanted_deg = target_degrees[next_idx];
        let wanted_d = tonic_d + (wanted_deg as i16 - 1);
        let sop_d = chord.pitches[3].diatonic;
        // Accept the target Urlinie tone in the tonic octave (or octave above/below if melody sits there)
        if sop_d == wanted_d || sop_d == wanted_d + 7 || sop_d == wanted_d - 7 {
            // For ^1, prefer the final cadence chord
            if wanted_deg == 1 && b + 1 < skeleton.len() {
                continue;
            }
            found.push((b, wanted_deg));
            next_idx += 1;
        }
    }

    // If final ^1 wasn't matched because the last soprano note ended on ^1 in another octave, attach last beat
    if next_idx + 1 == target_degrees.len() {
        if let Some((last_b, last_ch)) = skeleton.iter().enumerate().last() {
            if input.key.degree_of_letter(last_ch.pitches[3].letter()) == 0 {
                found.push((last_b, 1));
            }
        }
    }

    let mut slurs = Vec::new();
    for pair in found.windows(2) {
        let (b0, d0) = pair[0];
        let (b1, d1) = pair[1];
        slurs.push(SchenkerSlur {
            kind: SchenkerSlurKind::Urlinie,
            from_beat: b0,
            to_beat: b1,
            from_pitch: skeleton[b0].pitches[3],
            to_pitch: skeleton[b1].pitches[3],
            level: 3,
            label: format!("Urlinie ^{d0} → ^{d1}"),
        });
    }

    (found, slurs)
}
