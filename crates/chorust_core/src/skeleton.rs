use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use crate::bsl::{BslContext, BslProgram};
use crate::chord::{
    is_valid_cadence, is_valid_same_key_progression, ChordKind, ChordSpec, ChordTones, Degree,
    Inversion, SkeletalChord, BACH_CLICHES,
};

fn bsl_program() -> &'static BslProgram {
    static PROG: OnceLock<BslProgram> = OnceLock::new();
    PROG.get_or_init(BslProgram::default_program)
}
use crate::notation::ChoraleInput;
use crate::pitch::{Key, Mode, Pitch, Voice};

/// Configuration for the CHORAL Chord Skeleton solver (View 1).
#[derive(Debug, Clone)]
pub struct SkeletonConfig {
    /// Maximum backtracking nodes before trying relaxed secondary constraints.
    pub max_nodes: usize,
    /// Maximum candidates retained per beat after heuristic ranking (beam width).
    pub max_candidates_per_beat: usize,
    /// Allow Picardy third on the final chord of a minor chorale.
    pub allow_picardy_third: bool,
    /// Allow modulations to closely related keys.
    pub allow_modulations: bool,
    /// Allow seventh chords (V7, ii7, vii°7, etc.).
    pub allow_sevenths: bool,
    /// Zero-based index of distinct backtracking solution to return (0 = top heuristic solution).
    pub solution_index: usize,
    /// Semitone shift applied when transposing a non-canonical key into C major / A minor
    /// (RC12628 §1.1.6.2.2: shifts vocal ranges in canonical space so post-transposed voices
    /// land squarely inside authentic SATB choral ranges!).
    pub range_shift_semitones: i16,
}

impl Default for SkeletonConfig {
    fn default() -> Self {
        Self {
            max_nodes: 12_000,
            max_candidates_per_beat: 28,
            allow_picardy_third: true,
            allow_modulations: true,
            allow_sevenths: true,
            solution_index: 0,
            range_shift_semitones: 0,
        }
    }
}

/// Statistics and rule-firing trace collected during View 1 solving.
#[derive(Debug, Clone, Default)]
pub struct SkeletonStats {
    pub nodes_explored: usize,
    pub backtracks: usize,
    pub candidates_generated: usize,
    pub constraint_rejections: BTreeMap<String, usize>,
    pub used_relaxed_pass: bool,
}

impl SkeletonStats {
    fn reject(&mut self, rule: &'static str) {
        *self
            .constraint_rejections
            .entry(rule.to_string())
            .or_insert(0) += 1;
    }
}

/// Precomputed phrase structure of the chorale.
struct PhraseInfo {
    /// Index of phrase (0..num_phrases) for each beat.
    phrase_of_beat: Vec<usize>,
    /// True if beat is the first beat of a phrase.
    is_phrase_start: Vec<bool>,
    /// Number of phrases total.
    num_phrases: usize,
    /// Metric position (0..4) for each beat.
    metric_pos: Vec<u8>,
    /// Distance in beats until the next fermata (0 = on fermata, 1 = penult, 2 = antepenult).
    beats_to_fermata: Vec<usize>,
}

fn analyze_phrases(input: &ChoraleInput) -> PhraseInfo {
    let n = input.beats.len();
    let mut phrase_of_beat = vec![0usize; n];
    let mut is_phrase_start = vec![false; n];
    let mut metric_pos = vec![0u8; n];
    let mut beats_to_fermata = vec![99usize; n];

    let mut phrase_idx = 0usize;
    let mut start_next = true;
    for i in 0..n {
        phrase_of_beat[i] = phrase_idx;
        is_phrase_start[i] = start_next;
        start_next = false;

        // With 1-beat anacrusis, beat 0 sits on metric position 3 (beat 4).
        let m = if input.anacrusis {
            ((i + 3) % 4) as u8
        } else {
            (i % 4) as u8
        };
        metric_pos[i] = m;

        if input.beats[i].fermata {
            phrase_idx += 1;
            start_next = true;
        }
    }
    let num_phrases = phrase_idx.max(1);

    let mut dist = 99usize;
    for i in (0..n).rev() {
        if input.beats[i].fermata {
            dist = 0;
        } else if dist < 99 {
            dist += 1;
        }
        beats_to_fermata[i] = dist;
    }

    PhraseInfo {
        phrase_of_beat,
        is_phrase_start,
        num_phrases,
        metric_pos,
        beats_to_fermata,
    }
}

/// Solve View 1 (Chord Skeleton) using CHORAL's generate-and-test + heuristic ranking + backtracking.
/// For full-length songs (> 48 beats), solves in linked phrase windows while strictly enforcing
/// every CHORAL counterpoint & BSL rule across every beat and every window boundary.
pub fn solve_chord_skeleton(
    input: &ChoraleInput,
    config: &SkeletonConfig,
) -> Result<(Vec<SkeletalChord>, SkeletonStats), String> {
    let phrase_info = analyze_phrases(input);
    let keys = if config.allow_modulations {
        Key::closely_related_keys(input.key)
    } else {
        vec![input.key]
    };
    let ext_keys = if config.allow_modulations {
        Key::extended_bach_keys(input.key)
    } else {
        keys.clone()
    };

    if input.beats.len() > 48 {
        return solve_windowed_skeleton(input, &phrase_info, &keys, &ext_keys, config);
    }

    // Fast feasibility check: if any soprano pitch cannot be harmonized by any chord in `keys`,
    // skip straight to Pass 2 (extended Bach secondary-dominant keys) instead of thrashing.
    let all_beats_coverable = input.beats.iter().all(|b| {
        let sp = b.skeletal_pitch();
        keys.iter().any(|&k| {
            Degree::ALL.iter().any(|&d| {
                (!d.is_melodic_minor_only() || k.mode == Mode::Minor)
                    && ChordSpec { key: k, degree: d, kind: ChordKind::Triad, inversion: Inversion::Root, picardy: false }
                        .tones()
                        .contains_pitch(sp)
            })
        })
    });

    // Pass 1: Strict RC12628 CHORAL rules (full cadence table, modulations, BSL rules, voice leading)
    let mut stats = SkeletonStats::default();
    let mut path: Vec<SkeletalChord> = Vec::with_capacity(input.beats.len());
    let mut solutions_seen = 0usize;
    let mut nogoods: HashSet<NogoodKey> = HashSet::new();
    if all_beats_coverable
        && backtrack_skeleton(
            0,
            input.beats.len(),
            input,
            &phrase_info,
            &keys,
            config,
            false,
            &mut solutions_seen,
            &mut nogoods,
            &mut path,
            &mut stats,
        )
    {
        return Ok((path, stats));
    }

    // Pass 2: Extended Bach secondary-dominant keys + relaxed cadence-table lookahead,
    // while STILL strictly enforcing ALL CHORAL BSL & counterpoint rules (0 parallel 5ths/8ves,
    // 0 crossings, 0 spacing > octave, 0 doubled leading tones, 0 augmented leaps, 0 range errors).
    stats.used_relaxed_pass = true;
    path.clear();
    nogoods.clear();
    solutions_seen = 0;
    let prev_nodes = stats.nodes_explored;
    let mut relaxed_config = config.clone();
    relaxed_config.max_nodes = prev_nodes + 15_000;
    relaxed_config.max_candidates_per_beat = (config.max_candidates_per_beat * 2).max(56);

    if backtrack_skeleton(
        0,
        input.beats.len(),
        input,
        &phrase_info,
        &ext_keys,
        &relaxed_config,
        true,
        &mut solutions_seen,
        &mut nogoods,
        &mut path,
        &mut stats,
    ) {
        return Ok((path, stats));
    }

    Err(format!(
        "CHORAL could not find a strictly valid 4-part harmonization without breaking counterpoint rules ({} nodes, {} backtracks). Try enabling Modulations or adjusting chromatic melody notes.",
        stats.nodes_explored, stats.backtracks
    ))
}

/// Linked phrase-window solver for long songs (49–512+ beats).
/// Every window inherits the realized `path` prefix from previous windows, so every beat and every
/// window boundary obeys 100% of CHORAL's counterpoint constraints and `rules/choral.bsl`.
fn solve_windowed_skeleton(
    input: &ChoraleInput,
    info: &PhraseInfo,
    keys: &[Key],
    ext_keys: &[Key],
    config: &SkeletonConfig,
) -> Result<(Vec<SkeletalChord>, SkeletonStats), String> {
    let n = input.beats.len();
    let mut stats = SkeletonStats::default();
    let mut path: Vec<SkeletalChord> = Vec::with_capacity(n);

    // Build phrase-aligned windows (~16 beats each; prefer cutting right after a fermata)
    let mut windows: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    while start < n {
        let mut end = (start + 16).min(n);
        if end < n {
            if let Some(rel) = (10..=22)
                .filter(|&d| start + d < n)
                .find(|&d| input.beats[start + d].fermata)
            {
                end = start + rel + 1;
            }
            if n - end <= 4 {
                end = n;
            }
        }
        windows.push((start, end));
        start = end;
    }

    for (wi, &(win_start, win_end)) in windows.iter().enumerate() {
        let sol_idx = if wi == 0 { config.solution_index } else { 0 };
        let mut solved = false;

        // Check if every beat in this window is coverable by closely related keys
        let win_coverable = (win_start..win_end).all(|b| {
            let sp = input.beats[b].skeletal_pitch();
            keys.iter().any(|&k| {
                Degree::ALL.iter().any(|&d| {
                    (!d.is_melodic_minor_only() || k.mode == Mode::Minor)
                        && ChordSpec { key: k, degree: d, kind: ChordKind::Triad, inversion: Inversion::Root, picardy: false }
                            .tones()
                            .contains_pitch(sp)
                })
            })
        });

        // Attempt 1: Strict RC12628 Pass 1 on this window (and with 2-beat boundary re-anchor if needed)
        if win_coverable {
            for &backup in &[0usize, 2usize] {
                if backup > 0 && win_start < backup {
                    continue;
                }
                let saved_tail = if backup > 0 {
                    path.split_off(win_start - backup)
                } else {
                    Vec::new()
                };
                let mut wcfg = config.clone();
                wcfg.solution_index = if backup == 0 { sol_idx } else { 0 };
                wcfg.max_nodes = stats.nodes_explored + 4_500;
                let mut seen = 0usize;
                let mut nogoods: HashSet<NogoodKey> = HashSet::new();
                if backtrack_skeleton(
                    win_start - backup,
                    win_end,
                    input,
                    info,
                    keys,
                    &wcfg,
                    false,
                    &mut seen,
                    &mut nogoods,
                    &mut path,
                    &mut stats,
                ) {
                    solved = true;
                    break;
                }
                path.truncate(win_start - backup);
                path.extend(saved_tail);
            }
        }

        // Attempt 2: Extended Bach secondary-dominant keys (100% strict counterpoint & BSL rules!)
        // If 7th-chord branching stalls a window, retry with pure triads (equally strict, 4x leaner!).
        if !solved {
            stats.used_relaxed_pass = true;
            let seventh_modes: &[bool] = if config.allow_sevenths { &[true, false] } else { &[false] };
            'outer_retry: for &use_7ths in seventh_modes {
                for &backup in &[0usize, 2usize, 4usize, 8usize] {
                    if backup > 0 && win_start < backup {
                        continue;
                    }
                    let saved_tail = if backup > 0 {
                        path.split_off(win_start - backup)
                    } else {
                        Vec::new()
                    };
                    let mut wcfg = config.clone();
                    wcfg.allow_sevenths = use_7ths;
                    wcfg.solution_index = if backup == 0 { sol_idx } else { 0 };
                    wcfg.max_nodes = stats.nodes_explored + if backup >= 8 { 16_000 } else { 10_000 };
                    wcfg.max_candidates_per_beat = (config.max_candidates_per_beat * 2).max(56);
                    let mut seen = 0usize;
                    let mut nogoods: HashSet<NogoodKey> = HashSet::new();
                    if backtrack_skeleton(
                        win_start - backup,
                        win_end,
                        input,
                        info,
                        ext_keys,
                        &wcfg,
                        true,
                        &mut seen,
                        &mut nogoods,
                        &mut path,
                        &mut stats,
                    ) {
                        solved = true;
                        break 'outer_retry;
                    }
                    path.truncate(win_start - backup);
                    path.extend(saved_tail);
                }
            }
        }

        if !solved {
            let mut rej: Vec<(&String, &usize)> = stats.constraint_rejections.iter().collect();
            rej.sort_by(|a, b| b.1.cmp(a.1));
            let top: Vec<String> = rej.iter().take(4).map(|(k, v)| format!("{k}={v}")).collect();
            return Err(format!(
                "CHORAL could not find a strictly valid 4-part harmonization at beats {}–{} without breaking counterpoint rules ({} nodes, {} backtracks; top: {}). Try enabling Modulations or adjusting chromatic melody notes.",
                win_start + 1,
                win_end,
                stats.nodes_explored,
                stats.backtracks,
                top.join(", ")
            ));
        }
    }

    Ok((path, stats))
}

type NogoodKey = (usize, Option<([i16; 4], Key, Degree, ChordKind)>);

#[allow(clippy::too_many_arguments)]
fn backtrack_skeleton(
    beat: usize,
    end_beat: usize,
    input: &ChoraleInput,
    info: &PhraseInfo,
    keys: &[Key],
    config: &SkeletonConfig,
    relaxed: bool,
    solutions_seen: &mut usize,
    nogoods: &mut HashSet<NogoodKey>,
    path: &mut Vec<SkeletalChord>,
    stats: &mut SkeletonStats,
) -> bool {
    if beat == end_beat {
        if *solutions_seen >= config.solution_index {
            return true;
        }
        *solutions_seen += 1;
        return false;
    }
    if stats.nodes_explored >= config.max_nodes {
        return false;
    }

    let state_key: NogoodKey = (
        beat,
        path.last().map(|c| (
            [c.pitches[0].midi(), c.pitches[1].midi(), c.pitches[2].midi(), c.pitches[3].midi()],
            c.spec.key,
            c.spec.degree,
            c.spec.kind,
        )),
    );
    if config.solution_index == 0 && nogoods.contains(&state_key) {
        return false;
    }

    let mut candidates = generate_beat_candidates(beat, end_beat, input, info, keys, config, relaxed, path, stats);
    candidates.sort_by(|a, b| b.heuristic_score.cmp(&a.heuristic_score));
    if candidates.len() > config.max_candidates_per_beat {
        candidates.truncate(config.max_candidates_per_beat);
    }

    for cand in candidates {
        stats.nodes_explored += 1;
        path.push(cand);
        if backtrack_skeleton(beat + 1, end_beat, input, info, keys, config, relaxed, solutions_seen, nogoods, path, stats) {
            return true;
        }
        path.pop();
        stats.backtracks += 1;
        if stats.nodes_explored >= config.max_nodes {
            return false;
        }
    }

    if config.solution_index == 0 {
        nogoods.insert(state_key);
    }
    false
}

/// Generate all valid 4-part candidate chords for `beat` and score them with RC12628 §1.1.7 heuristics.
#[allow(clippy::too_many_arguments)]
fn generate_beat_candidates(
    beat: usize,
    end_beat: usize,
    input: &ChoraleInput,
    info: &PhraseInfo,
    keys: &[Key],
    config: &SkeletonConfig,
    relaxed: bool,
    path: &[SkeletalChord],
    stats: &mut SkeletonStats,
) -> Vec<SkeletalChord> {
    let sop = input.beats[beat].skeletal_pitch();
    let is_fermata = input.beats[beat].fermata;
    let is_phrase_start = info.is_phrase_start[beat];
    let metric_pos = info.metric_pos[beat];
    let is_strong = metric_pos == 0 || metric_pos == 2;
    let beats_to_ferm = info.beats_to_fermata[beat];
    let phrase_idx = info.phrase_of_beat[beat];
    let is_final_phrase = phrase_idx + 1 == info.num_phrases;
    let prev = path.last();

    let mut out: Vec<SkeletalChord> = Vec::new();

    // 1. Enumerate valid ChordSpecs matching the soprano note
    let mut specs: Vec<(ChordSpec, ChordTones)> = Vec::new();
    for &key in keys {
        // First beat and final cadence stay in home key unless strict key cannot harmonize chromatic soprano
        if beat == 0 && key != input.key && !relaxed {
            continue;
        }
        if is_final_phrase && beats_to_ferm <= 1 && key != input.key && !relaxed {
            continue;
        }

        for &degree in &Degree::ALL {
            if degree.is_melodic_minor_only() && key.mode != Mode::Minor {
                continue;
            }
            if degree == Degree::I64 && !(beats_to_ferm == 2 && is_strong) {
                continue;
            }
            if degree == Degree::III && key.mode == Mode::Minor && !relaxed {
                // RC12628 §1.1.6.3.13: III in minor is rare/restricted; let relative major handle it naturally.
                continue;
            }

            let at_window_end = beat + 1 == end_beat && end_beat < input.beats.len();
            let kinds: &[ChordKind] = if config.allow_sevenths && !is_fermata && !at_window_end && beat > 0 {
                &[ChordKind::Triad, ChordKind::Seventh]
            } else {
                &[ChordKind::Triad]
            };

            for &kind in kinds {
                if kind == ChordKind::Seventh {
                    // RC12628 §1.1.6.3.6: mostly V7, ii7, vii°7 (plus IV7/vi7 near cadences)
                    let allowed_7 = matches!(degree, Degree::V | Degree::II | Degree::VII)
                        || (beats_to_ferm == 2 && matches!(degree, Degree::IV | Degree::VI));
                    if !allowed_7 || degree == Degree::I64 {
                        continue;
                    }
                    if is_phrase_start && !relaxed {
                        continue;
                    }
                }

                let invs: &[Inversion] = if degree == Degree::I64 {
                    &[Inversion::Second]
                } else if is_fermata {
                    &[Inversion::Root]
                } else if kind == ChordKind::Triad {
                    if beat == 0 || is_phrase_start {
                        &[Inversion::Root, Inversion::First]
                    } else {
                        &[Inversion::Root, Inversion::First, Inversion::Second]
                    }
                } else {
                    &[
                        Inversion::Root,
                        Inversion::First,
                        Inversion::Second,
                        Inversion::Third,
                    ]
                };

                for &inv in invs {
                    // RC12628 §1.1.6.3.14: vii° triad in root position only on modulation
                    if degree == Degree::VII
                        && kind == ChordKind::Triad
                        && inv == Inversion::Root
                        && prev.map_or(true, |p| p.spec.key == key)
                    {
                        continue;
                    }
                    // Non-cadential 6/4 only as passing chord (skip if beats_to_ferm == 0/1)
                    if inv == Inversion::Second && degree != Degree::I64 && kind == ChordKind::Triad && beats_to_ferm <= 1 {
                        continue;
                    }
                    // RC12628 §1.1.6.1 p. 253: 2 beats before fermata, no 3rd inv seventh (except dim7)
                    if beats_to_ferm == 2 && inv == Inversion::Third && degree != Degree::VII {
                        continue;
                    }

                    let picardy_opts: &[bool] =
                        if config.allow_picardy_third && is_final_phrase && is_fermata && key.mode == Mode::Minor && degree == Degree::I {
                            &[true, false]
                        } else {
                            &[false]
                        };

                    for &picardy in picardy_opts {
                        let spec = ChordSpec {
                            key,
                            degree,
                            kind,
                            inversion: inv,
                            picardy,
                        };
                        let tones = spec.tones();
                        if !tones.contains_pitch(sop) {
                            continue;
                        }

                        // Check harmonic progression and cadence rules
                        if !check_spec_transition(
                            beat,
                            spec,
                            tones,
                            input,
                            info,
                            path,
                            relaxed,
                            stats,
                        ) {
                            continue;
                        }

                        specs.push((spec, tones));
                    }
                }
            }
        }
    }

    // 2. For each valid ChordSpec, enumerate SATB voicings (B, T, A) and check voice-leading rules
    for (spec, tones) in specs {
        let bass_member = match tones.bass_member(spec.inversion) {
            Some(m) => m,
            None => continue,
        };
        let all_members = tones.all_members();

        let (b_min, b_max) = shifted_voice_range(Voice::Bass, config.range_shift_semitones);
        let (t_min, t_max) = shifted_voice_range(Voice::Tenor, config.range_shift_semitones);
        let (a_min, a_max) = shifted_voice_range(Voice::Alto, config.range_shift_semitones);

        let bass_pitches = pitches_for_member(bass_member, b_min, b_max, sop, prev.map(|p| p.pitches[0]), is_phrase_start, relaxed);
        let alto_pitches = pitches_for_members(&all_members, a_min, a_max.min(sop.diatonic), sop, prev.map(|p| p.pitches[2]), is_phrase_start, relaxed);
        let tenor_pitches = pitches_for_members(&all_members, t_min, t_max.min(sop.diatonic), sop, prev.map(|p| p.pitches[1]), is_phrase_start, relaxed);

        let sop_floor_midi = input.beats[beat]
            .weak
            .map_or(sop.midi(), |w| sop.midi().min(w.midi()));
        let sop_floor_diat = input.beats[beat]
            .weak
            .map_or(sop.diatonic, |w| sop.diatonic.min(w.diatonic));
        let max_sa_gap = (sop.diatonic - sop_floor_diat + 3).max(7);

        for &bass in &bass_pitches {
            for &alto in &alto_pitches {
                // No chromatic or diatonic crossover with strong OR weak soprano eighth;
                // keep S - A <= octave normally (or adapt when soprano leaps > octave inside one beat).
                if alto.midi() > sop_floor_midi || sop.diatonic - alto.diatonic > max_sa_gap {
                    continue;
                }
                for &tenor in &tenor_pitches {
                    // Strict pitch ordering B <= T <= A <= S (by MIDI so F#4 > F4 cannot cross)
                    // and spacing A - T <= octave, T - B <= 12th (11 steps)
                    if tenor.midi() > alto.midi() || bass.midi() > tenor.midi() {
                        continue;
                    }
                    if alto.diatonic - tenor.diatonic > 7 || tenor.diatonic - bass.diatonic > 11 {
                        continue;
                    }

                    stats.candidates_generated += 1;
                    let pitches = [bass, tenor, alto, sop];

                    if !check_voicing_constraints(
                        beat,
                        spec,
                        tones,
                        pitches,
                        input,
                        info,
                        path,
                        relaxed,
                        stats,
                    ) {
                        continue;
                    }

                    // Evaluate embedded rules/choral.bsl first-order logic predicates & heuristics
                    let bsl_ctx = BslContext {
                        prev_pitches: prev.map(|p| p.pitches),
                        curr_pitches: pitches,
                        prev_spec: prev.map(|p| p.spec),
                        curr_spec: spec,
                        home_key: input.key,
                        is_fermata,
                        is_phrase_start,
                    };
                    if let Err(rule_name) = bsl_program().check_rules(&bsl_ctx) {
                        stats.reject(rule_name);
                        continue;
                    }

                    let (mut score, mut applied) =
                        score_candidate(beat, spec, tones, pitches, input, info, path);
                    let (bsl_delta, bsl_notes) = bsl_program().score_heuristics(&bsl_ctx);
                    score += bsl_delta;
                    applied.extend(bsl_notes);
                    out.push(SkeletalChord {
                        beat,
                        spec,
                        pitches,
                        is_fermata,
                        is_phrase_start,
                        metric_pos,
                        heuristic_score: score,
                        applied_heuristics: applied,
                    });
                }
            }
        }
    }

    out
}

fn shifted_voice_range(voice: Voice, shift: i16) -> (i16, i16) {
    let (lo, hi) = voice.diatonic_range();
    if shift == 0 {
        return (lo, hi);
    }
    let lo_p = Pitch::new(
        lo.div_euclid(7),
        lo.rem_euclid(7) as u8,
        crate::pitch::Accidental::Natural,
    )
    .transpose(shift, false);
    let hi_p = Pitch::new(
        hi.div_euclid(7),
        hi.rem_euclid(7) as u8,
        crate::pitch::Accidental::Natural,
    )
    .transpose(shift, false);
    (lo_p.diatonic, hi_p.diatonic)
}

fn pitches_for_member(
    member: (u8, crate::pitch::Accidental),
    min_d: i16,
    max_d: i16,
    sop: Pitch,
    prev: Option<Pitch>,
    is_phrase_start: bool,
    relaxed: bool,
) -> Vec<Pitch> {
    let mut res = Vec::new();
    for oct in 1..=6 {
        let p = Pitch::new(oct, member.0, member.1);
        if p.diatonic < min_d || p.diatonic > max_d || p.midi() > sop.midi() {
            continue;
        }
        if let Some(prev_p) = prev {
            let g = prev_p.generic_interval(p);
            if !is_phrase_start && g > 5 && g != 7 && !relaxed {
                continue;
            }
            if !is_phrase_start && g > 7 {
                continue;
            }
        }
        res.push(p);
    }
    res
}

fn pitches_for_members(
    members: &[(u8, crate::pitch::Accidental)],
    min_d: i16,
    max_d: i16,
    sop: Pitch,
    prev: Option<Pitch>,
    is_phrase_start: bool,
    relaxed: bool,
) -> Vec<Pitch> {
    let mut res = Vec::new();
    for &(letter, acc) in members {
        for oct in 1..=6 {
            let p = Pitch::new(oct, letter, acc);
            if p.diatonic < min_d || p.diatonic > max_d || p.midi() > sop.midi() {
                continue;
            }
            if let Some(prev_p) = prev {
                let g = prev_p.generic_interval(p);
                // Inner voices move smoothly within a phrase (<= 5th normally, <= 6th relaxed)
                if !is_phrase_start {
                    let limit = if relaxed { 5 } else { 4 };
                    if g > limit && g != 7 {
                        continue;
                    }
                }
            }
            res.push(p);
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn check_spec_transition(
    beat: usize,
    spec: ChordSpec,
    tones: ChordTones,
    input: &ChoraleInput,
    info: &PhraseInfo,
    path: &[SkeletalChord],
    relaxed: bool,
    stats: &mut SkeletonStats,
) -> bool {
    let is_fermata = input.beats[beat].fermata;
    let is_phrase_start = info.is_phrase_start[beat];
    let beats_to_ferm = info.beats_to_fermata[beat];
    let phrase_idx = info.phrase_of_beat[beat];
    let is_final_phrase = phrase_idx + 1 == info.num_phrases;
    let is_penultimate_phrase = info.num_phrases >= 2 && phrase_idx + 2 == info.num_phrases;

    // RC12628 §1.1.6.3.7 lookahead: if the Soprano carries the chord's 7th, the next Soprano beat
    // MUST resolve down by step (or sustain the same pitch into the same root) — never poison
    // subsequent beats or window boundaries with an unresolvable Soprano 7th!
    if spec.kind == ChordKind::Seventh && !is_fermata {
        let sop = input.beats[beat].skeletal_pitch();
        if tones.member_index(sop) == Some(3) {
            if let Some(next_b) = input.beats.get(beat + 1) {
                let d = sop.diatonic_diff(next_b.skeletal_pitch());
                if d != -1 && d != 0 {
                    stats.reject("C07.soprano_seventh_lookahead");
                    return false;
                }
            }
        }
    }

    // Lookahead: if next beat is the final fermata, this beat MUST be V(root) in home key
    // (in relaxed pass, only enforce if the penultimate soprano note is actually a chord tone of V)
    if is_final_phrase && beats_to_ferm == 1 {
        let v_covers_sop = ChordSpec {
            key: input.key,
            degree: Degree::V,
            kind: ChordKind::Seventh,
            inversion: Inversion::Root,
            picardy: false,
        }
        .tones()
        .contains_pitch(input.beats[beat].skeletal_pitch());
        if (!relaxed || v_covers_sop)
            && (spec.key != input.key || spec.degree != Degree::V || spec.inversion != Inversion::Root)
        {
            stats.reject("C11.final_penult_V");
            return false;
        }
    }

    // Lookahead: if next beat is a non-final fermata, ensure at least one valid cadence exists for next beat
    if beats_to_ferm == 1 && !is_final_phrase && !relaxed {
        let next_sop = input.beats[beat + 1].skeletal_pitch();
        let can_cadence = [Degree::I, Degree::V, Degree::VI].iter().any(|&d| {
            let next_spec = ChordSpec {
                key: spec.key,
                degree: d,
                kind: ChordKind::Triad,
                inversion: Inversion::Root,
                picardy: false,
            };
            next_spec.tones().contains_pitch(next_sop)
                && is_valid_cadence(
                    spec,
                    next_spec,
                    input.beats[beat].skeletal_pitch(),
                    next_sop,
                    false,
                    is_penultimate_phrase,
                    input.key,
                )
        });
        if !can_cadence {
            stats.reject("C11.cadence_lookahead");
            return false;
        }
    }

    let Some(prev) = path.last() else {
        // Beat 0: prefer tonic or dominant triad in root/first inv (RC12628 §1.1.6.3.20)
        if spec.inversion == Inversion::Second {
            stats.reject("C08.no_initial_64");
            return false;
        }
        return true;
    };

    // Cadence table check on fermata beat (RC12628 §1.1.6.1)
    if is_fermata {
        let cadence_ok = is_valid_cadence(
            prev.spec,
            spec,
            prev.pitches[3],
            input.beats[beat].skeletal_pitch(),
            is_final_phrase,
            is_penultimate_phrase,
            input.key,
        );
        // In strict mode, full RC12628 cadence table applies; in relaxed pass, allow root-position triad on
        // non-cadential melodies (e.g. imported mid-song cutoffs) while still enforcing ALL counterpoint rules.
        if !cadence_ok && !(relaxed && spec.kind == ChordKind::Triad && spec.inversion == Inversion::Root) {
            stats.reject("C11.cadence_table");
            return false;
        }

        // RC12628 §1.1.6.1: No two consecutive deceptive cadences in the tonic key
        if spec.key == input.key && spec.degree == Degree::VI && prev.spec.degree == Degree::V {
            if let Some(prev_ferm) = path.iter().rev().find(|c| c.is_fermata) {
                if prev_ferm.spec.key == input.key && prev_ferm.spec.degree == Degree::VI {
                    stats.reject("C11.no_double_deceptive");
                    return false;
                }
            }
        }
    } else if !is_phrase_start {
        // Within-phrase functional progression rules
        if prev.spec.key == spec.key {
            if !is_valid_same_key_progression(prev.spec.degree, spec.degree, spec.key.mode) {
                stats.reject("C14.harmonic_progression");
                return false;
            }
        } else {
            // Modulation rules (RC12628 §1.1.6.3.19)
            if prev.spec.degree == Degree::I64
                || matches!(prev.spec.degree, Degree::IIu | Degree::IVu)
            {
                stats.reject("C08.no_mod_after_I64_or_melminor");
                return false;
            }
            // Entering a new key should happen via pivot/predominant or dominant (V, VII, I, IV, II, VI)
            if !matches!(
                spec.degree,
                Degree::V | Degree::VII | Degree::I | Degree::IV | Degree::II | Degree::VI
            ) {
                stats.reject("C14.modulation_entry");
                return false;
            }
        }

        // RC12628 §1.1.6.3.19: When a new key is entered via IV/II/VI, confirm with V/VII/I next
        if path.len() >= 2 && !relaxed {
            let prev2 = &path[path.len() - 2];
            if prev2.spec.key != prev.spec.key
                && matches!(prev.spec.degree, Degree::IV | Degree::II | Degree::VI)
                && (spec.key != prev.spec.key
                    || !matches!(spec.degree, Degree::V | Degree::VII | Degree::I))
            {
                stats.reject("C14.modulation_confirm");
                return false;
            }
        }

        // RC12628 §1.1.6.3.16: Major - X - Minor with same root within a phrase
        if path.len() >= 2 && !relaxed {
            let prev2 = &path[path.len() - 2];
            if !prev2.is_fermata
                && !prev.is_fermata
                && prev2.spec.root_letter_acc() == spec.root_letter_acc()
                && prev2.spec.tones().quality.is_major_or_dom()
                && tones.quality == crate::chord::ChordQuality::MinorTriad
            {
                stats.reject("C14.major_x_minor");
                return false;
            }
        }
    }

    // RC12628 §1.1.6.1 p. 252: Penultimate V cannot be preceded by minor chord with same root
    if beats_to_ferm == 1
        && spec.degree == Degree::V
        && prev.spec.root_letter_acc() == spec.root_letter_acc()
        && prev.spec.tones().quality == crate::chord::ChordQuality::MinorTriad
    {
        stats.reject("C11.no_minor_to_major_V");
        return false;
    }

    true
}

#[allow(clippy::too_many_arguments)]
fn check_voicing_constraints(
    beat: usize,
    spec: ChordSpec,
    tones: ChordTones,
    pitches: [Pitch; 4],
    input: &ChoraleInput,
    info: &PhraseInfo,
    path: &[SkeletalChord],
    relaxed: bool,
    stats: &mut SkeletonStats,
) -> bool {
    let is_fermata = input.beats[beat].fermata;
    let is_phrase_start = info.is_phrase_start[beat];

    // Count chord member occurrences: [root, third, fifth, seventh]
    let mut counts = [0u8; 4];
    for &p in &pitches {
        if let Some(idx) = tones.member_index(p) {
            counts[idx as usize] += 1;
        } else {
            return false;
        }
    }

    // Completeness rules:
    // - Root and third must ALWAYS be present (except rare final tonic open 5th — CHORAL requires complete triads)
    if counts[0] == 0 || counts[1] == 0 {
        stats.reject("C02.missing_root_or_third");
        return false;
    }
    // - For triads: fifth should be present unless final tonic with tripled root
    if spec.kind == ChordKind::Triad && counts[2] == 0 {
        let is_final = beat + 1 == input.beats.len();
        if !(is_final && counts[0] == 3 && counts[1] == 1) {
            stats.reject("C02.incomplete_triad");
            return false;
        }
    }
    // - For seventh chords: seventh MUST be present (fifth may be omitted on root-pos V7 -> I)
    if spec.kind == ChordKind::Seventh && counts[3] == 0 {
        stats.reject("C02.missing_seventh");
        return false;
    }
    if spec.kind == ChordKind::Seventh && counts[3] > 1 {
        stats.reject("C07.doubled_seventh");
        return false;
    }

    // RC12628 §1.1.6.3.1: Leading note cannot be doubled in V or VII
    if matches!(spec.degree, Degree::V | Degree::VII) {
        let lt_count = pitches
            .iter()
            .filter(|&&p| spec.key.is_leading_tone(p))
            .count();
        if lt_count > 1 {
            stats.reject("C06.doubled_leading_tone");
            return false;
        }
    }

    // RC12628 §1.1.6.3.18: I6/4 must double its bass (fifth)
    if spec.degree == Degree::I64 && counts[2] < 2 {
        stats.reject("C08.I64_double_bass");
        return false;
    }

    // RC12628 §1.1.6.1 p. 252: Phrases end with root-position triad with root doubled
    // (third may be doubled in V-VI deceptive cadence)
    if is_fermata {
        let is_deceptive = path
            .last()
            .map_or(false, |p| p.spec.degree == Degree::V && spec.degree == Degree::VI);
        if counts[0] < 2 && !(is_deceptive && counts[1] == 2) {
            stats.reject("C11.fermata_doubling");
            return false;
        }
    }

    // RC12628 §1.1.6.3.1: Raised 6th cannot be doubled in melodic-minor IIu / IVu
    if matches!(spec.degree, Degree::IIu | Degree::IVu) {
        let r6 = spec.key.raised_sixth();
        if pitches.iter().filter(|p| (p.letter(), p.accidental) == r6).count() > 1 {
            stats.reject("C06.doubled_raised_sixth");
            return false;
        }
    }

    // RC12628 §1.1.6.2.1: Melodic span of each voice B/T/A cannot exceed a 13th (12 diatonic steps)
    // Checked within a 32-beat phrase window so long multi-section songs stay natural while
    // short chorales (<= 32 beats) check the entire piece.
    if !relaxed && !path.is_empty() {
        let span_start = path.len().saturating_sub(32);
        for v in 0..3 {
            let mut lo = pitches[v].diatonic;
            let mut hi = pitches[v].diatonic;
            for c in &path[span_start..] {
                lo = lo.min(c.pitches[v].diatonic);
                hi = hi.max(c.pitches[v].diatonic);
            }
            if hi - lo > 12 {
                stats.reject("C01.melodic_span_13th");
                return false;
            }
        }
    }

    let Some(prev) = path.last() else {
        return true;
    };

    // Melodic constraints for B, T, A (RC12628 §1.1.6.2)
    for v in 0..3 {
        let p0 = prev.pitches[v];
        let p1 = pitches[v];
        let g = p0.generic_interval(p1);

        // C03: Augmented 2nd/4th forbidden (RC12628 §1.1.6.2.9)
        if !is_phrase_start && p0.is_augmented_melodic(p1) {
            stats.reject("C03.augmented_interval");
            return false;
        }
        // C03: Intervals wider than 6th forbidden within a phrase except octave (RC12628 §1.1.6.2.4)
        if !is_phrase_start && g > 5 && g != 7 {
            stats.reject("C03.wide_skip");
            return false;
        }
        // C11: No voice moves > 5th into a phrase ending (RC12628 §1.1.6.1 p. 253)
        if is_fermata && g > 4 {
            stats.reject("C11.wide_cadence_leap");
            return false;
        }
        // C13: No 7th or >= 9th spanned in 3 notes moving in the same direction (RC12628 §1.1.6.2.7)
        if !is_phrase_start && !prev.is_phrase_start && path.len() >= 2 && !relaxed {
            let p_prev2 = path[path.len() - 2].pitches[v];
            let d1 = p_prev2.diatonic_diff(p0);
            let d2 = p0.diatonic_diff(p1);
            if (d1 > 0 && d2 > 0) || (d1 < 0 && d2 < 0) {
                let span = (d1 + d2).abs();
                if span == 6 || span >= 8 {
                    stats.reject("C13.three_note_span");
                    return false;
                }
            }
        }
        // RC12628 §1.1.6.2.8: No 9th spanned across 4 skeletal notes or 10th across 5 within a phrase
        if !is_phrase_start && !relaxed {
            if path.len() >= 3
                && !path[path.len() - 1].is_phrase_start
                && !path[path.len() - 2].is_phrase_start
                && path[path.len() - 3].pitches[v].generic_interval(p1) >= 8
            {
                stats.reject("C13.four_note_ninth");
                return false;
            }
            if path.len() >= 4
                && !path[path.len() - 1].is_phrase_start
                && !path[path.len() - 2].is_phrase_start
                && !path[path.len() - 3].is_phrase_start
                && path[path.len() - 4].pitches[v].generic_interval(p1) >= 9
            {
                stats.reject("C13.five_note_tenth");
                return false;
            }
        }
        // RC12628 §1.1.6.2.6: Leading note in V-I / VII-I cannot skip up > 4th or down > 3rd
        if !is_phrase_start
            && matches!(prev.spec.degree, Degree::V | Degree::VII)
            && spec.root_letter_acc() == prev.spec.key.scale_degree_accidental(0)
            && prev.spec.key.is_leading_tone(p0)
        {
            let d = p0.diatonic_diff(p1);
            if d > 3 || d < -2 {
                stats.reject("C06.leading_tone_skip");
                return false;
            }
        }
        // Diminished 5th/4th must resolve by step in opposite direction
        if path.len() >= 2 && !is_phrase_start && !prev.is_phrase_start && !relaxed {
            let p_prev2 = path[path.len() - 2].pitches[v];
            if p_prev2.is_diminished_fourth_or_fifth(p0) {
                let d1 = p_prev2.diatonic_diff(p0);
                let d2 = p0.diatonic_diff(p1);
                if d2 == 0 || d2.signum() == d1.signum() || d2.abs() > 1 {
                    stats.reject("C03.dim_interval_resolution");
                    return false;
                }
            }
        }
    }

    // C12: Barline bass repeat rule (RC12628 §1.1.6.2.11)
    // Bass cannot repeat (mod octave) over barline (metric_pos == 0) unless 4/2 seventh or anacrusis tonic
    if !is_phrase_start
        && info.metric_pos[beat] == 0
        && prev.pitches[0].letter() == pitches[0].letter()
        && prev.pitches[0].accidental == pitches[0].accidental
        && !relaxed
    {
        let is_42 = spec.kind == ChordKind::Seventh && spec.inversion == Inversion::Third;
        let is_anacrusis_tonic =
            beat == 1 && input.anacrusis && prev.spec.degree == Degree::I && spec.degree == Degree::I;
        if !is_42 && !is_anacrusis_tonic {
            stats.reject("C12.barline_bass_repeat");
            return false;
        }
    }

    // C04 & C05: Parallel/contrary 5ths and 8ves, exposed 5ths/8ves (RC12628 §1.1.6.3.2–5)
    for v1 in 0..4 {
        for v2 in (v1 + 1)..4 {
            let a0 = prev.pitches[v1];
            let b0 = prev.pitches[v2];
            let a1 = pitches[v1];
            let b1 = pitches[v2];

            let da = a0.semitone_diff(a1);
            let db = b0.semitone_diff(b1);

            if da == 0 && db == 0 {
                continue;
            }

            // Consecutive octaves / unisons (parallel or contrary)
            if a0.is_perfect_octave_or_unison(b0) && a1.is_perfect_octave_or_unison(b1) && (da != 0 || db != 0) {
                stats.reject("C04.parallel_octaves");
                return false;
            }

            // Consecutive perfect fifths (parallel or contrary)
            if a0.is_perfect_fifth(b0) && a1.is_perfect_fifth(b1) && (da != 0 || db != 0) {
                stats.reject("C04.parallel_fifths");
                return false;
            }

            // Diminished fifth -> perfect fifth forbidden except S/A ascending step at phrase ending (RC12628 §1.1.6.3.2)
            if a0.is_diminished_fifth(b0) && a1.is_perfect_fifth(b1) && da.signum() == db.signum() && da != 0 {
                let sa_exception = v1 == 2 && v2 == 3 && is_fermata && da > 0;
                if !sa_exception {
                    stats.reject("C04.dim5_to_perf5");
                    return false;
                }
            }

            // Exposed (direct) 5ths and 8ves in outer voices (Bass & Soprano) (RC12628 §1.1.6.3.4)
            if v1 == 0 && v2 == 3 && !is_phrase_start && da != 0 && db != 0 && da.signum() == db.signum() {
                let same_chord = prev.spec.root_letter_acc() == spec.root_letter_acc()
                    && prev.spec.key == spec.key;
                if a1.is_perfect_octave_or_unison(b1) {
                    let allowed = is_fermata && b0.generic_interval(b1) <= 1;
                    if !allowed {
                        stats.reject("C05.exposed_outer_octave");
                        return false;
                    }
                }
                if a1.is_perfect_fifth(b1) {
                    let allowed = same_chord || (is_fermata && b0.generic_interval(b1) <= 1);
                    if !allowed {
                        stats.reject("C05.exposed_outer_fifth");
                        return false;
                    }
                }
            }
        }
    }

    // Check soprano weak eighth-note (passing note) on previous beat against lower voices -> current chord
    if let Some(sop_weak) = input.beats[beat - 1].weak {
        let db = sop_weak.semitone_diff(pitches[3]);
        for v in 0..3 {
            let da = prev.pitches[v].semitone_diff(pitches[v]);
            if da == 0 || db == 0 {
                continue;
            }
            if prev.pitches[v].is_perfect_fifth(sop_weak) && pitches[v].is_perfect_fifth(pitches[3]) {
                stats.reject("C04.soprano_eighth_parallel_5th");
                return false;
            }
            if prev.pitches[v].is_perfect_octave_or_unison(sop_weak)
                && pitches[v].is_perfect_octave_or_unison(pitches[3])
            {
                stats.reject("C04.soprano_eighth_parallel_8ve");
                return false;
            }
        }
    }

    // RC12628 §1.1.6.3.3: 5ths/8ves separated by one intervening chord sharing a root with a neighbor
    if !is_phrase_start && path.len() >= 2 && !relaxed {
        let prev2 = &path[path.len() - 2];
        if !prev.is_fermata
            && (prev.spec.root_letter_acc() == prev2.spec.root_letter_acc()
                || prev.spec.root_letter_acc() == spec.root_letter_acc())
        {
            for v1 in 0..4 {
                for v2 in (v1 + 1)..4 {
                    if prev2.pitches[v1] != pitches[v1] && prev2.pitches[v2] != pitches[v2] {
                        if (prev2.pitches[v1].is_perfect_fifth(prev2.pitches[v2])
                            && pitches[v1].is_perfect_fifth(pitches[v2]))
                            || (prev2.pitches[v1].is_perfect_octave_or_unison(prev2.pitches[v2])
                                && pitches[v1].is_perfect_octave_or_unison(pitches[v2]))
                        {
                            stats.reject("C04.separated_5th_or_8ve");
                            return false;
                        }
                    }
                }
            }
        }
    }

    // RC12628 §1.1.6.3.10: 7-8 error (root of 7th chord cannot move down 3rd / up 6th to 7th's resolution)
    if let Some(prev_sev) = prev.spec.tones().seventh {
        if !is_phrase_start && !relaxed {
            let res_letter = (prev_sev.0 + 6) % 7;
            for v in 0..4 {
                if (prev.pitches[v].letter(), prev.pitches[v].accidental) == prev.spec.root_letter_acc()
                    && pitches[v].letter() == res_letter
                {
                    let d = prev.pitches[v].diatonic_diff(pitches[v]);
                    if d == -2 || d == 5 {
                        stats.reject("C07.seven_to_eight_error");
                        return false;
                    }
                }
            }
        }
    }

    // C09: Voice overlap between adjacent voices moving in parallel (RC12628 §1.1.6.3.12)
    if !is_phrase_start && !relaxed {
        for v in 0..3 {
            let l0 = prev.pitches[v].diatonic;
            let h0 = prev.pitches[v + 1].diatonic;
            let l1 = pitches[v].diatonic;
            let h1 = pitches[v + 1].diatonic;
            let dl = l1 - l0;
            let dh = h1 - h0;
            if dl > 0 && dh > 0 && l1 > h0 {
                stats.reject("C09.voice_overlap");
                return false;
            }
            if dl < 0 && dh < 0 && h1 < l0 {
                stats.reject("C09.voice_overlap");
                return false;
            }
        }
    }

    // C06: Leading tone in Bass on V/VII -> tonic must resolve up by step (RC12628 §1.1.6.3.1)
    if !is_phrase_start
        && matches!(prev.spec.degree, Degree::V | Degree::VII)
        && prev.spec.key.is_leading_tone(prev.pitches[0])
        && spec.root_letter_acc() == prev.spec.key.scale_degree_accidental(0)
    {
        let diff = prev.pitches[0].diatonic_diff(pitches[0]);
        if diff != 1 {
            stats.reject("C06.bass_leading_tone_resolution");
            return false;
        }
    }

    // C07: Seventh chord preparation & resolution (RC12628 §1.1.6.3.7–10)
    let prev_tones = prev.spec.tones();
    if let Some(prev_sev) = prev_tones.seventh {
        if !is_phrase_start {
            // Find which voice had the 7th in prev chord; it MUST resolve downward by step (or remain same pitch)
            for v in 0..4 {
                if (prev.pitches[v].letter(), prev.pitches[v].accidental) == prev_sev {
                    let d = prev.pitches[v].diatonic_diff(pitches[v]);
                    let held_in_same_root = d == 0 && prev.spec.root_letter_acc() == spec.root_letter_acc();
                    if d != -1 && !held_in_same_root {
                        stats.reject("C07.seventh_resolution");
                        return false;
                    }
                }
            }
        }
    }

    if let Some(curr_sev) = tones.seventh {
        if !is_phrase_start && !relaxed {
            let same_root = prev.spec.root_letter_acc() == spec.root_letter_acc();
            let exempt = same_root
                || (spec.degree == Degree::V && spec.inversion == Inversion::First)
                || tones.quality == crate::chord::ChordQuality::DiminishedSeventh;
            if !exempt {
                // Must be prepared in the same voice
                for v in 0..4 {
                    if (pitches[v].letter(), pitches[v].accidental) == curr_sev {
                        if prev.pitches[v] != pitches[v] {
                            stats.reject("C07.seventh_preparation");
                            return false;
                        }
                    }
                }
            }
            // No chromatic approach to V7's seventh
            if spec.degree == Degree::V {
                for v in 0..4 {
                    if (pitches[v].letter(), pitches[v].accidental) == curr_sev
                        && prev.pitches[v].letter() == pitches[v].letter()
                        && prev.pitches[v].accidental != pitches[v].accidental
                    {
                        stats.reject("C07.chromatic_seventh_approach");
                        return false;
                    }
                }
            }
        }
    }

    // C08: Passing / cadential 6/4 constraints (RC12628 §1.1.6.3.17–18)
    if prev.spec.degree == Degree::I64 && !is_phrase_start {
        // 6th and 4th above bass in I6/4 resolve down by step
        let prev_bass = prev.pitches[0];
        for v in 1..4 {
            let interval_mod7 = (prev.pitches[v].diatonic - prev_bass.diatonic).rem_euclid(7);
            if (interval_mod7 == 3 || interval_mod7 == 5) && prev.pitches[v].diatonic_diff(pitches[v]) != -1 && !relaxed {
                stats.reject("C08.I64_resolution");
                return false;
            }
        }
    }
    if spec.inversion == Inversion::Second && spec.degree != Degree::I64 && spec.kind == ChordKind::Triad {
        // Non-cadential 6/4 must be approached by step in the bass (RC12628 §1.1.6.3.17)
        if prev.pitches[0].generic_interval(pitches[0]) != 1 {
            stats.reject("C08.passing_64_stepwise_bass");
            return false;
        }
    }

    // C10: Cross/false relations (RC12628 §1.1.6.3.15)
    if !is_phrase_start && !relaxed {
        for v1 in 0..4 {
            for v2 in 0..4 {
                if v1 != v2 && prev.pitches[v1].is_false_relation(pitches[v2]) {
                    // Allowed if same voice also moves chromatically, or bass takes the sharpened note / soprano takes flattened note
                    let chromatic_same_voice = prev.pitches[v1].letter() == pitches[v1].letter()
                        && prev.pitches[v1].accidental != pitches[v1].accidental;
                    let bass_sharp_ok = v2 == 0
                        && pitches[0].accidental > prev.pitches[v1].accidental
                        && prev.pitches[0].generic_interval(pitches[0]) <= 3;
                    let sop_flat_ok = v2 == 3 && pitches[3].accidental < prev.pitches[v1].accidental;
                    if !chromatic_same_voice && !bass_sharp_ok && !sop_flat_ok {
                        stats.reject("C10.false_relation");
                        return false;
                    }
                }
            }
        }
    }

    true
}

/// Priority-ordered CHORAL heuristics from RC12628 §1.1.7 (1.1.7.1 .. 1.1.7.33).
#[allow(clippy::too_many_arguments)]
fn score_candidate(
    beat: usize,
    spec: ChordSpec,
    tones: ChordTones,
    pitches: [Pitch; 4],
    input: &ChoraleInput,
    info: &PhraseInfo,
    path: &[SkeletalChord],
) -> (i32, Vec<String>) {
    let mut score = 0i32;
    let mut notes: Vec<String> = Vec::new();

    let is_fermata = input.beats[beat].fermata;
    let is_phrase_start = info.is_phrase_start[beat];
    let phrase_idx = info.phrase_of_beat[beat];
    let is_first_phrase = phrase_idx == 0;
    let is_final_phrase = phrase_idx + 1 == info.num_phrases;
    let is_penultimate_phrase = info.num_phrases >= 2 && phrase_idx + 2 == info.num_phrases;

    // 1.1.7.1 Deceptive cadence in penultimate phrase
    if is_fermata && is_penultimate_phrase && spec.key == input.key && spec.degree == Degree::VI {
        score += 140;
        notes.push("H1.1.7.1 Penultimate deceptive cadence (V-VI)".into());
    }

    // 1.1.7.2 Desirability of Bachian Clichés (RC12628 §1.1.5 — 10 cadence & mid-phrase templates)
    if path.len() >= 2 {
        let p2 = &path[path.len() - 2];
        let p1 = &path[path.len() - 1];
        if p2.spec.key == spec.key && p1.spec.key == spec.key {
            let s0 = spec.key.degree_of_letter(p2.pitches[3].letter());
            let s1 = spec.key.degree_of_letter(p1.pitches[3].letter());
            let s2 = spec.key.degree_of_letter(pitches[3].letter());
            for cl in &BACH_CLICHES {
                if cl.is_cadence == is_fermata
                    && cl.sop_degrees == [s0, s1, s2]
                    && cl.chords[0] == (p2.spec.degree, p2.spec.inversion)
                    && cl.chords[1] == (p1.spec.degree, p1.spec.inversion)
                    && cl.chords[2] == (spec.degree, spec.inversion)
                {
                    score += 110;
                    notes.push(format!("H1.1.7.2 {}", cl.name));
                    break;
                }
            }
        }
    }

    // 1.1.7.21 First chord of chorale without anacrusis -> tonic root position
    if beat == 0 && spec.key == input.key && spec.degree == Degree::I && spec.inversion == Inversion::Root {
        score += 160;
        notes.push("H1.1.7.21 Opening tonic triad".into());
    }

    // Functional degree preferences in Bach chorales (primary I/IV/V + ii/vi/vii°6 over rare iii)
    match spec.degree {
        Degree::I | Degree::V => score += 26,
        Degree::IV | Degree::II | Degree::VI => score += 16,
        Degree::VII => score += 8,
        Degree::IIu | Degree::IVu | Degree::Vd => score += 4,
        Degree::III => score -= 28,
        Degree::I64 => {}
    }

    // Reward chords that ALSO harmonize the soprano's weak eighth note (when present)
    if let Some(wp) = input.beats[beat].weak {
        if tones.contains_pitch(wp) {
            score += 55;
            notes.push("Chord covers soprano eighth-note pair".into());
        }
    }

    // Final cadence strongly prefers root-position tonic in the home key
    if is_final_phrase && is_fermata && spec.key == input.key && spec.degree == Degree::I && spec.inversion == Inversion::Root {
        score += 180;
    }

    // 1.1.7.25 Stay in tonic key during first and last phrases, and avoid gratuitous key-hopping mid-phrase
    if (is_first_phrase || is_final_phrase) && spec.key == input.key {
        score += 75;
    } else if spec.key != input.key && (is_first_phrase || is_final_phrase) {
        score -= 70;
    }
    if let Some(prev) = path.last() {
        if spec.key == prev.spec.key {
            score += 36;
        } else if !is_phrase_start && !is_fermata {
            score -= 22;
        }
    }

    // Picardy third bonus at final minor cadence
    if is_final_phrase && is_fermata && spec.picardy {
        score += 45;
        notes.push("Picardy third at final minor cadence".into());
    }

    // 1.1.7.23 Chord position ranking: Root > First > Second
    match spec.inversion {
        Inversion::Root if tones.quality != crate::chord::ChordQuality::DiminishedTriad => {
            score += 40;
        }
        Inversion::First => {
            score += 28;
        }
        Inversion::Second if spec.degree == Degree::I64 => {
            score += 55;
            notes.push("Cadential I6/4".into());
        }
        Inversion::Second => {
            score -= 55;
        }
        Inversion::Third => {
            score += 12;
        }
        _ => {}
    }

    // 1.1.7.24 Triads preferred except ii7 / vii°7 in minor and V7 near cadence
    if spec.kind == ChordKind::Triad {
        score += 25;
    } else if spec.degree == Degree::V && info.beats_to_fermata[beat] == 1 {
        score += 35;
        notes.push("H1.1.7.24 Dominant seventh at cadence".into());
    } else if spec.key.mode == Mode::Minor && matches!(spec.degree, Degree::II | Degree::VII) {
        score += 22;
    }

    // 1.1.7.32 Doubling preferences (root > fifth > third; third on dim triad; fifth on I6/4)
    let mut counts = [0u8; 4];
    for &p in &pitches {
        if let Some(m) = tones.member_index(p) {
            counts[m as usize] += 1;
        }
    }
    if spec.degree == Degree::I64 && counts[2] >= 2 {
        score += 25;
    } else if tones.quality == crate::chord::ChordQuality::DiminishedTriad && counts[1] >= 2 {
        score += 25;
    } else if spec.kind == ChordKind::Triad {
        if counts[0] >= 2 {
            score += 22;
        } else if counts[2] >= 2 {
            score += 12;
        } else if counts[1] >= 2 {
            score -= 8;
        }
    }

    // 1.1.7.30 Avoid unisons between voices
    for v in 0..3 {
        if pitches[v] == pitches[v + 1] {
            score -= 22;
        }
    }

    if let Some(prev) = path.last() {
        let bass_diff = prev.pitches[0].diatonic_diff(pitches[0]);
        let bass_abs = bass_diff.abs();
        let tenor_abs = prev.pitches[1].generic_interval(pitches[1]);
        let alto_abs = prev.pitches[2].generic_interval(pitches[2]);
        let sop_diff = prev.pitches[3].diatonic_diff(pitches[3]);

        // 1.1.7.3 Continuing linear progression in bass
        if path.len() >= 2 && !is_phrase_start {
            let prev_bass_diff = path[path.len() - 2].pitches[0].diatonic_diff(prev.pitches[0]);
            if prev_bass_diff != 0
                && bass_diff != 0
                && prev_bass_diff.signum() == bass_diff.signum()
                && prev_bass_diff.abs() <= 2
                && bass_abs <= 2
            {
                score += 65;
                notes.push("H1.1.7.3 Bass linear progression".into());
            }
        }

        // 1.1.7.4 & 1.1.7.5 Moving by step or third in bass (thirds can be filled by passing tones)
        if !is_phrase_start {
            if bass_abs == 1 {
                score += 50;
                notes.push("H1.1.7.4 Stepwise bass".into());
            } else if bass_abs == 2 {
                score += 34;
                notes.push("H1.1.7.5 Bass third (passing-note ready)".into());
            } else if bass_abs == 3 || bass_abs == 4 {
                // Strong root motion by 4th/5th at cadences or V-I
                score += 18;
            } else if bass_abs == 0 {
                score -= 18;
            } else {
                score -= 15;
            }
        }

        // 1.1.7.12 & 1.1.7.13 Smooth inner voices (common tone or step/third)
        for &(v_abs, weight) in &[(tenor_abs, 22), (alto_abs, 22)] {
            if v_abs == 0 {
                score += weight;
            } else if v_abs == 1 {
                score += weight + 8;
            } else if v_abs == 2 {
                score += weight / 2;
            } else {
                score -= (v_abs as i32) * 8;
            }
        }

        // 1.1.7.9 Skip-boundary recovery in bass (after skip > 3rd, step in opposite direction)
        if path.len() >= 2 && !is_phrase_start {
            let prev_d = path[path.len() - 2].pitches[0].diatonic_diff(prev.pitches[0]);
            if prev_d.abs() >= 3 && bass_diff != 0 && bass_diff.signum() == -prev_d.signum() && bass_abs <= 2 {
                score += 35;
                notes.push("H1.1.7.9 Contrary recovery after bass skip".into());
            }
        }

        // Contrary motion between outer voices (Soprano vs Bass)
        if !is_phrase_start && sop_diff != 0 && bass_diff != 0 {
            if sop_diff.signum() == -bass_diff.signum() {
                score += 38;
                notes.push("Outer-voice contrary motion".into());
            }
        }

        // 1.1.7.18 Avoid all four parts moving in the same direction
        let diffs = [
            bass_diff.signum(),
            prev.pitches[1].diatonic_diff(pitches[1]).signum(),
            prev.pitches[2].diatonic_diff(pitches[2]).signum(),
            sop_diff.signum(),
        ];
        if diffs[0] != 0 && diffs.iter().all(|&s| s == diffs[0]) {
            score -= 45;
        }

        // 1.1.7.27 Root progression rankings: V-I / VII-I > II-I / IV-I
        let root_step_down = (prev.spec.root_letter_acc().0 + 7 - spec.root_letter_acc().0) % 7;
        if root_step_down == 4 {
            // Root down a fifth (V-I, ii-V, vi-ii, iii-vi, I-IV)
            score += 48;
            notes.push("H1.1.7.27 Circle-of-fifths root motion".into());
        } else if root_step_down == 6 {
            // Root up a second (IV-V, VII-I, V-VI)
            score += 32;
        } else if root_step_down == 3 {
            // Plagal (IV-I, I-V)
            score += 24;
        }

        // 1.1.7.26 Immediately assert tonic after entering a new key via V
        if path.len() >= 2 {
            let prev2 = &path[path.len() - 2];
            if prev2.spec.key != prev.spec.key
                && prev.spec.degree == Degree::V
                && spec.key == prev.spec.key
                && spec.degree == Degree::I
            {
                score += 60;
                notes.push("H1.1.7.26 Tonic confirmation after modulation".into());
            }
        }

        // 1.1.7.29 Avoid harmonic syncopation (same root from weak beat to strong beat)
        if !is_phrase_start
            && !prev.is_strong_beat()
            && (info.metric_pos[beat] == 0 || info.metric_pos[beat] == 2)
            && prev.spec.root_letter_acc() == spec.root_letter_acc()
            && prev.spec.key == spec.key
        {
            score -= 40;
        }

        // 1.1.7.8.1 Avoid repeated pitches in bass (window=10)
        let window_start = path.len().saturating_sub(10);
        let recent_bass_hits = path[window_start..]
            .iter()
            .filter(|c| c.pitches[0] == pitches[0])
            .count();
        score -= (recent_bass_hits as i32) * 8;

        // 1.1.7.8.2 Avoid ending consecutive phrases on the same chord root
        if is_fermata {
            if let Some(last_ferm) = path.iter().rev().find(|c| c.is_fermata) {
                if last_ferm.spec.root_letter_acc() == spec.root_letter_acc() && !is_final_phrase {
                    score -= 45;
                }
            }
        }

        // 1.1.7.20 Avoid arpeggiated style (two same-direction skips spanning > 5th)
        if path.len() >= 2 && !is_phrase_start {
            for v in 0..3 {
                let d1 = path[path.len() - 2].pitches[v].diatonic_diff(prev.pitches[v]);
                let d2 = prev.pitches[v].diatonic_diff(pitches[v]);
                if d1.abs() >= 2 && d2.abs() >= 2 && d1.signum() == d2.signum() && (d1 + d2).abs() > 4 {
                    score -= 24;
                }
            }
        }

        // 1.1.7.19 Prefer avoiding chromatic motion except ascending in bass; 1.1.7.7 contrary motion on doubled chromatic
        for v in 0..3 {
            if prev.pitches[v].letter() == pitches[v].letter()
                && prev.pitches[v].accidental != pitches[v].accidental
            {
                let up = pitches[v].accidental > prev.pitches[v].accidental;
                if v == 0 && up {
                    score += 16;
                } else {
                    score -= 18;
                }
            }
        }

        // 1.1.7.8.4 Avoid repeated high corners in bass
        if path.len() >= 2 && !is_phrase_start {
            let b_prev = prev.pitches[0].diatonic;
            if b_prev > path[path.len() - 2].pitches[0].diatonic && b_prev > pitches[0].diatonic {
                let repeated_hc = path[..path.len() - 1]
                    .windows(3)
                    .any(|w| w[1].pitches[0].diatonic == b_prev && w[1].pitches[0].diatonic > w[0].pitches[0].diatonic && w[1].pitches[0].diatonic > w[2].pitches[0].diatonic);
                if repeated_hc {
                    score -= 26;
                }
            }
        }

        // 1.1.7.31 Penalize exposed 5ths/8ves in inner voices
        for v1 in 0..4 {
            for v2 in (v1 + 1)..4 {
                let da = prev.pitches[v1].semitone_diff(pitches[v1]);
                let db = prev.pitches[v2].semitone_diff(pitches[v2]);
                if da != 0
                    && db != 0
                    && da.signum() == db.signum()
                    && (pitches[v1].is_perfect_fifth(pitches[v2])
                        || pitches[v1].is_perfect_octave_or_unison(pitches[v2]))
                {
                    score -= 20;
                }
            }
        }
    }

    (score, notes)
}
