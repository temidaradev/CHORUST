use crate::chord::{Degree, Inversion, SkeletalChord};
use crate::notation::{ChoraleInput, SopranoStateHint};
use crate::pitch::{Key, Pitch};

/// State of a single voice in CHORAL's Fill-In View state machine (RC12628 §2.1.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillInState {
    Normal,
    Suspension,
    Descending,
}

impl FillInState {
    pub fn as_str(self) -> &'static str {
        match self {
            FillInState::Normal => "normal",
            FillInState::Suspension => "suspension",
            FillInState::Descending => "descending",
        }
    }
}

/// Kind of eighth-note ornament emitted by the Fill-In View.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrnamentKind {
    Skeletal,
    PassingNote,
    Suspension,
    AccentedPassing,
    NeighborNote,
    Anticipation,
    ConsonantSkip,
}

impl OrnamentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OrnamentKind::Skeletal => "skeletal",
            OrnamentKind::PassingNote => "passing",
            OrnamentKind::Suspension => "suspension",
            OrnamentKind::AccentedPassing => "accented-passing",
            OrnamentKind::NeighborNote => "neighbor",
            OrnamentKind::Anticipation => "anticipation",
            OrnamentKind::ConsonantSkip => "consonant-skip",
        }
    }
}

/// One eighth-note vertical time-slice (View 5: Time-Slice View, RC12628 §2.1.1.3).
#[derive(Debug, Clone)]
pub struct TimeSlice {
    /// Eighth-note index from start of chorale (0, 1, 2, ...).
    pub slice_index: usize,
    /// Corresponding quarterbeat index in the chord skeleton.
    pub beat_index: usize,
    /// True for the first (strong) eighth of a beat; false for the weak (odd) eighth.
    pub is_strong_eighth: bool,
    /// Pitch of each voice `[Bass, Tenor, Alto, Soprano]`.
    pub pitches: [Pitch; 4],
    /// True if voice strikes a new note on this eighth; false if held/tied from previous eighth.
    pub struck: [bool; 4],
    /// Fill-in state entered by each voice.
    pub states: [FillInState; 4],
    /// Ornament classification for each voice.
    pub ornaments: [OrnamentKind; 4],
    /// Active key at this slice.
    pub key: Key,
    /// True if a fermata is in progress.
    pub is_fermata: bool,
}

/// One note in the Melodic String View (View 3) or Merged Melodic String View (View 4).
#[derive(Debug, Clone)]
pub struct MelodicNote {
    pub pitch: Pitch,
    pub start_slice: usize,
    pub duration_eighths: usize,
    pub key: Key,
    pub is_high_corner: bool,
}

/// Output of CHORAL Views 2–5 (Fill-In, Melodic String, Merged Melodic String, Time-Slice).
#[derive(Debug, Clone)]
pub struct FillInResult {
    pub slices: Vec<TimeSlice>,
    /// Melodic String View per voice (`[Bass, Tenor, Alto, Soprano]`).
    pub melodic_strings: [Vec<MelodicNote>; 4],
    /// Merged Melodic String View (repeated pitches merged) per voice.
    pub merged_melodic_strings: [Vec<MelodicNote>; 4],
    /// Summary counts of ornaments inserted by CHORAL's fill-in state machines.
    pub passing_notes_added: usize,
    pub suspensions_added: usize,
    pub accented_passing_added: usize,
    pub neighbor_notes_added: usize,
    /// Audit notes from melodic-string & time-slice verification.
    pub audit_notes: Vec<String>,
    /// True if any beat had to fall back to plain skeleton due to fill-in constraints.
    pub had_fallback: bool,
}

/// Run CHORAL Views 2–5: Fill-In Ornamentation + Melodic String + Merged Melodic String + Time-Slice checks.
pub fn run_fill_in_views(input: &ChoraleInput, skeleton: &[SkeletalChord]) -> FillInResult {
    let n = skeleton.len();
    let mut slices: Vec<TimeSlice> = Vec::with_capacity(n * 2);

    // Initialize slice 0 (strong eighth of beat 0)
    let first = &skeleton[0];
    let sop0_weak = input.beats[0].weak;
    slices.push(TimeSlice {
        slice_index: 0,
        beat_index: 0,
        is_strong_eighth: true,
        pitches: first.pitches,
        struck: [true; 4],
        states: [FillInState::Normal; 4],
        ornaments: [OrnamentKind::Skeletal; 4],
        key: first.spec.key,
        is_fermata: first.is_fermata,
    });

    let mut voice_states = [FillInState::Normal; 4];
    let mut passing_notes_added = 0usize;
    let mut suspensions_added = 0usize;
    let mut accented_passing_added = 0usize;
    let mut neighbor_notes_added = 0usize;
    let mut had_fallback = false;

    // For each transition from beat `b` (source) -> beat `b+1` (target),
    // generate the odd slot (weak eighth of beat b) and even slot (strong eighth of beat b+1).
    for b in 0..n.saturating_sub(1) {
        let src = &skeleton[b];
        let tgt = &skeleton[b + 1];

        // Soprano slots come deterministically from input (RC12628 §2.1.2.2)
        let sop_odd_pitch = input.beats[b].weak.unwrap_or(src.pitches[3]);
        let sop_odd_struck = input.beats[b].weak.is_some();
        let sop_even_pitch = tgt.pitches[3];
        let sop_even_struck = !input.beats[b + 1].tied_from_prev || sop_even_pitch != sop_odd_pitch;
        let sop_even_state = match input.beats[b + 1].state_hint {
            SopranoStateHint::Normal => FillInState::Normal,
            SopranoStateHint::Suspension => FillInState::Suspension,
            SopranoStateHint::Descending => FillInState::Descending,
        };

        // Do not ornament across a fermata boundary (RC12628 §2.1.3.63)
        if src.is_fermata {
            let odd_idx = slices.len();
            slices.push(TimeSlice {
                slice_index: odd_idx,
                beat_index: b,
                is_strong_eighth: false,
                pitches: [src.pitches[0], src.pitches[1], src.pitches[2], sop_odd_pitch],
                struck: [false, false, false, sop_odd_struck],
                states: voice_states,
                ornaments: [OrnamentKind::Skeletal; 4],
                key: src.spec.key,
                is_fermata: true,
            });
            voice_states = [FillInState::Normal, FillInState::Normal, FillInState::Normal, sop_even_state];
            let even_idx = slices.len();
            slices.push(TimeSlice {
                slice_index: even_idx,
                beat_index: b + 1,
                is_strong_eighth: true,
                pitches: tgt.pitches,
                struck: [true, true, true, sop_even_struck],
                states: voice_states,
                ornaments: [OrnamentKind::Skeletal; 4],
                key: tgt.spec.key,
                is_fermata: tgt.is_fermata,
            });
            continue;
        }

        // Check RC12628 §2.1.3.11: forced 4-3 suspension in V-V-I cadence
        let force_v_suspension = tgt.spec.degree == Degree::V
            && src.spec.root_letter_acc() == tgt.spec.root_letter_acc()
            && src.spec.inversion == Inversion::Root
            && tgt.spec.inversion == Inversion::Root
            && b + 2 < n
            && skeleton[b + 2].is_fermata;

        // Check whether the previous 2 quarterbeats had no eighth-note activity (RC12628 §2.1.4.26)
        let recent_static = slices.len() >= 4
            && !slices[slices.len() - 2].struck.iter().any(|&s| s)
            && !sop_odd_struck;

        // Candidate actions per voice v in {Bass=0, Tenor=1, Alto=2}
        let mut per_voice_cands: [Vec<VoiceAction>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for v in 0..3 {
            per_voice_cands[v] = generate_voice_actions(
                v,
                voice_states[v],
                src,
                tgt,
                force_v_suspension,
                recent_static,
            );
        }

        // Next beat's soprano weak eighth (needed to check resolution of any Suspension/Descending entered on `even`)
        let next_sop_odd = input.beats[b + 1].weak.unwrap_or(tgt.pitches[3]);

        // Choose the highest-scoring combination of (Bass, Tenor, Alto) actions that passes
        // Time-Slice, Melodic String, and Merged Melodic String constraints (RC12628 §2.1.3 & §2.1.4).
        let mut best_score = i32::MIN;
        let mut best_combo: Option<(VoiceAction, VoiceAction, VoiceAction)> = None;

        for a_bass in &per_voice_cands[0] {
            for a_tenor in &per_voice_cands[1] {
                for a_alto in &per_voice_cands[2] {
                    let odd_pitches = [a_bass.odd_pitch, a_tenor.odd_pitch, a_alto.odd_pitch, sop_odd_pitch];
                    let odd_struck = [a_bass.odd_struck, a_tenor.odd_struck, a_alto.odd_struck, sop_odd_struck];
                    let even_pitches = [a_bass.even_pitch, a_tenor.even_pitch, a_alto.even_pitch, sop_even_pitch];
                    let even_struck = [a_bass.even_struck, a_tenor.even_struck, a_alto.even_struck, sop_even_struck];

                    if !check_fillin_slice_constraints(
                        src,
                        tgt,
                        &slices,
                        odd_pitches,
                        odd_struck,
                        even_pitches,
                        even_struck,
                        [a_bass.next_state, a_tenor.next_state, a_alto.next_state, sop_even_state],
                        next_sop_odd,
                    ) {
                        continue;
                    }

                    let mut sc = a_bass.base_score + a_tenor.base_score + a_alto.base_score;

                    // RC12628 §2.1.4.27: Bonus for parallel thirds/sixths on passing motion
                    let moving_count = odd_struck.iter().filter(|&&s| s).count();
                    if moving_count == 2 {
                        for v1 in 0..4 {
                            for v2 in (v1 + 1)..4 {
                                if odd_struck[v1] && odd_struck[v2] {
                                    let iv = (odd_pitches[v2].diatonic - odd_pitches[v1].diatonic).rem_euclid(7);
                                    if iv == 2 || iv == 5 {
                                        sc += 32;
                                    } else {
                                        sc -= 25;
                                    }
                                }
                            }
                        }
                    } else if moving_count >= 3 {
                        // Avoid overcrowded simultaneous ornaments
                        sc -= 40;
                    }

                    // RC12628 §2.1.4.26: Encourage gentle eighth-note flow after static quarterbeats
                    if recent_static && moving_count == 1 {
                        sc += 28;
                    }

                    // RC12628 §2.1.4.8–9: Suspensions creating dissonant 2nd/4th/7th/9th are prized
                    for (v, act) in [(0, a_bass), (1, a_tenor), (2, a_alto)] {
                        if act.next_state == FillInState::Suspension {
                            let is_dissonant = (0..4).any(|u| {
                                u != v && {
                                    let iv = (even_pitches[v].diatonic - even_pitches[u].diatonic)
                                        .abs()
                                        % 7;
                                    iv == 1 || iv == 3 || iv == 6
                                }
                            });
                            if is_dissonant {
                                sc += 45;
                            } else {
                                // RC12628 §2.1.4.7: Consonant suspensions are undesirable
                                sc -= 35;
                            }
                        }
                    }

                    // Avoid unison created by ornament in odd slot (RC12628 §2.1.4.6)
                    for v in 0..3 {
                        if odd_pitches[v] == odd_pitches[v + 1] && (odd_struck[v] || odd_struck[v + 1]) {
                            sc -= 25;
                        }
                    }

                    if sc > best_score {
                        best_score = sc;
                        best_combo = Some((*a_bass, *a_tenor, *a_alto));
                    }
                }
            }
        }

        let (cb, ct, ca) = match best_combo {
            Some(c) => c,
            None => {
                had_fallback = true;
                (
                    VoiceAction::plain(src.pitches[0], tgt.pitches[0]),
                    VoiceAction::plain(src.pitches[1], tgt.pitches[1]),
                    VoiceAction::plain(src.pitches[2], tgt.pitches[2]),
                )
            }
        };

        for act in [&cb, &ct, &ca] {
            match act.odd_ornament {
                OrnamentKind::PassingNote => passing_notes_added += 1,
                OrnamentKind::NeighborNote => neighbor_notes_added += 1,
                _ => {}
            }
            match act.even_ornament {
                OrnamentKind::Suspension => suspensions_added += 1,
                OrnamentKind::AccentedPassing => accented_passing_added += 1,
                _ => {}
            }
        }

        let odd_idx = slices.len();
        slices.push(TimeSlice {
            slice_index: odd_idx,
            beat_index: b,
            is_strong_eighth: false,
            pitches: [cb.odd_pitch, ct.odd_pitch, ca.odd_pitch, sop_odd_pitch],
            struck: [cb.odd_struck, ct.odd_struck, ca.odd_struck, sop_odd_struck],
            states: voice_states,
            ornaments: [
                cb.odd_ornament,
                ct.odd_ornament,
                ca.odd_ornament,
                if sop_odd_struck {
                    OrnamentKind::PassingNote
                } else {
                    OrnamentKind::Skeletal
                },
            ],
            key: src.spec.key,
            is_fermata: src.is_fermata,
        });

        voice_states = [cb.next_state, ct.next_state, ca.next_state, sop_even_state];

        let even_idx = slices.len();
        slices.push(TimeSlice {
            slice_index: even_idx,
            beat_index: b + 1,
            is_strong_eighth: true,
            pitches: [cb.even_pitch, ct.even_pitch, ca.even_pitch, sop_even_pitch],
            struck: [cb.even_struck, ct.even_struck, ca.even_struck, sop_even_struck],
            states: voice_states,
            ornaments: [
                cb.even_ornament,
                ct.even_ornament,
                ca.even_ornament,
                OrnamentKind::Skeletal,
            ],
            key: tgt.spec.key,
            is_fermata: tgt.is_fermata,
        });
    }

    // Final weak eighth holding the closing fermata chord
    if let Some(last) = skeleton.last() {
        let last_idx = slices.len();
        let sop_weak = input.beats[n - 1].weak.unwrap_or(last.pitches[3]);
        slices.push(TimeSlice {
            slice_index: last_idx,
            beat_index: n - 1,
            is_strong_eighth: false,
            pitches: [last.pitches[0], last.pitches[1], last.pitches[2], sop_weak],
            struck: [false, false, false, false],
            states: [FillInState::Normal; 4],
            ornaments: [OrnamentKind::Skeletal; 4],
            key: last.spec.key,
            is_fermata: true,
        });
    }

    // Suppress unused warning for sop0_weak if beat 0 had a weak note (already handled in loop for n >= 2)
    let _ = sop0_weak;

    // Build View 3 (Melodic String) and View 4 (Merged Melodic String) + Audit
    let (melodic_strings, merged_melodic_strings, audit_notes) = build_melodic_views(&slices);

    FillInResult {
        slices,
        melodic_strings,
        merged_melodic_strings,
        passing_notes_added,
        suspensions_added,
        accented_passing_added,
        neighbor_notes_added,
        audit_notes,
        had_fallback,
    }
}

#[derive(Debug, Clone, Copy)]
struct VoiceAction {
    odd_pitch: Pitch,
    odd_struck: bool,
    odd_ornament: OrnamentKind,
    even_pitch: Pitch,
    even_struck: bool,
    even_ornament: OrnamentKind,
    next_state: FillInState,
    base_score: i32,
}

impl VoiceAction {
    fn plain(src: Pitch, tgt: Pitch) -> Self {
        Self {
            odd_pitch: src,
            odd_struck: false,
            odd_ornament: OrnamentKind::Skeletal,
            even_pitch: tgt,
            even_struck: true,
            even_ornament: OrnamentKind::Skeletal,
            next_state: FillInState::Normal,
            base_score: 0,
        }
    }
}

fn diatonic_step_in_key(base: Pitch, step_delta: i16, key: Key) -> Pitch {
    let target_d = base.diatonic + step_delta;
    let letter = target_d.rem_euclid(7) as u8;
    let deg = key.degree_of_letter(letter);
    let (_, mut acc) = key.scale_degree_accidental(deg);
    // In minor ascending to tonic (6 -> 7 -> 1), raise 7th if leading into tonic
    if key.mode == crate::pitch::Mode::Minor && deg == 6 && step_delta > 0 {
        acc = key.leading_tone().1;
    }
    Pitch::from_diatonic(target_d, acc)
}

fn generate_voice_actions(
    v: usize,
    prev_state: FillInState,
    src: &SkeletalChord,
    tgt: &SkeletalChord,
    force_v_suspension: bool,
    recent_static: bool,
) -> Vec<VoiceAction> {
    let s = src.pitches[v];
    let t = tgt.pitches[v];
    let diff = s.diatonic_diff(t);
    let mut actions = Vec::new();

    match prev_state {
        FillInState::Normal => {
            // 2.1.2.3.1.1 Default plain hold -> target
            actions.push(VoiceAction::plain(s, t));

            // 2.1.2.3.1.2 Third apart -> unaccented passing note on odd slot
            if diff.abs() == 2 {
                let mid = diatonic_step_in_key(s, diff.signum(), tgt.spec.key);
                let bonus = if v == 0 { 38 } else { 24 } + if recent_static { 12 } else { 0 };
                actions.push(VoiceAction {
                    odd_pitch: mid,
                    odd_struck: true,
                    odd_ornament: OrnamentKind::PassingNote,
                    even_pitch: t,
                    even_struck: true,
                    even_ornament: OrnamentKind::Skeletal,
                    next_state: FillInState::Normal,
                    base_score: bonus,
                });
            }

            // 2.1.2.3.1.3 Descending second -> suspension on strong beat (not in bass normally per §2.1.4.1)
            if diff == -1 && tgt.is_strong_beat() && !tgt.is_fermata {
                let bass_penalty = if v == 0 { -60 } else { 22 };
                let cadence_bonus = if force_v_suspension && v != 0 { 65 } else { 0 };
                actions.push(VoiceAction {
                    odd_pitch: s,
                    odd_struck: false,
                    odd_ornament: OrnamentKind::Skeletal,
                    even_pitch: s,
                    even_struck: false, // tied into strong beat as a suspension
                    even_ornament: OrnamentKind::Suspension,
                    next_state: FillInState::Suspension,
                    base_score: bass_penalty + cadence_bonus,
                });
            }

            // 2.1.2.3.1.4 Descending fourth in bass -> fill with passing notes
            if v == 0 && diff == -3 && !tgt.is_fermata {
                let mid1 = diatonic_step_in_key(s, -1, src.spec.key);
                let mid2 = diatonic_step_in_key(s, -2, tgt.spec.key);
                actions.push(VoiceAction {
                    odd_pitch: mid1,
                    odd_struck: true,
                    odd_ornament: OrnamentKind::PassingNote,
                    even_pitch: mid2,
                    even_struck: true,
                    even_ornament: OrnamentKind::AccentedPassing,
                    next_state: FillInState::Descending,
                    base_score: 30,
                });
            }

            // 2.1.2.3.1.5 Descending third in bass -> accented descending passing note
            if v == 0 && diff == -2 && !tgt.is_fermata && !tgt.is_phrase_start {
                let mid = diatonic_step_in_key(s, -1, tgt.spec.key);
                actions.push(VoiceAction {
                    odd_pitch: s,
                    odd_struck: false,
                    odd_ornament: OrnamentKind::Skeletal,
                    even_pitch: mid,
                    even_struck: true,
                    even_ornament: OrnamentKind::AccentedPassing,
                    next_state: FillInState::Descending,
                    base_score: 20,
                });
            }

            // 2.1.2.3.1.7 Overshoot/undershoot by a step on skips > 2nd (inner voices)
            if v != 0 && diff.abs() >= 2 && diff.abs() <= 4 && !tgt.is_fermata {
                let over = diatonic_step_in_key(t, diff.signum(), tgt.spec.key);
                actions.push(VoiceAction {
                    odd_pitch: over,
                    odd_struck: true,
                    odd_ornament: OrnamentKind::ConsonantSkip,
                    even_pitch: t,
                    even_struck: true,
                    even_ornament: OrnamentKind::Skeletal,
                    next_state: FillInState::Normal,
                    base_score: 12,
                });
            }

            // 2.1.2.3.1.6 Same note -> passing chordal 7th / lower neighbor when helpful
            if diff == 0 && !tgt.is_fermata && recent_static && v != 0 {
                let lower = diatonic_step_in_key(s, -1, src.spec.key);
                actions.push(VoiceAction {
                    odd_pitch: lower,
                    odd_struck: true,
                    odd_ornament: OrnamentKind::NeighborNote,
                    even_pitch: t,
                    even_struck: true,
                    even_ornament: OrnamentKind::Skeletal,
                    next_state: FillInState::Normal,
                    base_score: 6,
                });
            }
        }
        FillInState::Suspension => {
            // 2.1.2.3.2.1 Immediate resolution on odd slot -> target on even slot
            actions.push(VoiceAction {
                odd_pitch: s,
                odd_struck: true,
                odd_ornament: OrnamentKind::Skeletal,
                even_pitch: t,
                even_struck: true,
                even_ornament: OrnamentKind::Skeletal,
                next_state: FillInState::Normal,
                base_score: 25,
            });
            // 2.1.2.3.2.3 Chain suspension if descending second again
            if diff == -1 && tgt.is_strong_beat() && !tgt.is_fermata && v != 0 {
                actions.push(VoiceAction {
                    odd_pitch: s,
                    odd_struck: true,
                    odd_ornament: OrnamentKind::Skeletal,
                    even_pitch: s,
                    even_struck: false,
                    even_ornament: OrnamentKind::Suspension,
                    next_state: FillInState::Suspension,
                    base_score: 35,
                });
            }
        }
        FillInState::Descending => {
            // 2.1.2.3.2.5 Resolve descending accented passing note on odd slot -> target on even slot
            actions.push(VoiceAction {
                odd_pitch: s,
                odd_struck: true,
                odd_ornament: OrnamentKind::Skeletal,
                even_pitch: t,
                even_struck: true,
                even_ornament: OrnamentKind::Skeletal,
                next_state: FillInState::Normal,
                base_score: 20,
            });
        }
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn check_fillin_slice_constraints(
    src: &SkeletalChord,
    tgt: &SkeletalChord,
    prev_slices: &[TimeSlice],
    odd_pitches: [Pitch; 4],
    odd_struck: [bool; 4],
    even_pitches: [Pitch; 4],
    _even_struck: [bool; 4],
    next_states: [FillInState; 4],
    next_sop_odd: Pitch,
) -> bool {
    let prev_even = prev_slices.last().map(|s| s.pitches).unwrap_or(src.pitches);

    // Compute the implied resolution slice if any voice enters Suspension or Descending state,
    // including the target beat's actual soprano weak eighth note.
    let any_delayed = next_states[..3].iter().any(|&st| st != FillInState::Normal);
    let resolve_pitches = [
        if next_states[0] != FillInState::Normal { tgt.pitches[0] } else { even_pitches[0] },
        if next_states[1] != FillInState::Normal { tgt.pitches[1] } else { even_pitches[1] },
        if next_states[2] != FillInState::Normal { tgt.pitches[2] } else { even_pitches[2] },
        next_sop_odd,
    ];

    // 2.1.3.60 No voice crossovers in odd, even, or implied resolution slices
    for slice_p in [&odd_pitches, &even_pitches, &resolve_pitches] {
        if slice_p[0] > slice_p[1] || slice_p[1] > slice_p[2] || slice_p[2] > slice_p[3] {
            return false;
        }
        // Absolute pitch limits C2..C6 (RC12628 §2.1.3.5)
        for &p in slice_p {
            if p.diatonic < Pitch::ABS_MIN_DIATONIC || p.diatonic > Pitch::ABS_MAX_DIATONIC {
                return false;
            }
        }
        // 2.1.2.4 No simultaneous altered & unaltered form of same pitch letter in one slice
        for v1 in 0..4 {
            for v2 in (v1 + 1)..4 {
                if slice_p[v1].is_false_relation(slice_p[v2]) {
                    return false;
                }
            }
        }
    }

    // Check parallel 5ths and octaves across prev_even -> odd -> even (-> resolve if delayed)
    let mut pairs = vec![(prev_even, odd_pitches), (odd_pitches, even_pitches)];
    if any_delayed {
        pairs.push((even_pitches, resolve_pitches));
    }
    for (p0, p1) in pairs {
        for v1 in 0..4 {
            for v2 in (v1 + 1)..4 {
                let da = p0[v1].semitone_diff(p1[v1]);
                let db = p0[v2].semitone_diff(p1[v2]);
                if da == 0 && db == 0 {
                    continue;
                }
                if p0[v1].is_perfect_octave_or_unison(p0[v2])
                    && p1[v1].is_perfect_octave_or_unison(p1[v2])
                {
                    return false;
                }
                if p0[v1].is_perfect_fifth(p0[v2]) && p1[v1].is_perfect_fifth(p1[v2]) {
                    return false;
                }
            }
        }
    }

    // 2.1.3.23 No doubling of leading note introduced on odd slot
    if odd_struck.iter().any(|&s| s) {
        let lt_cnt = odd_pitches
            .iter()
            .filter(|&&p| src.spec.key.is_leading_tone(p) || tgt.spec.key.is_leading_tone(p))
            .count();
        if lt_cnt > 1 {
            return false;
        }
    }

    // Ornament-specific RC12628 rules only apply when a voice adds a new ornament or delayed state
    // (never block plain skeletal transitions or mandatory resolution of a previous suspension/passing note).
    let adds_ornament = odd_struck[..3].iter().any(|&s| s) || any_delayed;

    // 2.1.3.15 No distant octaves separated by 1 eighth beat
    if adds_ornament && prev_slices.len() >= 2 {
        let s_m2 = prev_slices[prev_slices.len() - 2].pitches;
        for v1 in 0..4 {
            for v2 in (v1 + 1)..4 {
                if s_m2[v1].is_perfect_octave_or_unison(s_m2[v2])
                    && odd_pitches[v1].is_perfect_octave_or_unison(odd_pitches[v2])
                    && s_m2[v1] != odd_pitches[v1]
                {
                    return false;
                }
            }
        }
    }

    // 2.1.3.12 Forbid two consecutive (eighth-eighth-quarter) global rhythms on strong beats
    if adds_ornament
        && prev_slices.len() >= 4
        && odd_struck[..3].iter().any(|&s| s)
        && prev_slices[prev_slices.len() - 3].struck.iter().any(|&s| s)
        && !prev_slices[prev_slices.len() - 1].struck.iter().any(|&s| s)
    {
        return false;
    }

    // 2.1.3.17 Odd-slot jump in normal state must land on a consonant cluster
    for v in 0..3 {
        if odd_struck[v] && prev_even[v].generic_interval(odd_pitches[v]) > 1 {
            let clash = (0..4).any(|u| {
                u != v && {
                    let g = odd_pitches[v].generic_interval(odd_pitches[u]) % 7;
                    g == 1 || g == 6
                }
            });
            if clash {
                return false;
            }
        }
    }

    // 2.1.3.1 Forbid x-y-x-y oscillation introduced by ornaments in voices B/T/A
    if adds_ornament && prev_slices.len() >= 3 {
        let p_m2 = prev_slices[prev_slices.len() - 2].pitches;
        let p_m3 = prev_slices[prev_slices.len() - 3].pitches;
        for v in 0..3 {
            if odd_struck[v] && p_m3[v] == odd_pitches[v] && p_m2[v] == even_pitches[v] && p_m3[v] != p_m2[v] {
                return false;
            }
        }
    }

    // 2.1.3.9 No augmented melodic intervals introduced by fill-in
    for v in 0..3 {
        if prev_even[v].is_augmented_melodic(odd_pitches[v])
            || odd_pitches[v].is_augmented_melodic(even_pitches[v])
        {
            return false;
        }
    }

    true
}

/// Construct View 3 (Melodic String) and View 4 (Merged Melodic String) + diagnostic audit notes.
fn build_melodic_views(
    slices: &[TimeSlice],
) -> ([Vec<MelodicNote>; 4], [Vec<MelodicNote>; 4], Vec<String>) {
    let mut melodic: [Vec<MelodicNote>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut merged: [Vec<MelodicNote>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    for v in 0..4 {
        for slice in slices {
            let p = slice.pitches[v];
            if slice.struck[v] || melodic[v].is_empty() {
                melodic[v].push(MelodicNote {
                    pitch: p,
                    start_slice: slice.slice_index,
                    duration_eighths: 1,
                    key: slice.key,
                    is_high_corner: false,
                });
            } else if let Some(last) = melodic[v].last_mut() {
                last.duration_eighths += 1;
            }
        }

        // Merge consecutive equal pitches for Merged Melodic String View (RC12628 §2.1.1.2)
        for note in &melodic[v] {
            if let Some(last) = merged[v].last_mut() {
                if last.pitch == note.pitch {
                    last.duration_eighths += note.duration_eighths;
                    continue;
                }
            }
            merged[v].push(note.clone());
        }

        // Mark high corners (local maxima) in Merged Melodic String View (RC12628 §2.1.3.2)
        let len = merged[v].len();
        for i in 0..len {
            let curr = merged[v][i].pitch.diatonic;
            let prev = if i > 0 { merged[v][i - 1].pitch.diatonic } else { i16::MIN };
            let next = if i + 1 < len { merged[v][i + 1].pitch.diatonic } else { i16::MIN };
            if curr > prev && curr > next {
                merged[v][i].is_high_corner = true;
            }
        }
    }

    // Verify Time-Slice parallel 5ths/8ves and Melodic String health for the Inspector
    let mut audit = Vec::new();
    let mut p5_count = 0usize;
    let mut p8_count = 0usize;
    let mut crossover_count = 0usize;

    for i in 0..slices.len() {
        let p = slices[i].pitches;
        if p[0].midi() > p[1].midi() || p[1].midi() > p[2].midi() || p[2].midi() > p[3].midi() {
            crossover_count += 1;
        }
        if i > 0 {
            let prev = slices[i - 1].pitches;
            for v1 in 0..4 {
                for v2 in (v1 + 1)..4 {
                    let da = prev[v1].semitone_diff(p[v1]);
                    let db = prev[v2].semitone_diff(p[v2]);
                    // Parallel/contrary 5ths and 8ves require both voices to move
                    // (a stationary voice while the other leaps an octave is oblique re-voicing).
                    if da == 0 || db == 0 {
                        continue;
                    }
                    if prev[v1].is_perfect_fifth(prev[v2]) && p[v1].is_perfect_fifth(p[v2]) {
                        p5_count += 1;
                    }
                    if prev[v1].is_perfect_octave_or_unison(prev[v2])
                        && p[v1].is_perfect_octave_or_unison(p[v2])
                    {
                        p8_count += 1;
                    }
                }
            }
        }
    }

    audit.push(format!(
        "Time-Slice View ({} eighth slices): {} parallel 5ths, {} parallel 8ves, {} voice crossings",
        slices.len(),
        p5_count,
        p8_count,
        crossover_count
    ));

    let voice_names = ["Bass", "Tenor", "Alto", "Soprano"];
    for v in 0..4 {
        let hc = merged[v].iter().filter(|n| n.is_high_corner).count();
        audit.push(format!(
            "Melodic String [{}]: {} notes ({} merged pitches, {} high corners)",
            voice_names[v],
            melodic[v].len(),
            merged[v].len(),
            hc
        ));
    }

    (melodic, merged, audit)
}
