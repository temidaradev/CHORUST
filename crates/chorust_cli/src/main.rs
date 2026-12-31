use std::env;
use std::fs;
use std::path::Path;
use std::process;

use chorust_core::{
    builtin_presets, encode_wav, export_midi, export_musicxml, harmonize, import_any_file,
    synthesize_pcm, ChoralConfig, InstrumentTimbre,
};

fn print_usage() {
    eprintln!("CHORUST — Clean-room Rust implementation of Dr. Kemal Ebcioğlu's CHORAL");
    eprintln!();
    eprintln!("Usage:");
    eprintln!("  chorust --list                           List built-in Bach chorale presets");
    eprintln!("  chorust --preset <N> [options]           Harmonize preset N (0-based)");
    eprintln!("  chorust --input <file> [options]         Harmonize .flac/.mp3/.wav/.ogg/.m4a/.mid/.bsl");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --midi <out.mid>                         Export 4-part Standard MIDI File");
    eprintln!("  --musicxml <out.musicxml>                Export MusicXML 4.0 score");
    eprintln!("  --wav <out.wav>                          Synthesize 4-part stereo pipe organ WAV");
    eprintln!("  --bpm <tempo>                            Tempo in BPM (default: 80)");
    eprintln!("  --alt <N>                                Pick Nth alternative Bach harmonization");
    eprintln!("  --no-fillin                              Disable eighth-note fill-in ornaments");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return;
    }

    let presets = builtin_presets();
    if args.iter().any(|a| a == "--list") {
        for (i, p) in presets.iter().enumerate() {
            println!(
                "[{}] {} (key: {}, {} beats)",
                i,
                p.title,
                p.key.label(),
                p.beats.len()
            );
        }
        return;
    }

    let mut preset_idx: Option<usize> = None;
    let mut input_path: Option<String> = None;
    let mut midi_out: Option<String> = None;
    let mut xml_out: Option<String> = None;
    let mut wav_out: Option<String> = None;
    let mut bpm: Option<u32> = None;
    let mut enable_fill_in = true;
    let mut alt_index: usize = 0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--preset" => {
                i += 1;
                preset_idx = args.get(i).and_then(|s| s.parse().ok());
            }
            "--input" | "--import" => {
                i += 1;
                input_path = args.get(i).cloned();
            }
            "--midi" => {
                i += 1;
                midi_out = args.get(i).cloned();
            }
            "--musicxml" => {
                i += 1;
                xml_out = args.get(i).cloned();
            }
            "--wav" => {
                i += 1;
                wav_out = args.get(i).cloned();
            }
            "--bpm" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    bpm = Some(v);
                }
            }
            "--alt" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse().ok()) {
                    alt_index = v;
                }
            }
            "--no-fillin" => {
                enable_fill_in = false;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                process::exit(1);
            }
        }
        i += 1;
    }

    let chorale = if let Some(path) = input_path {
        import_any_file(Path::new(&path)).unwrap_or_else(|e| {
            eprintln!("Failed to import {path}: {e}");
            process::exit(1);
        })
    } else {
        let idx = preset_idx.unwrap_or(0);
        presets.get(idx).cloned().unwrap_or_else(|| {
            eprintln!("Invalid preset index: {idx}");
            process::exit(1);
        })
    };

    let mut cfg = ChoralConfig::default();
    cfg.enable_fill_in = enable_fill_in;
    cfg.skeleton.solution_index = alt_index;

    let result = harmonize(&chorale, &cfg).unwrap_or_else(|e| {
        eprintln!("Harmonization error: {e}");
        process::exit(1);
    });

    println!("=== {} ===", result.input.title);
    println!(
        "Harmonized {} beats ({} eighth slices) in {:.2} ms | nodes={} backtracks={} relaxed={}",
        result.skeleton.len(),
        result.fill_in.slices.len(),
        result.elapsed_ms,
        result.skeleton_stats.nodes_explored,
        result.skeleton_stats.backtracks,
        result.skeleton_stats.used_relaxed_pass
    );
    println!(
        "Fill-in ornaments: {} passing, {} suspensions, {} accented passing, {} neighbor",
        result.fill_in.passing_notes_added,
        result.fill_in.suspensions_added,
        result.fill_in.accented_passing_added,
        result.fill_in.neighbor_notes_added
    );
    println!();
    println!("{:<5} {:<10} {:<5} {:<5} {:<5} {:<5} {}", "Beat", "Chord", "Bass", "Tenor", "Alto", "Sop", "Ferm");
    for ch in &result.skeleton {
        println!(
            "{:<5} {:<10} {:<5} {:<5} {:<5} {:<5} {}",
            ch.beat + 1,
            ch.spec.roman_label(),
            ch.pitches[0].name(),
            ch.pitches[1].name(),
            ch.pitches[2].name(),
            ch.pitches[3].name(),
            if ch.is_fermata { "ferm" } else { "" }
        );
    }

    println!();
    for line in &result.fill_in.audit_notes {
        println!("  [audit] {line}");
    }
    for line in &result.schenker.summary {
        println!("  [schenker] {line}");
    }

    let bpm = bpm.unwrap_or(chorale.bpm);
    if let Some(path) = midi_out {
        let bytes = export_midi(&result, bpm);
        fs::write(&path, bytes).expect("write MIDI");
        println!("Wrote MIDI: {path}");
    }
    if let Some(path) = xml_out {
        let xml = export_musicxml(&result);
        fs::write(&path, xml).expect("write MusicXML");
        println!("Wrote MusicXML: {path}");
    }
    if let Some(path) = wav_out {
        let (pcm, _) = synthesize_pcm(&result, bpm, 44100, InstrumentTimbre::PipeOrgan, [true; 4]);
        let wav = encode_wav(&pcm, 44100);
        fs::write(&path, wav).expect("write WAV");
        println!("Wrote WAV: {path}");
    }
}
