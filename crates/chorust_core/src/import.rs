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

/// Pure-Rust Standard MIDI File (SMF Format 0/1) lead-melody extractor preserving eighth-note rhythms.
pub fn import_midi_bytes(data: &[u8], title: &str) -> Result<ChoraleInput, String> {
    if data.len() < 14 || &data[0..4] != b"MThd" {
        return Err("Not a valid Standard MIDI file (missing MThd)".into());
    }
    let division = u16::from_be_bytes([data[12], data[13]]) as u32;
    if division == 0 || (division & 0x8000) != 0 {
        return Err("Unsupported SMPTE MIDI timing".into());
    }

    // Parse each track separately + extract native MIDI tempo (FF 51 03)
    let mut track_notes: Vec<Vec<(u32, u32, u8)>> = Vec::new();
    let mut detected_bpm: u32 = 100;
    let mut got_tempo = false;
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
        let mut notes: Vec<(u32, u32, u8)> = Vec::new();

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
                        let meta_type = data[p];
                        p += 1;
                        if let Some((mlen, np)) = read_vlq(data, p, trk_end) {
                            if meta_type == 0x51 && mlen == 3 && !got_tempo && np + 3 <= trk_end {
                                let us = ((data[np] as u32) << 16)
                                    | ((data[np + 1] as u32) << 8)
                                    | (data[np + 2] as u32);
                                if us > 0 {
                                    detected_bpm = (60_000_000 / us).clamp(40, 180);
                                    got_tempo = true;
                                }
                            }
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
        if !notes.is_empty() {
            track_notes.push(notes);
        }
        pos = trk_end;
    }

    if track_notes.is_empty() {
        return Err("No melodic notes found in MIDI file".into());
    }

    // Build full-song pitch-class histogram across ALL non-drum tracks for accurate key detection
    // (so e.g. Fallen Down's D-major accompaniment overrides an F#-C# soprano ostinato!).
    let mut all_tracks_hist = [0.0f32; 12];
    for t in &track_notes {
        for &(_, _, n) in t {
            all_tracks_hist[(n % 12) as usize] += 1.0;
        }
    }

    // Score each track to select the true lead melody: reward pitch variety (filters out single-note
    // percussion/click tracks), soprano/melody register (C4..D6), and monophonic clarity.
    let best_track = track_notes
        .iter()
        .max_by_key(|t| {
            let mut uniq: Vec<u8> = t.iter().map(|&(_, _, n)| n).collect();
            uniq.sort_unstable();
            uniq.dedup();
            let avg_pitch = t.iter().map(|&(_, _, n)| n as i64).sum::<i64>() / (t.len() as i64);
            let in_melody_reg: i64 = if (60..=86).contains(&avg_pitch) { 300 } else if avg_pitch >= 55 { 120 } else { -200 };
            let enough_notes: i64 = if t.len() >= 24 { 180 } else { t.len() as i64 * 6 };
            let variety: i64 = (uniq.len().min(20) as i64) * 35;
            in_melody_reg + enough_notes + variety + avg_pitch
        })
        .unwrap();

    let mut notes = best_track.clone();
    notes.sort_by_key(|&(st, _, n)| (st, std::cmp::Reverse(n)));
    let first_tick = notes[0].0;
    let max_tick = notes.iter().map(|&(st, d, _)| st + d).max().unwrap_or(division);
    // Support full-length songs up to 512 quarterbeats (1024 eighth notes)!
    let total_beats = (((max_tick - first_tick) + division / 2) / division).clamp(4, 512) as usize;
    let half_div = (division / 2).max(1);

    // Detect if the chosen track is a two-hand/polyphonic piano track (many simultaneous notes
    // separated by >= 12 semitones). If so, estimate the upper-melody register floor so left-hand
    // bass accompaniment never hijacks the soprano line during right-hand holds or rests.
    let mut upper_samples: Vec<u8> = Vec::new();
    for (idx, &(st, d, n)) in notes.iter().enumerate() {
        for &(st2, d2, n2) in notes.iter().skip(idx + 1).take(16) {
            if st2 >= st + d {
                break;
            }
            if n.abs_diff(n2) >= 12 && st2 < st + d && st < st2 + d2 {
                upper_samples.push(n.max(n2));
            }
        }
    }
    let poly_upper_floor: Option<i16> = if upper_samples.len() >= 12 {
        upper_samples.sort_unstable();
        let p10 = upper_samples[upper_samples.len() / 10] as i16;
        Some(p10 - 5)
    } else {
        None
    };

    // Sample BOTH strong (.00) and weak (.50) eighth-note slots, always keeping the highest
    // sounding voice (so held right-hand melody notes beat re-struck left-hand bass notes!).
    let mut pairs: Vec<(i16, Option<i16>, bool)> = Vec::with_capacity(total_beats);
    let mut last_pitch = notes
        .iter()
        .find(|&&(_, _, n)| poly_upper_floor.map_or(true, |fl| (n as i16) >= fl))
        .map_or(notes[0].2 as i16, |&(_, _, n)| n as i16);

    for b in 0..total_beats {
        let t0 = first_tick + (b as u32) * division;
        let t1 = t0 + half_div;

        let strong_attack = notes
            .iter()
            .filter(|&&(st, _, _)| st >= t0.saturating_sub(half_div / 4) && st < t0 + half_div / 2)
            .map(|&(_, _, n)| n as i16)
            .max();
        let strong_hold = notes
            .iter()
            .filter(|&&(st, d, _)| st <= t0 + half_div / 8 && t0 + half_div / 8 < st + d)
            .map(|&(_, _, n)| n as i16)
            .max();

        // Top sounding voice at t0: a held higher melody note takes priority over a lower bass strike.
        let top_strong = match (strong_attack, strong_hold) {
            (Some(a), Some(h)) if h > a => Some((h, h == last_pitch && b > 0)),
            (Some(a), _) => Some((a, false)),
            (None, Some(h)) => Some((h, h == last_pitch && b > 0)),
            (None, None) => None,
        };
        let (strong, tied) = match top_strong {
            Some((p, is_tie)) if poly_upper_floor.map_or(true, |fl| p >= fl) => {
                last_pitch = p;
                (p, is_tie)
            }
            _ => (last_pitch, true),
        };

        // Weak eighth: only accept off-beat attack if it is >= any higher held note at t1
        // and above the polyphonic accompaniment floor.
        let weak_attack = notes
            .iter()
            .filter(|&&(st, _, _)| st >= t1.saturating_sub(half_div / 4) && st < t1 + half_div / 2)
            .map(|&(_, _, n)| n as i16)
            .max();
        let weak_hold = notes
            .iter()
            .filter(|&&(st, d, _)| st <= t1 + half_div / 8 && t1 + half_div / 8 < st + d)
            .map(|&(_, _, n)| n as i16)
            .max();
        let weak = weak_attack.filter(|&wp| {
            wp != strong
                && weak_hold.map_or(true, |h| wp >= h)
                && poly_upper_floor.map_or(true, |fl| wp >= fl)
        });
        if let Some(wp) = weak {
            last_pitch = wp;
        }
        pairs.push((strong, weak, tied));
    }

    build_chorale_from_midi_pairs(title, &pairs, Some(&all_tracks_hist), false, detected_bpm)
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
        .args(["-ac", "1", "-ar", "22050", "-t", "240", "-f", "s16le", "-"])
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

    // Quantize to ~0.55s beats across full song (up to 384 quarterbeats)
    let frames_per_beat = ((0.55 * sr as f32) / hop as f32).round() as usize;
    let num_beats = ((voiced.len() + frames_per_beat - 1) / frames_per_beat).clamp(4, 384);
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

    let pairs: Vec<(i16, Option<i16>, bool)> = seq.into_iter().map(|(m, gap)| (m, None, gap)).collect();
    build_chorale_from_midi_pairs(title, &pairs, None, true, 96)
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

/// Detect key (Krumhansl-Schmuckler), fold octave only if outside Soprano range (C4..A5),
/// preserve exact MIDI pitches + eighth notes (snap noisy audio only when `snap_audio` is true).
fn build_chorale_from_midi_pairs(
    title: &str,
    raw: &[(i16, Option<i16>, bool)],
    full_hist: Option<&[f32; 12]>,
    snap_audio: bool,
    bpm: u32,
) -> Result<ChoraleInput, String> {
    if raw.len() < 2 {
        return Err("Extracted melody has fewer than 2 beats".into());
    }

    const MAJ_P: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MIN_P: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

    let mut hist = [0.0f32; 12];
    if let Some(fh) = full_hist {
        hist = *fh;
    } else {
        for &(m, w, _) in raw {
            hist[m.rem_euclid(12) as usize] += 1.0;
            if let Some(wm) = w {
                hist[wm.rem_euclid(12) as usize] += 0.6;
            }
        }
    }
    let last_pc = raw.last().unwrap().0.rem_euclid(12) as usize;

    // Rank all 24 keys by Krumhansl-Schmuckler correlation + diatonic note coverage (so D major beats f# minor
    // on melodies like Fallen Down where G5 is diatonic IV in D major and D#5 is V/ii!)
    let mut best_key = Key::C_MAJOR;
    let mut best_score = f32::NEG_INFINITY;
    for pc in 0..12u8 {
        for (mode, prof) in [(Mode::Major, &MAJ_P), (Mode::Minor, &MIN_P)] {
            let scale: &[u8] = match mode {
                Mode::Major => &[0, 2, 4, 5, 7, 9, 11],
                Mode::Minor => &[0, 2, 3, 5, 7, 8, 10, 11],
            };
            let mut corr = 0.0f32;
            let mut diatonic_hits = 0.0f32;
            let mut total_hits = 0.0f32;
            for k in 0..12 {
                let c = hist[(pc as usize + k) % 12];
                corr += c * prof[k];
                total_hits += c;
                if scale.contains(&(k as u8)) {
                    diatonic_hits += c;
                }
            }
            let coverage = if total_hits > 0.0 { diatonic_hits / total_hits } else { 0.0 };
            let mut score = corr * (0.5 + coverage);
            if pc as usize == last_pc {
                score *= 1.08;
            }
            if score > best_score {
                best_score = score;
                best_key = Key::from_pc_mode(pc, mode);
            }
        }
    }

    // Pick the uniform octave shift (-24..+24) that keeps the MAXIMUM number of melody notes
    // naturally inside Soprano range C4..A5 (60..81) — breaking ties by centering the median
    // near B4 (71) — so a single outlier high/low note late in a long song never shifts the
    // whole melody into the wrong octave and causes octave-wrapping zig-zags!
    let mut all_pitches: Vec<i16> = Vec::with_capacity(raw.len() * 2);
    for &(m, w, _) in raw {
        all_pitches.push(m);
        if let Some(wm) = w {
            all_pitches.push(wm);
        }
    }
    all_pitches.sort_unstable();
    let median_m = all_pitches[all_pitches.len() / 2];
    let oct_shift = [-36i16, -24, -12, 0, 12, 24, 36]
        .into_iter()
        .max_by_key(|&sh| {
            let in_range = all_pitches
                .iter()
                .filter(|&&p| (60..=81).contains(&(p + sh)))
                .count() as i32;
            let sweet_dist = (median_m + sh - 71).abs() as i32;
            (in_range, -sweet_dist)
        })
        .unwrap_or(0);

    let flats = best_key.prefers_flats();
    let tonic_pc = best_key.tonic_pc() as i16;
    let allowed_rel: &[i16] = match best_key.mode {
        Mode::Major => &[0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => &[0, 2, 3, 5, 7, 8, 10, 11],
    };

    // Hysteresis octave tracking: keep a running octave offset (`cur_oct`, multiple of 12) so
    // melodies stay inside Soprano range C4..A5 (60..81) WITHOUT single-note wrap cliffs
    // (e.g. A4 -> C5 -> B4 never tears into A4 -> C4 -> B4 at the C4/A5 boundary!).
    let mut cur_oct = oct_shift;
    let track_pitch = |m: i16, cur_oct: &mut i16| -> i16 {
        while m + *cur_oct < 60 {
            *cur_oct += 12;
        }
        while m + *cur_oct > 81 {
            *cur_oct -= 12;
        }
        let mut adj = m + *cur_oct;
        if snap_audio {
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
        }
        adj
    };

    let mut beats: Vec<SopranoBeat> = Vec::with_capacity(raw.len());
    for (idx, &(m, weak_m, tied)) in raw.iter().enumerate() {
        let prev_oct = cur_oct;
        let strong_m = track_pitch(m, &mut cur_oct);
        let weak_p = weak_m.map(|wm| Pitch::from_midi(track_pitch(wm, &mut cur_oct), flats));
        let oct_changed = idx > 0 && cur_oct != prev_oct;
        let fermata = idx + 1 == raw.len()
            || (snap_audio && idx >= 7 && idx + 3 < raw.len() && (idx + 1) % 8 == 0);
        beats.push(SopranoBeat {
            strong: Pitch::from_midi(strong_m, flats),
            weak: weak_p,
            tied_from_prev: tied && !oct_changed,
            fermata,
            state_hint: SopranoStateHint::Normal,
        });
    }

    // Only snap final cadence for noisy audio; keep clean MIDI notes completely faithful!
    if snap_audio && beats.len() >= 2 {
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
        let last_rel = (beats[last_idx].strong.midi() - tonic_pc).rem_euclid(12);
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
    if let Some(last) = beats.last_mut() {
        last.fermata = true;
    }

    let tonic_pitch = Pitch::from_midi(60 + tonic_pc, flats);
    Ok(ChoraleInput {
        title: format!("{title} ({})", best_key.label()),
        choral_no: 0,
        anacrusis: false,
        tonic_pitch,
        key: best_key,
        fund_prog: FundamentalProgression::Fifth,
        bpm,
        beats,
    })
}
