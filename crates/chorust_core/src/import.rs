use std::fs;
use std::path::Path;
use std::process::Command;

use crate::notation::{parse_choral_solfege, ChoraleInput, FundamentalProgression, SopranoBeat, SopranoStateHint};
use crate::pitch::{Key, Mode, Pitch};

/// Import any supported file: `.bsl`/`.txt`, `.mid`/`.midi`, or audio (`.flac`, `.mp3`, `.wav`, `.ogg`, `.m4a`, `.opus`).
pub fn import_any_file(path: &Path) -> Result<ChoraleInput, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Chorale")
        .to_string();

    match ext.as_str() {
        "bsl" | "txt" => {
            let txt = fs::read_to_string(path).map_err(|e| format!("read error: {e}"))?;
            parse_choral_solfege(&txt)
        }
        "mid" | "midi" => {
            let bytes = fs::read(path).map_err(|e| format!("read MIDI error: {e}"))?;
            import_midi_bytes(&bytes, &title)
        }
        "flac" | "mp3" | "wav" | "ogg" | "m4a" | "aac" | "opus" | "aiff" => {
            import_audio_file(path, &title)
        }
        _ => Err(format!(
            "Unsupported file extension '.{ext}'. Use .flac, .mp3, .wav, .ogg, .m4a, .mid, or .bsl"
        )),
    }
}

/// Pure-Rust Standard MIDI File (SMF Format 0/1) melody extractor.
pub fn import_midi_bytes(data: &[u8], title: &str) -> Result<ChoraleInput, String> {
    if data.len() < 14 || &data[0..4] != b"MThd" {
        return Err("Not a valid Standard MIDI file (missing MThd)".into());
    }
    let division = u16::from_be_bytes([data[12], data[13]]) as u32;
    if division == 0 || (division & 0x8000) != 0 {
        return Err("Unsupported SMPTE MIDI timing".into());
    }

    // Collect (start_tick, duration_tick, pitch) across all tracks (take highest voice per beat)
    let mut notes: Vec<(u32, u32, u8)> = Vec::new();
    let mut pos = 8 + u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;

    while pos + 8 <= data.len() {
        if &data[pos..pos + 4] != b"MTrk" {
            break;
        }
        let trk_len = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        let trk_end = (pos + 8 + trk_len).min(data.len());
        let mut p = pos + 8;
        let mut tick = 0u32;
        let mut running_status = 0u8;
        let mut active: [Option<u32>; 128] = [None; 128];

        while p < trk_end {
            let Some((delta, next_p)) = read_vlq(data, p, trk_end) else { break };
            tick = tick.saturating_add(delta);
            p = next_p;
            if p >= trk_end {
                break;
            }
            let status = if data[p] & 0x80 != 0 {
                let s = data[p];
                p += 1;
                if s < 0xF0 {
                    running_status = s;
                }
                s
            } else {
                running_status
            };

            match status & 0xF0 {
                0x90 if p + 2 <= trk_end => {
                    let note = data[p] & 0x7F;
                    let vel = data[p + 1];
                    p += 2;
                    if status & 0x0F == 9 {
                        continue; // skip GM percussion channel 10
                    }
                    if vel > 0 {
                        active[note as usize] = Some(tick);
                    } else if let Some(st) = active[note as usize].take() {
                        notes.push((st, tick.saturating_sub(st).max(1), note));
                    }
                }
                0x80 if p + 2 <= trk_end => {
                    let note = data[p] & 0x7F;
                    p += 2;
                    if let Some(st) = active[note as usize].take() {
                        notes.push((st, tick.saturating_sub(st).max(1), note));
                    }
                }
                0xA0 | 0xB0 | 0xE0 => p = (p + 2).min(trk_end),
                0xC0 | 0xD0 => p = (p + 1).min(trk_end),
                0xF0 => {
                    if status == 0xFF && p < trk_end {
                        p += 1; // meta type
                        if let Some((mlen, np)) = read_vlq(data, p, trk_end) {
                            p = (np + mlen as usize).min(trk_end);
                        } else {
                            break;
                        }
                    } else if let Some((slen, np)) = read_vlq(data, p, trk_end) {
                        p = (np + slen as usize).min(trk_end);
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        pos = trk_end;
    }

    if notes.is_empty() {
        return Err("No melodic notes found in MIDI file".into());
    }
    notes.sort_by_key(|&(st, _, n)| (st, std::cmp::Reverse(n)));
    let first_tick = notes[0].0;
    let max_tick = notes.iter().map(|&(st, d, _)| st + d).max().unwrap_or(division);
    let total_beats = (((max_tick - first_tick) + division / 2) / division).clamp(4, 48) as usize;

    // Sample the highest sounding note on each quarterbeat (skyline soprano extraction)
    let mut midi_seq: Vec<(i16, bool)> = Vec::with_capacity(total_beats);
    let mut last_pitch = 72i16;
    for b in 0..total_beats {
        let t = first_tick + (b as u32) * division + division / 8;
        let top = notes
            .iter()
            .filter(|&&(st, d, _)| st <= t && t < st + d)
            .map(|&(_, _, n)| n as i16)
            .max();
        let is_gap = top.is_none();
        if let Some(p) = top {
            last_pitch = p;
        }
        midi_seq.push((last_pitch, is_gap));
    }

    build_chorale_from_midi_beats(title, &midi_seq)
}

fn read_vlq(data: &[u8], mut p: usize, end: usize) -> Option<(u32, usize)> {
    let mut val = 0u32;
    for _ in 0..4 {
        if p >= end {
            return None;
        }
        let b = data[p];
        p += 1;
        val = (val << 7) | (b & 0x7F) as u32;
        if b & 0x80 == 0 {
            return Some((val, p));
        }
    }
    Some((val, p))
}

/// Decode any audio file (`.flac`, `.mp3`, `.wav`, `.ogg`, `.m4a`, `.opus`) via `ffmpeg`
/// and extract its melody using the YIN fundamental-frequency (f0) estimator.
fn import_audio_file(path: &Path, title: &str) -> Result<ChoraleInput, String> {
    let sr = 22050usize;
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "22050", "-t", "40", "-f", "s16le", "-"])
        .output()
        .map_err(|e| format!("failed to run ffmpeg (needed for audio import): {e}"))?;

    if !out.status.success() || out.stdout.len() < 4096 {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("ffmpeg could not decode audio: {}", stderr.trim()));
    }

    let samples: Vec<f32> = out
        .stdout
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect();

    // Run YIN f0 tracker across frames (window=1024, hop=512 -> ~43 frames/sec)
    let win = 1024usize;
    let hop = 512usize;
    let mut frame_pitches: Vec<Option<i16>> = Vec::new();
    let mut i = 0usize;
    while i + win <= samples.len() {
        let slice = &samples[i..i + win];
        let rms = (slice.iter().map(|&x| x * x).sum::<f32>() / win as f32).sqrt();
        if rms < 0.015 {
            frame_pitches.push(None);
        } else {
            let f0 = yin_pitch(slice, sr as f32);
            frame_pitches.push(f0.map(|hz| (69.0 + 12.0 * (hz / 440.0).log2()).round() as i16));
        }
        i += hop;
    }

    // Trim leading/trailing silence
    let first_voiced = frame_pitches.iter().position(|p| p.is_some());
    let last_voiced = frame_pitches.iter().rposition(|p| p.is_some());
    let (Some(start_f), Some(end_f)) = (first_voiced, last_voiced) else {
        return Err("No pitched melody detected in audio file".into());
    };
    let voiced = &frame_pitches[start_f..=end_f];

    // Quantize to ~0.55s beats (capped at 36 beats so harmonization stays crisp and musical)
    let frames_per_beat = ((0.55 * sr as f32) / hop as f32).round() as usize;
    let num_beats = ((voiced.len() + frames_per_beat - 1) / frames_per_beat).clamp(4, 36);
    let step = (voiced.len() as f32 / num_beats as f32).max(1.0);

    let mut seq: Vec<(i16, bool)> = Vec::with_capacity(num_beats);
    let mut last_midi = 72i16;
    for b in 0..num_beats {
        let a = (b as f32 * step) as usize;
        let z = (((b + 1) as f32 * step) as usize).min(voiced.len());
        let mut hist: Vec<i16> = voiced[a..z].iter().flatten().copied().collect();
        if hist.is_empty() {
            seq.push((last_midi, true));
        } else {
            hist.sort_unstable();
            let median = hist[hist.len() / 2];
            last_midi = median;
            seq.push((median, false));
        }
    }

    build_chorale_from_midi_beats(title, &seq)
}

/// Compact YIN fundamental frequency estimator (de Cheveigné & Kawahara, 2002) for 110–1100 Hz.
fn yin_pitch(frame: &[f32], sr: f32) -> Option<f32> {
    let half = frame.len() / 2;
    let tau_min = (sr / 1100.0) as usize;
    let tau_max = ((sr / 110.0) as usize).min(half - 1);
    if tau_min >= tau_max {
        return None;
    }

    let mut diff = vec![0.0f32; tau_max + 1];
    for tau in 1..=tau_max {
        let mut s = 0.0f32;
        for j in 0..half {
            let d = frame[j] - frame[j + tau];
            s += d * d;
        }
        diff[tau] = s;
    }

    let mut cmnd = vec![1.0f32; tau_max + 1];
    let mut running = 0.0f32;
    for tau in 1..=tau_max {
        running += diff[tau];
        cmnd[tau] = if running > 1e-9 { diff[tau] * tau as f32 / running } else { 1.0 };
    }

    // Find first local minimum below threshold 0.18 (or global minimum if < 0.35)
    let mut best_tau = None;
    for tau in tau_min..tau_max {
        if cmnd[tau] < 0.18 && cmnd[tau] <= cmnd[tau - 1] && cmnd[tau] <= cmnd[tau + 1] {
            best_tau = Some(tau);
            break;
        }
    }
    let tau = best_tau.or_else(|| {
        (tau_min..tau_max)
            .min_by(|&a, &b| cmnd[a].total_cmp(&cmnd[b]))
            .filter(|&t| cmnd[t] < 0.35)
    })?;

    // Parabolic interpolation around tau
    let t_f = if tau > 1 && tau < tau_max {
        let denom = 2.0 * (2.0 * cmnd[tau] - cmnd[tau - 1] - cmnd[tau + 1]);
        if denom.abs() > 1e-6 {
            tau as f32 + (cmnd[tau - 1] - cmnd[tau + 1]) / denom
        } else {
            tau as f32
        }
    } else {
        tau as f32
    };
    Some(sr / t_f)
}

/// Detect key (Krumhansl-Schmuckler), fold octave into Soprano range (C4..G5),
/// snap extreme outliers to scale, mark phrase fermatas, and return a `ChoraleInput`.
fn build_chorale_from_midi_beats(title: &str, raw: &[(i16, bool)]) -> Result<ChoraleInput, String> {
    if raw.len() < 2 {
        return Err("Extracted melody has fewer than 2 beats".into());
    }

    // Krumhansl-Schmuckler tonal profiles
    const MAJ_P: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MIN_P: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

    let mut hist = [0.0f32; 12];
    for &(m, _) in raw {
        hist[m.rem_euclid(12) as usize] += 1.0;
    }
    let last_pc = raw.last().unwrap().0.rem_euclid(12) as usize;

    let mut best_key = Key::C_MAJOR;
    let mut best_corr = f32::NEG_INFINITY;
    for pc in 0..12u8 {
        for (mode, prof) in [(Mode::Major, &MAJ_P), (Mode::Minor, &MIN_P)] {
            let mut score = 0.0f32;
            for k in 0..12 {
                score += hist[(pc as usize + k) % 12] * prof[k];
            }
            if pc as usize == last_pc {
                score *= 1.12; // strong cadence-on-tonic prior
            }
            if score > best_corr {
                best_corr = score;
                best_key = Key::from_pc_mode(pc, mode);
            }
        }
    }

    // Fold octave so median sits cleanly around A4..D5 (MIDI 69..74)
    let mut sorted: Vec<i16> = raw.iter().map(|&(m, _)| m).collect();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    let oct_shift = ((71 - median) as f32 / 12.0).round() as i16 * 12;

    let flats = best_key.prefers_flats();
    let tonic_pc = best_key.tonic_pc() as i16;
    // Scale intervals for snapping noisy audio/MIDI pitches onto the detected key (with harmonic 7th in minor)
    let allowed_rel: &[i16] = match best_key.mode {
        Mode::Major => &[0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => &[0, 2, 3, 5, 7, 8, 10, 11],
    };

    let mut beats: Vec<SopranoBeat> = raw
        .iter()
        .enumerate()
        .map(|(idx, &(m, _is_gap))| {
            let mut adj = m + oct_shift;
            while adj < 64 {
                adj += 12;
            }
            while adj > 79 {
                adj -= 12;
            }
            // Quantize out-of-scale pitch jitter (common in vocal/audio tracking) to nearest scale degree
            let rel = (adj - tonic_pc).rem_euclid(12);
            if !allowed_rel.contains(&rel) {
                let best_off = allowed_rel
                    .iter()
                    .min_by_key(|&&r| {
                        let d = (r - rel).abs();
                        d.min(12 - d)
                    })
                    .copied()
                    .unwrap_or(0);
                let mut delta = best_off - rel;
                if delta > 6 {
                    delta -= 12;
                } else if delta < -6 {
                    delta += 12;
                }
                adj += delta;
            }
            let fermata = idx + 1 == raw.len() || (idx >= 7 && idx + 3 < raw.len() && (idx + 1) % 8 == 0);
            SopranoBeat {
                strong: Pitch::from_midi(adj, flats),
                weak: None,
                tied_from_prev: false,
                fermata,
                state_hint: SopranoStateHint::Normal,
            }
        })
        .collect();

    // Ensure penultimate & final beats fit a clean root-position V -> I triad cadence in the detected key
    if beats.len() >= 2 {
        let last_idx = beats.len() - 1;
        let last_rel = (beats[last_idx].strong.midi() - tonic_pc).rem_euclid(12);
        let third = if best_key.mode == Mode::Minor { 3 } else { 4 };
        if last_rel != 0 && last_rel != third && last_rel != 7 {
            let mut snap = beats[last_idx].strong.midi() - last_rel;
            if snap < 64 {
                snap += 12;
            }
            beats[last_idx].strong = Pitch::from_midi(snap, flats);
        }
        beats[last_idx].fermata = true;

        let last_rel = (beats[last_idx].strong.midi() - tonic_pc).rem_euclid(12);
        // Penultimate beat must belong to V triad (degrees 2, 5, or 7 -> semitones 2, 7, 11)
        let pen_idx = last_idx - 1;
        let pen_rel = (beats[pen_idx].strong.midi() - tonic_pc).rem_euclid(12);
        if !matches!(pen_rel, 2 | 7 | 11) {
            let target_rel = if last_rel == 0 { 2 } else { 7 };
            let mut snap = beats[last_idx].strong.midi() - last_rel + target_rel;
            while snap < 64 {
                snap += 12;
            }
            while snap > 79 {
                snap -= 12;
            }
            beats[pen_idx].strong = Pitch::from_midi(snap, flats);
        }
    }

    let tonic_pitch = Pitch::from_midi(60 + tonic_pc, flats);
    Ok(ChoraleInput {
        title: format!("{title} ({})", best_key.label()),
        choral_no: 0,
        anacrusis: false,
        tonic_pitch,
        key: best_key,
        fund_prog: FundamentalProgression::Fifth,
        beats,
    })
}
