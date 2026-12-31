use std::time::Instant;

use crate::chord::SkeletalChord;
use crate::fillin::{run_fill_in_views, FillInResult};
use crate::notation::ChoraleInput;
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

/// Harmonize a chorale melody using all six viewpoints of Kemal Ebcioğlu's CHORAL architecture.
pub fn harmonize(input: &ChoraleInput, config: &ChoralConfig) -> Result<HarmonizedChorale, String> {
    let t0 = Instant::now();

    // View 1: Chord Skeleton (generate-and-test + RC12628 constraints + 33 heuristics + backtracking)
    let (skeleton, skeleton_stats) = solve_chord_skeleton(input, &config.skeleton)?;

    // Views 2–5: Fill-In state machines, Melodic String, Merged Melodic String, Time-Slice
    let fill_in = if config.enable_fill_in {
        run_fill_in_views(input, &skeleton)
    } else {
        // Plain quarter-note skeleton without eighth-note fill-in ornaments
        plain_slices_from_skeleton(input, &skeleton)
    };

    // View 6: Schenkerian Analysis (Descant + Bass)
    let schenker = analyze_schenker(input, &skeleton);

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

fn plain_slices_from_skeleton(input: &ChoraleInput, skeleton: &[SkeletalChord]) -> FillInResult {
    use crate::fillin::{FillInState, MelodicNote, OrnamentKind, TimeSlice};

    let mut slices = Vec::with_capacity(skeleton.len() * 2);
    for (b, ch) in skeleton.iter().enumerate() {
        let sop_weak = input.beats[b].weak;
        let idx0 = slices.len();
        slices.push(TimeSlice {
            slice_index: idx0,
            beat_index: b,
            is_strong_eighth: true,
            pitches: ch.pitches,
            struck: [true; 4],
            states: [FillInState::Normal; 4],
            ornaments: [OrnamentKind::Skeletal; 4],
            key: ch.spec.key,
            is_fermata: ch.is_fermata,
        });
        let idx1 = slices.len();
        slices.push(TimeSlice {
            slice_index: idx1,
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
    }
}
