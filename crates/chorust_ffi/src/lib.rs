use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

use chorust_core::{
    builtin_presets, encode_wav, export_midi, export_musicxml, harmonize, import_any_file,
    parse_choral_solfege, synthesize_pcm, Accidental, ChoralConfig, ChoraleInput,
    FundamentalProgression, HarmonizedChorale, InstrumentTimbre, Key, Mode, Pitch, SkeletonConfig,
    SopranoBeat, SopranoStateHint,
};

pub struct ChorustEngine {
    input: ChoraleInput,
    harmonized: Option<HarmonizedChorale>,
    presets: Vec<ChoraleInput>,
}

#[repr(C)]
pub struct ChorustAudioBuffer {
    pub samples: *mut i16,
    pub sample_count: usize,
    pub slice_starts: *mut u32,
    pub slice_start_count: usize,
}

#[repr(C)]
pub struct ChorustBytes {
    pub data: *mut u8,
    pub len: usize,
}

fn to_c_string(s: &str) -> *mut c_char {
    CString::new(s.replace('\0', " "))
        .unwrap_or_else(|_| CString::new("").unwrap())
        .into_raw()
}

fn write_err(out_err: *mut *mut c_char, msg: &str) {
    if !out_err.is_null() {
        unsafe {
            *out_err = to_c_string(msg);
        }
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[no_mangle]
pub extern "C" fn chorust_engine_new() -> *mut ChorustEngine {
    let presets = builtin_presets();
    let input = presets
        .first()
        .cloned()
        .expect("at least one builtin preset");
    let harmonized = harmonize(&input, &ChoralConfig::default()).ok();
    Box::into_raw(Box::new(ChorustEngine {
        input,
        harmonized,
        presets,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn chorust_engine_free(engine: *mut ChorustEngine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

#[no_mangle]
pub extern "C" fn chorust_presets_json() -> *mut c_char {
    let presets = builtin_presets();
    let mut s = String::from("[");
    for (i, p) in presets.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"index\":{},\"title\":{},\"key\":{},\"choralNo\":{},\"beats\":{}}}",
            i,
            json_escape(&p.title),
            json_escape(&p.key.label()),
            p.choral_no,
            p.beats.len()
        ));
    }
    s.push(']');
    to_c_string(&s)
}

#[no_mangle]
pub unsafe extern "C" fn chorust_load_preset(
    engine: *mut ChorustEngine,
    preset_index: usize,
) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    if let Some(p) = eng.presets.get(preset_index) {
        eng.input = p.clone();
        eng.harmonized = None;
        0
    } else {
        -1
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_import_file(
    engine: *mut ChorustEngine,
    file_path: *const c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    if engine.is_null() || file_path.is_null() {
        write_err(out_err, "null pointer passed to chorust_import_file");
        return -1;
    }
    let path_str = match CStr::from_ptr(file_path).to_str() {
        Ok(s) => s,
        Err(e) => {
            write_err(out_err, &format!("invalid UTF-8 path: {e}"));
            return -1;
        }
    };
    match import_any_file(Path::new(path_str)) {
        Ok(parsed) => {
            let eng = &mut *engine;
            eng.input = parsed;
            eng.harmonized = None;
            0
        }
        Err(e) => {
            write_err(out_err, &e);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_set_key(
    engine: *mut ChorustEngine,
    tonic_pc: i32,
    is_minor: i32,
) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    let mode = if is_minor != 0 { Mode::Minor } else { Mode::Major };
    let new_key = Key::from_pc_mode(tonic_pc.rem_euclid(12) as u8, mode);
    let flats = new_key.prefers_flats();
    // Reinterpret the melody in the chosen key without shifting its pitches
    // (so e.g. switching Fallen Down from f# minor to D major keeps the exact notes!).
    for b in &mut eng.input.beats {
        b.strong = Pitch::from_midi(b.strong.midi(), flats);
        b.weak = b.weak.map(|w| Pitch::from_midi(w.midi(), flats));
    }
    eng.input.key = new_key;
    eng.input.tonic_pitch = Pitch::from_midi(60 + new_key.tonic_pc() as i16, flats);
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_load_solfege(
    engine: *mut ChorustEngine,
    solfege_text: *const c_char,
    out_err: *mut *mut c_char,
) -> i32 {
    if engine.is_null() || solfege_text.is_null() {
        write_err(out_err, "null pointer passed to chorust_load_solfege");
        return -1;
    }
    let text = match CStr::from_ptr(solfege_text).to_str() {
        Ok(t) => t,
        Err(e) => {
            write_err(out_err, &format!("invalid UTF-8: {e}"));
            return -1;
        }
    };
    match parse_choral_solfege(text) {
        Ok(parsed) => {
            let eng = &mut *engine;
            eng.input = parsed;
            eng.harmonized = None;
            0
        }
        Err(e) => {
            write_err(out_err, &e);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_export_solfege(engine: *const ChorustEngine) -> *mut c_char {
    if engine.is_null() {
        return to_c_string("");
    }
    let eng = &*engine;
    to_c_string(&eng.input.to_choral_solfege())
}

#[no_mangle]
pub unsafe extern "C" fn chorust_set_beat(
    engine: *mut ChorustEngine,
    beat_index: usize,
    midi_pitch: i32,
    fermata: i32,
) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    let pitch = Pitch::from_midi(midi_pitch.clamp(60, 81) as i16, false);
    if beat_index < eng.input.beats.len() {
        eng.input.beats[beat_index].strong = pitch;
        eng.input.beats[beat_index].weak = None;
        eng.input.beats[beat_index].tied_from_prev = false;
        if fermata >= 0 {
            eng.input.beats[beat_index].fermata = fermata != 0;
        }
        if let Some(last) = eng.input.beats.last_mut() {
            last.fermata = true;
        }
        0
    } else {
        -1
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_append_beat(
    engine: *mut ChorustEngine,
    midi_pitch: i32,
    fermata: i32,
) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    if let Some(prev_last) = eng.input.beats.last_mut() {
        // Keep user's explicit earlier fermatas only if not auto-last? Keep simple:
        let _ = prev_last;
    }
    let pitch = Pitch::from_midi(midi_pitch.clamp(60, 81) as i16, false);
    eng.input.beats.push(SopranoBeat {
        strong: pitch,
        weak: None,
        tied_from_prev: false,
        fermata: fermata != 0,
        state_hint: SopranoStateHint::Normal,
    });
    if let Some(last) = eng.input.beats.last_mut() {
        last.fermata = true;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_remove_last_beat(engine: *mut ChorustEngine) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    if eng.input.beats.len() <= 2 {
        return -1;
    }
    eng.input.beats.pop();
    if let Some(last) = eng.input.beats.last_mut() {
        last.fermata = true;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_set_mode(engine: *mut ChorustEngine, is_minor: i32) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    if is_minor != 0 {
        eng.input.key = Key::A_MINOR;
        eng.input.tonic_pitch = Pitch::new(4, 5, Accidental::Natural);
    } else {
        eng.input.key = Key::C_MAJOR;
        eng.input.tonic_pitch = Pitch::new(5, 0, Accidental::Natural);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_set_anacrusis(engine: *mut ChorustEngine, anacrusis: i32) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    eng.input.anacrusis = anacrusis != 0;
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_set_fundprog(engine: *mut ChorustEngine, fundprog: i32) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    eng.input.fund_prog = match fundprog {
        0 => FundamentalProgression::Third,
        2 => FundamentalProgression::Octave,
        _ => FundamentalProgression::Fifth,
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_clear_melody(engine: *mut ChorustEngine, is_minor: i32) -> i32 {
    if engine.is_null() {
        return -1;
    }
    let eng = &mut *engine;
    let (key, tonic, notes): (Key, Pitch, &[i16]) = if is_minor != 0 {
        (
            Key::A_MINOR,
            Pitch::new(4, 5, Accidental::Natural),
            &[69, 71, 72, 74, 76, 74, 72, 71, 69],
        )
    } else {
        (
            Key::C_MAJOR,
            Pitch::new(5, 0, Accidental::Natural),
            &[72, 74, 76, 77, 79, 77, 76, 74, 72],
        )
    };
    let beats: Vec<SopranoBeat> = notes
        .iter()
        .enumerate()
        .map(|(i, &m)| SopranoBeat {
            strong: Pitch::from_midi(m, false),
            weak: None,
            tied_from_prev: false,
            fermata: i + 1 == notes.len() || i == 4,
            state_hint: SopranoStateHint::Normal,
        })
        .collect();
    eng.input = ChoraleInput {
        title: "Custom Chorale".to_string(),
        choral_no: 0,
        anacrusis: false,
        tonic_pitch: tonic,
        key,
        fund_prog: FundamentalProgression::Fifth,
        bpm: 82,
        beats,
    };
    eng.harmonized = None;
    0
}

#[no_mangle]
pub unsafe extern "C" fn chorust_harmonize(
    engine: *mut ChorustEngine,
    enable_fill_in: i32,
    allow_modulations: i32,
    allow_sevenths: i32,
    allow_picardy: i32,
    solution_index: usize,
    out_err: *mut *mut c_char,
) -> i32 {
    if engine.is_null() {
        write_err(out_err, "null engine pointer");
        return -1;
    }
    let eng = &mut *engine;
    let cfg = ChoralConfig {
        skeleton: SkeletonConfig {
            allow_modulations: allow_modulations != 0,
            allow_sevenths: allow_sevenths != 0,
            allow_picardy_third: allow_picardy != 0,
            solution_index,
            ..SkeletonConfig::default()
        },
        enable_fill_in: enable_fill_in != 0,
    };

    match harmonize(&eng.input, &cfg) {
        Ok(res) => {
            eng.harmonized = Some(res);
            0
        }
        Err(e) => {
            write_err(out_err, &e);
            -1
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_state_json(engine: *const ChorustEngine) -> *mut c_char {
    if engine.is_null() {
        return to_c_string("{}");
    }
    let eng = &*engine;
    let mut out = String::with_capacity(16384);
    out.push('{');
    out.push_str(&format!("\"title\":{},", json_escape(&eng.input.title)));
    out.push_str(&format!("\"choralNo\":{},", eng.input.choral_no));
    out.push_str(&format!("\"key\":{},", json_escape(&eng.input.key.label())));
    out.push_str(&format!("\"tonicPc\":{},", eng.input.key.tonic_pc()));
    out.push_str(&format!(
        "\"isMinor\":{},",
        eng.input.key.mode == Mode::Minor
    ));
    out.push_str(&format!("\"anacrusis\":{},", eng.input.anacrusis));
    out.push_str(&format!("\"bpm\":{},", eng.input.bpm));
    out.push_str(&format!(
        "\"fundProg\":{},",
        json_escape(eng.input.fund_prog.as_str())
    ));
    out.push_str(&format!(
        "\"solfege\":{},",
        json_escape(&eng.input.to_choral_solfege())
    ));

    // Input beats
    out.push_str("\"inputBeats\":[");
    for (i, b) in eng.input.beats.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"index\":{},\"midi\":{},\"name\":{},\"fermata\":{},\"hasWeak\":{},\"weakMidi\":{}}}",
            i,
            b.strong.midi(),
            json_escape(&b.strong.name()),
            b.fermata,
            b.weak.is_some(),
            b.weak.map_or(-1, |w| w.midi() as i32)
        ));
    }
    out.push(']');

    if let Some(ref h) = eng.harmonized {
        out.push_str(",\"harmonized\":true");
        out.push_str(&format!(",\"elapsedMs\":{:.2}", h.elapsed_ms));

        // Stats
        out.push_str(&format!(
            ",\"stats\":{{\"nodesExplored\":{},\"backtracks\":{},\"candidatesGenerated\":{},\"usedRelaxedPass\":{},\"passingNotes\":{},\"suspensions\":{},\"accentedPassing\":{},\"neighborNotes\":{},\"rejections\":[",
            h.skeleton_stats.nodes_explored,
            h.skeleton_stats.backtracks,
            h.skeleton_stats.candidates_generated,
            h.skeleton_stats.used_relaxed_pass,
            h.fill_in.passing_notes_added,
            h.fill_in.suspensions_added,
            h.fill_in.accented_passing_added,
            h.fill_in.neighbor_notes_added
        ));
        let mut rej: Vec<(&String, &usize)> = h.skeleton_stats.constraint_rejections.iter().collect();
        rej.sort_by(|a, b| b.1.cmp(a.1));
        for (i, (rule, count)) in rej.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"rule\":{},\"count\":{}}}",
                json_escape(rule),
                count
            ));
        }
        out.push_str("]}");

        // View 1: Chord Skeleton
        out.push_str(",\"skeleton\":[");
        for (i, ch) in h.skeleton.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"beat\":{},\"roman\":{},\"key\":{},\"fermata\":{},\"score\":{},\"pitches\":[{},{},{},{}],\"names\":[{},{},{},{}],\"heuristics\":[",
                ch.beat,
                json_escape(&ch.spec.roman_label()),
                json_escape(&ch.spec.key.label()),
                ch.is_fermata,
                ch.heuristic_score,
                ch.pitches[0].midi(),
                ch.pitches[1].midi(),
                ch.pitches[2].midi(),
                ch.pitches[3].midi(),
                json_escape(&ch.pitches[0].name()),
                json_escape(&ch.pitches[1].name()),
                json_escape(&ch.pitches[2].name()),
                json_escape(&ch.pitches[3].name())
            ));
            for (hi, hnote) in ch.applied_heuristics.iter().enumerate() {
                if hi > 0 {
                    out.push(',');
                }
                out.push_str(&json_escape(hnote));
            }
            out.push_str("]}");
        }
        out.push(']');

        // View 2 & 5: Time-Slices (eighth-note resolution)
        out.push_str(",\"slices\":[");
        for (i, sl) in h.fill_in.slices.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"idx\":{},\"beat\":{},\"strong\":{},\"fermata\":{},\"pitches\":[{},{},{},{}],\"names\":[{},{},{},{}],\"struck\":[{},{},{},{}],\"ornaments\":[{},{},{},{}],\"states\":[{},{},{},{}]}}",
                sl.slice_index,
                sl.beat_index,
                sl.is_strong_eighth,
                sl.is_fermata,
                sl.pitches[0].midi(),
                sl.pitches[1].midi(),
                sl.pitches[2].midi(),
                sl.pitches[3].midi(),
                json_escape(&sl.pitches[0].name()),
                json_escape(&sl.pitches[1].name()),
                json_escape(&sl.pitches[2].name()),
                json_escape(&sl.pitches[3].name()),
                sl.struck[0],
                sl.struck[1],
                sl.struck[2],
                sl.struck[3],
                json_escape(sl.ornaments[0].as_str()),
                json_escape(sl.ornaments[1].as_str()),
                json_escape(sl.ornaments[2].as_str()),
                json_escape(sl.ornaments[3].as_str()),
                json_escape(sl.states[0].as_str()),
                json_escape(sl.states[1].as_str()),
                json_escape(sl.states[2].as_str()),
                json_escape(sl.states[3].as_str())
            ));
        }
        out.push(']');

        // Views 3 & 4 Audit Notes
        out.push_str(",\"audit\":[");
        for (i, a) in h.fill_in.audit_notes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&json_escape(a));
        }
        out.push(']');

        // View 6: Schenkerian Analysis
        out.push_str(",\"schenker\":{");
        out.push_str(&format!(
            "\"fundProg\":{},\"summary\":[",
            json_escape(&h.schenker.fundamental_progression)
        ));
        for (i, line) in h.schenker.summary.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&json_escape(line));
        }
        out.push_str("],\"descantSlurs\":[");
        for (i, sl) in h.schenker.descant_slurs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"kind\":{},\"fromBeat\":{},\"toBeat\":{},\"fromMidi\":{},\"toMidi\":{},\"level\":{},\"label\":{}}}",
                json_escape(sl.kind.symbol()),
                sl.from_beat,
                sl.to_beat,
                sl.from_pitch.midi(),
                sl.to_pitch.midi(),
                sl.level,
                json_escape(&sl.label)
            ));
        }
        out.push_str("],\"bassSlurs\":[");
        for (i, sl) in h.schenker.bass_slurs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"kind\":{},\"fromBeat\":{},\"toBeat\":{},\"fromMidi\":{},\"toMidi\":{},\"level\":{},\"label\":{}}}",
                json_escape(sl.kind.symbol()),
                sl.from_beat,
                sl.to_beat,
                sl.from_pitch.midi(),
                sl.to_pitch.midi(),
                sl.level,
                json_escape(&sl.label)
            ));
        }
        out.push_str("]}");
    } else {
        out.push_str(",\"harmonized\":false");
    }

    out.push('}');
    to_c_string(&out)
}

#[no_mangle]
pub unsafe extern "C" fn chorust_synthesize_pcm(
    engine: *const ChorustEngine,
    bpm: u32,
    sample_rate: u32,
    timbre: u8,
    voice_mask: u8,
) -> ChorustAudioBuffer {
    if engine.is_null() {
        return ChorustAudioBuffer {
            samples: ptr::null_mut(),
            sample_count: 0,
            slice_starts: ptr::null_mut(),
            slice_start_count: 0,
        };
    }
    let eng = &*engine;
    let Some(ref h) = eng.harmonized else {
        return ChorustAudioBuffer {
            samples: ptr::null_mut(),
            sample_count: 0,
            slice_starts: ptr::null_mut(),
            slice_start_count: 0,
        };
    };

    let enabled = [
        (voice_mask & 1) != 0,
        (voice_mask & 2) != 0,
        (voice_mask & 4) != 0,
        (voice_mask & 8) != 0,
    ];
    let (mut pcm, starts_usize) =
        synthesize_pcm(h, bpm, sample_rate, InstrumentTimbre::from_u8(timbre), enabled);
    let mut starts: Vec<u32> = starts_usize.into_iter().map(|x| x as u32).collect();

    pcm.shrink_to_fit();
    starts.shrink_to_fit();

    let buf = ChorustAudioBuffer {
        samples: pcm.as_mut_ptr(),
        sample_count: pcm.len(),
        slice_starts: starts.as_mut_ptr(),
        slice_start_count: starts.len(),
    };
    std::mem::forget(pcm);
    std::mem::forget(starts);
    buf
}

#[no_mangle]
pub unsafe extern "C" fn chorust_audio_free(buf: ChorustAudioBuffer) {
    if !buf.samples.is_null() {
        drop(Vec::from_raw_parts(
            buf.samples,
            buf.sample_count,
            buf.sample_count,
        ));
    }
    if !buf.slice_starts.is_null() {
        drop(Vec::from_raw_parts(
            buf.slice_starts,
            buf.slice_start_count,
            buf.slice_start_count,
        ));
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_export_midi(
    engine: *const ChorustEngine,
    bpm: u32,
) -> ChorustBytes {
    if engine.is_null() {
        return ChorustBytes {
            data: ptr::null_mut(),
            len: 0,
        };
    }
    let eng = &*engine;
    let Some(ref h) = eng.harmonized else {
        return ChorustBytes {
            data: ptr::null_mut(),
            len: 0,
        };
    };
    let mut bytes = export_midi(h, bpm);
    bytes.shrink_to_fit();
    let res = ChorustBytes {
        data: bytes.as_mut_ptr(),
        len: bytes.len(),
    };
    std::mem::forget(bytes);
    res
}

#[no_mangle]
pub unsafe extern "C" fn chorust_export_musicxml(engine: *const ChorustEngine) -> *mut c_char {
    if engine.is_null() {
        return to_c_string("");
    }
    let eng = &*engine;
    let Some(ref h) = eng.harmonized else {
        return to_c_string("");
    };
    to_c_string(&export_musicxml(h))
}

#[no_mangle]
pub unsafe extern "C" fn chorust_export_wav(
    engine: *const ChorustEngine,
    bpm: u32,
    sample_rate: u32,
    timbre: u8,
    voice_mask: u8,
) -> ChorustBytes {
    if engine.is_null() {
        return ChorustBytes {
            data: ptr::null_mut(),
            len: 0,
        };
    }
    let eng = &*engine;
    let Some(ref h) = eng.harmonized else {
        return ChorustBytes {
            data: ptr::null_mut(),
            len: 0,
        };
    };
    let enabled = [
        (voice_mask & 1) != 0,
        (voice_mask & 2) != 0,
        (voice_mask & 4) != 0,
        (voice_mask & 8) != 0,
    ];
    let (pcm, _) = synthesize_pcm(h, bpm, sample_rate, InstrumentTimbre::from_u8(timbre), enabled);
    let mut wav = encode_wav(&pcm, sample_rate);
    wav.shrink_to_fit();
    let res = ChorustBytes {
        data: wav.as_mut_ptr(),
        len: wav.len(),
    };
    std::mem::forget(wav);
    res
}

#[no_mangle]
pub unsafe extern "C" fn chorust_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

#[no_mangle]
pub unsafe extern "C" fn chorust_bytes_free(b: ChorustBytes) {
    if !b.data.is_null() {
        drop(Vec::from_raw_parts(b.data, b.len, b.len));
    }
}
