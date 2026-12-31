use std::f64::consts::TAU;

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

/// Synthesize a harmonized chorale into 16-bit signed mono PCM samples (at `sample_rate`, e.g. 44100 Hz).
/// Returns `(pcm_samples, slice_start_samples)` so the GUI can synchronize the playback cursor accurately.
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
    let mut cur_sample = 0usize;
    for s in slices {
        slice_starts.push(cur_sample);
        let dur_sec = if s.is_fermata && !s.is_strong_eighth {
            eighth_sec * 2.6
        } else {
            eighth_sec
        };
        cur_sample += (dur_sec * sr).round() as usize;
    }
    slice_starts.push(cur_sample);

    // Extra tail for natural baroque hall release
    let tail_samples = (0.8 * sr) as usize;
    let total_samples = cur_sample + tail_samples;
    let mut mix = vec![0.0_f64; total_samples];

    // Balance SATB gains nicely (Soprano & Bass slightly more prominent, inner voices warm)
    let voice_gains = [0.28_f64, 0.21, 0.22, 0.30];

    for v in 0..4 {
        if !voice_enabled[v] {
            continue;
        }
        let gain = voice_gains[v];
        for note in &chorale.fill_in.melodic_strings[v] {
            let start = slice_starts
                .get(note.start_slice)
                .copied()
                .unwrap_or(0);
            let end_idx = (note.start_slice + note.duration_eighths).min(slices.len());
            let end = slice_starts.get(end_idx).copied().unwrap_or(cur_sample);
            if end <= start {
                continue;
            }
            let note_len = end - start;
            let freq = note.pitch.freq_hz();

            // Slight legato breath release
            let release_len = ((0.06 * sr) as usize).min(tail_samples);
            let render_end = (end + release_len).min(total_samples);

            for s_idx in start..render_end {
                let t = (s_idx - start) as f64 / sr;
                let note_dur_s = note_len as f64 / sr;
                let env = envelope(t, note_dur_s, timbre);
                if env <= 0.0001 {
                    continue;
                }
                let sample = oscillator(freq, t, timbre, v);
                mix[s_idx] += sample * env * gain;
            }
        }
    }

    // Gentle Schroeder-style single-tap early reflection for baroque church ambience
    let delay1 = (0.043 * sr) as usize;
    let delay2 = (0.071 * sr) as usize;
    let mut wet = vec![0.0_f64; total_samples];
    for i in 0..total_samples {
        let mut val = mix[i];
        if i >= delay1 {
            val += 0.16 * mix[i - delay1];
        }
        if i >= delay2 {
            val += 0.10 * mix[i - delay2];
        }
        wet[i] = val;
    }

    // Soft limiter + convert to i16
    let pcm: Vec<i16> = wet
        .into_iter()
        .map(|x| {
            let shaped = (x * 0.88).tanh();
            (shaped * 31000.0).clamp(-32767.0, 32767.0) as i16
        })
        .collect();

    (pcm, slice_starts)
}

fn envelope(t: f64, dur: f64, timbre: InstrumentTimbre) -> f64 {
    match timbre {
        InstrumentTimbre::PipeOrgan => {
            let attack = 0.025;
            let release = 0.055;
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
                let r = (t - dur) / 0.04;
                decay * (1.0 - r).max(0.0)
            }
        }
        InstrumentTimbre::ChoirPad => {
            let attack = 0.065;
            let release = 0.08;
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

fn oscillator(freq: f64, t: f64, timbre: InstrumentTimbre, voice: usize) -> f64 {
    let w = TAU * freq * t;
    match timbre {
        InstrumentTimbre::PipeOrgan => {
            // Baroque Principal 8' + Octave 4' + Quint 2-2/3' + subtle 16' pedal on Bass
            let sub = if voice == 0 { 0.24 * (0.5 * w).sin() } else { 0.0 };
            0.55 * w.sin()
                + 0.26 * (2.0 * w).sin()
                + 0.12 * (3.0 * w).sin()
                + 0.07 * (4.0 * w).sin()
                + 0.03 * (6.0 * w).sin()
                + sub
        }
        InstrumentTimbre::Harpsichord => {
            // Plucked string spectrum (bright odd + even harmonics, fading high partials)
            let bright = (-t * 4.0).exp();
            0.46 * w.sin()
                + 0.28 * (2.0 * w).sin()
                + (0.18 * bright + 0.05) * (3.0 * w).sin()
                + (0.12 * bright) * (4.0 * w).sin()
                + (0.09 * bright) * (5.0 * w).sin()
                + (0.06 * bright) * (6.0 * w).sin()
        }
        InstrumentTimbre::ChoirPad => {
            // Warm vowel formant-like blend with subtle vibrato
            let vib = 1.0 + 0.0025 * (TAU * 5.1 * t).sin();
            let wv = TAU * freq * vib * t;
            0.65 * wv.sin()
                + 0.22 * (2.0 * wv).sin()
                + 0.09 * (3.0 * wv).sin()
                + 0.04 * (4.0 * wv).sin()
        }
    }
}

/// Encode 16-bit mono PCM samples into a standard RIFF WAVE file.
pub fn encode_wav(pcm: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (pcm.len() * 2) as u32;
    let file_size = 36 + data_bytes;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}
