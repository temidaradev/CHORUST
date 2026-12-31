use std::f64::consts::{FRAC_PI_4, TAU};

use crate::solver::HarmonizedChorale;

/// Timbre preset for built-in 4-part chorale audio synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentTimbre {
    PipeOrgan,
    Harpsichord,
    ChoirPad,
}

impl InstrumentTimbre {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => InstrumentTimbre::Harpsichord,
            2 => InstrumentTimbre::ChoirPad,
            _ => InstrumentTimbre::PipeOrgan,
        }
    }
}

/// Synthesize a harmonized chorale into 16-bit signed **stereo** interleaved PCM samples
/// (`[L0, R0, L1, R1, ...]`) at `sample_rate` (e.g. 44100 Hz).
/// Returns `(interleaved_stereo_pcm, slice_start_frames)` so the GUI playhead stays frame-accurate.
pub fn synthesize_pcm(
    chorale: &HarmonizedChorale,
    bpm: u32,
    sample_rate: u32,
    timbre: InstrumentTimbre,
    voice_enabled: [bool; 4],
) -> (Vec<i16>, Vec<usize>) {
    let bpm = bpm.clamp(36, 200) as f64;
    let sr = sample_rate.max(8000) as f64;
    let eighth_sec = 30.0 / bpm;

    let slices = &chorale.fill_in.slices;
    let mut slice_starts = Vec::with_capacity(slices.len() + 1);
    let mut cur_frame = 0usize;
    for s in slices {
        slice_starts.push(cur_frame);
        let dur_sec = if s.is_fermata && !s.is_strong_eighth {
            eighth_sec * 2.6
        } else {
            eighth_sec
        };
        cur_frame += (dur_sec * sr).round() as usize;
    }
    slice_starts.push(cur_frame);

    // Extra tail for natural baroque church hall decay
    let tail_frames = (1.0 * sr) as usize;
    let total_frames = cur_frame + tail_frames;
    let mut mix_l = vec![0.0_f64; total_frames];
    let mut mix_r = vec![0.0_f64; total_frames];

    // Balance SATB gains and classic baroque choir/organ stereo placement:
    // [Bass, Tenor, Alto, Soprano] -> Bass right-center, Tenor slight right, Alto slight left, Soprano left-center
    let voice_gains = [0.30_f64, 0.22, 0.23, 0.31];
    let voice_pans = [0.36_f64, 0.16, -0.16, -0.38]; // -1.0 = full left, +1.0 = full right

    for v in 0..4 {
        if !voice_enabled[v] {
            continue;
        }
        let gain = voice_gains[v];
        // Equal-power stereo panning
        let angle = (voice_pans[v] + 1.0) * FRAC_PI_4;
        let pan_l = angle.cos();
        let pan_r = angle.sin();

        for note in &chorale.fill_in.melodic_strings[v] {
            let start = slice_starts.get(note.start_slice).copied().unwrap_or(0);
            let end_idx = (note.start_slice + note.duration_eighths).min(slices.len());
            let end = slice_starts.get(end_idx).copied().unwrap_or(cur_frame);
            if end <= start {
                continue;
            }
            let note_len = end - start;
            let freq = note.pitch.freq_hz();

            // Slight legato breath release
            let release_len = ((0.07 * sr) as usize).min(tail_frames);
            let render_end = (end + release_len).min(total_frames);

            for frame in start..render_end {
                let t = (frame - start) as f64 / sr;
                let note_dur_s = note_len as f64 / sr;
                let env = envelope(t, note_dur_s, timbre);
                if env <= 0.0001 {
                    continue;
                }
                let (sig_l, sig_r) = oscillator_stereo(freq, t, timbre, v, pan_l, pan_r);
                mix_l[frame] += sig_l * env * gain;
                mix_r[frame] += sig_r * env * gain;
            }
        }
    }

    // True stereo baroque church ambience (asymmetric L/R early reflections + cross-feed diffusion)
    let dl1 = (0.031 * sr) as usize;
    let dl2 = (0.059 * sr) as usize;
    let dl3 = (0.097 * sr) as usize;
    let dr1 = (0.037 * sr) as usize;
    let dr2 = (0.067 * sr) as usize;
    let dr3 = (0.109 * sr) as usize;

    let mut pcm = Vec::with_capacity(total_frames * 2);
    for i in 0..total_frames {
        let mut l = mix_l[i];
        let mut r = mix_r[i];

        if i >= dl1 {
            l += 0.17 * mix_l[i - dl1] + 0.09 * mix_r[i - dl1];
        }
        if i >= dl2 {
            l += 0.11 * mix_r[i - dl2] + 0.06 * mix_l[i - dl2];
        }
        if i >= dl3 {
            l += 0.07 * mix_l[i - dl3];
        }

        if i >= dr1 {
            r += 0.17 * mix_r[i - dr1] + 0.09 * mix_l[i - dr1];
        }
        if i >= dr2 {
            r += 0.11 * mix_l[i - dr2] + 0.06 * mix_r[i - dr2];
        }
        if i >= dr3 {
            r += 0.07 * mix_r[i - dr3];
        }

        let out_l = ((l * 0.90).tanh() * 31000.0).clamp(-32767.0, 32767.0) as i16;
        let out_r = ((r * 0.90).tanh() * 31000.0).clamp(-32767.0, 32767.0) as i16;
        pcm.push(out_l);
        pcm.push(out_r);
    }

    (pcm, slice_starts)
}

fn envelope(t: f64, dur: f64, timbre: InstrumentTimbre) -> f64 {
    match timbre {
        InstrumentTimbre::PipeOrgan => {
            let attack = 0.025;
            let release = 0.06;
            if t < attack {
                t / attack
            } else if t < dur {
                1.0
            } else {
                let r = (t - dur) / release;
                (1.0 - r).max(0.0)
            }
        }
        InstrumentTimbre::Harpsichord => {
            let attack = 0.005;
            let decay = (-t * 2.8).exp();
            if t < attack {
                (t / attack) * decay
            } else if t < dur {
                decay
            } else {
                let r = (t - dur) / 0.045;
                decay * (1.0 - r).max(0.0)
            }
        }
        InstrumentTimbre::ChoirPad => {
            let attack = 0.065;
            let release = 0.085;
            if t < attack {
                (t / attack).powf(1.2)
            } else if t < dur {
                0.95 + 0.05 * (t * 4.5 * TAU).sin()
            } else {
                let r = (t - dur) / release;
                (1.0 - r).max(0.0)
            }
        }
    }
}

/// Stereo oscillator with subtle inter-channel detuning/phase width for authentic ensemble realism.
fn oscillator_stereo(
    freq: f64,
    t: f64,
    timbre: InstrumentTimbre,
    voice: usize,
    pan_l: f64,
    pan_r: f64,
) -> (f64, f64) {
    let w = TAU * freq * t;
    match timbre {
        InstrumentTimbre::PipeOrgan => {
            // Subtle 0.12% dual-rank chorus detune between L/R pipe chests + centered 16' Bass pedal
            let w_l = TAU * (freq * 0.9994) * t;
            let w_r = TAU * (freq * 1.0006) * t;
            let sub = if voice == 0 { 0.24 * (0.5 * w).sin() } else { 0.0 };
            let rank_l = 0.55 * w_l.sin()
                + 0.26 * (2.0 * w_l).sin()
                + 0.12 * (3.0 * w_l).sin()
                + 0.07 * (4.0 * w_l).sin()
                + 0.03 * (6.0 * w_l).sin();
            let rank_r = 0.55 * w_r.sin()
                + 0.26 * (2.0 * w_r).sin()
                + 0.12 * (3.0 * w_r).sin()
                + 0.07 * (4.0 * w_r).sin()
                + 0.03 * (6.0 * w_r).sin();
            (rank_l * pan_l + sub * 0.707, rank_r * pan_r + sub * 0.707)
        }
        InstrumentTimbre::Harpsichord => {
            let bright = (-t * 4.0).exp();
            let body = 0.46 * w.sin()
                + 0.28 * (2.0 * w).sin()
                + (0.18 * bright + 0.05) * (3.0 * w).sin()
                + (0.12 * bright) * (4.0 * w).sin()
                + (0.09 * bright) * (5.0 * w).sin()
                + (0.06 * bright) * (6.0 * w).sin();
            (body * pan_l, body * pan_r)
        }
        InstrumentTimbre::ChoirPad => {
            // Stereo ensemble vibrato (slightly phase-offset L/R voices)
            let vib_l = 1.0 + 0.0026 * (TAU * 5.0 * t).sin();
            let vib_r = 1.0 + 0.0026 * (TAU * 5.2 * t + 1.1).sin();
            let wl = TAU * freq * vib_l * t;
            let wr = TAU * freq * vib_r * t;
            let sl = 0.65 * wl.sin() + 0.22 * (2.0 * wl).sin() + 0.09 * (3.0 * wl).sin() + 0.04 * (4.0 * wl).sin();
            let sr = 0.65 * wr.sin() + 0.22 * (2.0 * wr).sin() + 0.09 * (3.0 * wr).sin() + 0.04 * (4.0 * wr).sin();
            (sl * pan_l, sr * pan_r)
        }
    }
}

/// Encode 16-bit interleaved stereo PCM samples into a standard RIFF WAVE file.
pub fn encode_wav(pcm: &[i16], sample_rate: u32) -> Vec<u8> {
    let num_channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = num_channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate * block_align as u32;
    let data_bytes = (pcm.len() * 2) as u32;
    let file_size = 36 + data_bytes;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&num_channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}
