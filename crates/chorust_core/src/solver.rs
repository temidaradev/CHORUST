use std::time::Instant;

use crate::chord::SkeletalChord;
use crate::fillin::{run_fill_in_views, FillInResult};
use crate::notation::{ChoraleInput, SopranoBeat};
use crate::pitch::{Key, Mode};
use crate::schenker::{analyze_schenker, SchenkerAnalysis};
use crate::skeleton::{solve_chord_skeleton, SkeletonConfig, SkeletonStats};

/// Configuration for the full 6-viewpoint CHORAL harmonization pipeline.
#[derive(Debug, Clone)]
pub struct ChoralConfig {
    pub skeleton: SkeletonConfig,
    /// Enable View 2–5 fill-in ornamentations (passing notes, suspensions, accented passing notes).
    pub enable_fill_in: bool,
}

impl Default for ChoralConfig {
    fn default() -> Self {
        Self {
            skeleton: SkeletonConfig::default(),
            enable_fill_in: true,
        }
    }
}

/// Complete output of all six CHORAL viewpoints.
#[derive(Debug, Clone)]
pub struct HarmonizedChorale {
    pub input: ChoraleInput,
    /// View 1: Chord Skeleton
    pub skeleton: Vec<SkeletalChord>,
    /// View 1 search & rule statistics
    pub skeleton_stats: SkeletonStats,
    /// Views 2–5: Fill-In, Melodic String, Merged Melodic String, Time-Slice
    pub fill_in: FillInResult,
    /// View 6: Schenkerian Analysis (Descant Urlinie + Bass Bassbrechung)
    pub schenker: SchenkerAnalysis,
    /// Total harmonization time in milliseconds
    pub elapsed_ms: f64,
}

/// Harmonize a chorale in ANY of the 24 major/minor keys using CHORAL's canonical C major / A minor
/// engine with automatic pre/post-transposition (RC12628 §1.1.6.2.2) and coupled Fill-In verification.
pub fn harmonize(input: &ChoraleInput, config: &ChoralConfig) -> Result<HarmonizedChorale, String> {
    let t0 = Instant::now();
    let shift_to_canon = input.key.shift_to_canonical();
    let canon_key = match input.key.mode {
        Mode::Major => Key::C_MAJOR,
        Mode::Minor => Key::A_MINOR,
    };

    let canon_input = if shift_to_canon == 0 {
        input.clone()
    } else {
        transpose_input(input, shift_to_canon, canon_key)
    };

    // Coupled Skeleton <-> Fill-In loop: if Fill-In hits a fallback on solution k, try k+1..k+3
    let base_idx = config.skeleton.solution_index;
    let mut best_attempt: Option<(Vec<SkeletalChord>, SkeletonStats, FillInResult)> = None;

    for offset in 0..3 {
        let mut sk_cfg = config.skeleton.clone();
        sk_cfg.solution_index = base_idx + offset;
        sk_cfg.range_shift_semitones = shift_to_canon;
        let (skeleton, stats) = match solve_chord_skeleton(&canon_input, &sk_cfg) {
            Ok(res) => res,
            Err(e) => {
                if offset == 0 {
                    return Err(e);
                }
                break;
            }
        };
        let fill_in = if config.enable_fill_in {
            run_fill_in_views(&canon_input, &skeleton)
        } else {
            plain_slices_from_skeleton(&canon_input, &skeleton)
        };
        let clean = !fill_in.had_fallback;
        best_attempt = Some((skeleton, stats, fill_in));
        if clean {
            break;
        }
    }

    let (mut skeleton, skeleton_stats, mut fill_in) = best_attempt.unwrap();
    let mut schenker = analyze_schenker(&canon_input, &skeleton);

    // Transpose realized SATB chorale back to the user's target key if non-canonical
    if shift_to_canon != 0 {
        transpose_output(
            &mut skeleton,
            &mut fill_in,
            &mut schenker,
            -shift_to_canon,
            input.key.prefers_flats(),
        );
    }

    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    Ok(HarmonizedChorale {
        input: input.clone(),
        skeleton,
        skeleton_stats,
        fill_in,
        schenker,
        elapsed_ms,
    })
}

fn transpose_input(input: &ChoraleInput, shift: i16, target_key: Key) -> ChoraleInput {
    let flats = target_key.prefers_flats();
    let beats: Vec<SopranoBeat> = input
        .beats
        .iter()
        .map(|b| SopranoBeat {
            strong: b.strong.transpose(shift, flats),
            weak: b.weak.map(|w| w.transpose(shift, flats)),
            tied_from_prev: b.tied_from_prev,
            fermata: b.fermata,
            state_hint: b.state_hint,
        })
        .collect();
    ChoraleInput {
        title: input.title.clone(),
        choral_no: input.choral_no,
        anacrusis: input.anacrusis,
        tonic_pitch: input.tonic_pitch.transpose(shift, flats),
        key: target_key,
        fund_prog: input.fund_prog,
        bpm: input.bpm,
        beats,
    }
}

fn transpose_output(
    skeleton: &mut [SkeletalChord],
    fill_in: &mut FillInResult,
    schenker: &mut SchenkerAnalysis,
    shift: i16,
    flats: bool,
) {
    let shift_key = |k: Key| -> Key {
        let new_pc = (k.tonic_pc() as i16 + shift).rem_euclid(12) as u8;
        Key::from_pc_mode(new_pc, k.mode)
    };
    for ch in skeleton.iter_mut() {
        ch.spec.key = shift_key(ch.spec.key);
        for p in &mut ch.pitches {
            *p = p.transpose(shift, flats);
        }
    }
    for sl in &mut fill_in.slices {
        sl.key = shift_key(sl.key);
        for p in &mut sl.pitches {
            *p = p.transpose(shift, flats);
        }
    }
    for v in 0..4 {
        for n in &mut fill_in.melodic_strings[v] {
            n.pitch = n.pitch.transpose(shift, flats);
            n.key = shift_key(n.key);
        }
        for n in &mut fill_in.merged_melodic_strings[v] {
            n.pitch = n.pitch.transpose(shift, flats);
            n.key = shift_key(n.key);
        }
    }
    for s in schenker.descant_slurs.iter_mut().chain(schenker.bass_slurs.iter_mut()) {
        s.from_pitch = s.from_pitch.transpose(shift, flats);
        s.to_pitch = s.to_pitch.transpose(shift, flats);
    }
}

fn plain_slices_from_skeleton(input: &ChoraleInput, skeleton: &[SkeletalChord]) -> FillInResult {
    use crate::fillin::{FillInState, MelodicNote, OrnamentKind, TimeSlice};

    let mut slices = Vec::with_capacity(skeleton.len() * 2);
    for (b, ch) in skeleton.iter().enumerate() {
        let sop_weak = input.beats[b].weak;
        slices.push(TimeSlice {
            slice_index: slices.len(),
            beat_index: b,
            is_strong_eighth: true,
            pitches: ch.pitches,
            struck: [true; 4],
            states: [FillInState::Normal; 4],
            ornaments: [OrnamentKind::Skeletal; 4],
            key: ch.spec.key,
            is_fermata: ch.is_fermata,
        });
        slices.push(TimeSlice {
            slice_index: slices.len(),
            beat_index: b,
            is_strong_eighth: false,
            pitches: [
                ch.pitches[0],
                ch.pitches[1],
                ch.pitches[2],
                sop_weak.unwrap_or(ch.pitches[3]),
            ],
            struck: [false, false, false, sop_weak.is_some()],
            states: [FillInState::Normal; 4],
            ornaments: [OrnamentKind::Skeletal; 4],
            key: ch.spec.key,
            is_fermata: ch.is_fermata,
        });
    }

    let mut melodic: [Vec<MelodicNote>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut merged: [Vec<MelodicNote>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for v in 0..4 {
        for s in &slices {
            if s.struck[v] || melodic[v].is_empty() {
                melodic[v].push(MelodicNote {
                    pitch: s.pitches[v],
                    start_slice: s.slice_index,
                    duration_eighths: 1,
                    key: s.key,
                    is_high_corner: false,
                });
            } else if let Some(last) = melodic[v].last_mut() {
                last.duration_eighths += 1;
            }
        }
        for n in &melodic[v] {
            if let Some(last) = merged[v].last_mut() {
                if last.pitch == n.pitch {
                    last.duration_eighths += n.duration_eighths;
                    continue;
                }
            }
            merged[v].push(n.clone());
        }
    }

    FillInResult {
        slices,
        melodic_strings: melodic,
        merged_melodic_strings: merged,
        passing_notes_added: 0,
        suspensions_added: 0,
        accented_passing_added: 0,
        neighbor_notes_added: 0,
        audit_notes: vec!["Fill-in ornamentations disabled (chord skeleton only).".to_string()],
        had_fallback: false,
    }
}
