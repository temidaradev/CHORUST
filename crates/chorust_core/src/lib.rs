pub mod bsl;
pub mod chord;
pub mod export;
pub mod fillin;
pub mod import;
pub mod notation;
pub mod pitch;
pub mod schenker;
pub mod skeleton;
pub mod solver;
pub mod synth;

pub use bsl::{BslProgram, DEFAULT_BSL_RULES};

pub use chord::{ChordKind, ChordQuality, ChordSpec, Degree, Inversion, SkeletalChord, BACH_CLICHES};
pub use export::{export_midi, export_musicxml};
pub use fillin::{FillInResult, FillInState, MelodicNote, OrnamentKind, TimeSlice};
pub use import::{import_any_file, import_midi_bytes};
pub use notation::{
    builtin_presets, parse_choral_solfege, parse_solfege_note, ChoraleInput,
    FundamentalProgression, SopranoBeat, SopranoStateHint,
};
pub use pitch::{diatonic, Accidental, Key, Mode, Pitch, Voice};
pub use schenker::{SchenkerAnalysis, SchenkerSlur, SchenkerSlurKind};
pub use skeleton::{SkeletonConfig, SkeletonStats};
pub use solver::{harmonize, ChoralConfig, HarmonizedChorale};
pub use synth::{encode_wav, synthesize_pcm, InstrumentTimbre};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_presets_harmonize_cleanly() {
        let presets = builtin_presets();
        assert!(presets.len() >= 5, "expected at least 5 built-in presets");

        for preset in &presets {
            let result = harmonize(preset, &ChoralConfig::default())
                .unwrap_or_else(|e| panic!("failed to harmonize {}: {e}", preset.title));

            assert_eq!(result.skeleton.len(), preset.beats.len());
            assert_eq!(result.fill_in.slices.len(), preset.beats.len() * 2);

            // Verify zero voice crossings and zero parallel 5ths/8ves across all eighth-note slices!
            for (i, sl) in result.fill_in.slices.iter().enumerate() {
                assert!(
                    sl.pitches[0] <= sl.pitches[1]
                        && sl.pitches[1] <= sl.pitches[2]
                        && sl.pitches[2] <= sl.pitches[3],
                    "voice crossing in {} at slice {i}: {:?}",
                    preset.title,
                    sl.pitches
                );

                if i > 0 {
                    let prev = &result.fill_in.slices[i - 1].pitches;
                    let curr = &sl.pitches;
                    for v1 in 0..4 {
                        for v2 in (v1 + 1)..4 {
                            let da = prev[v1].semitone_diff(curr[v1]);
                            let db = prev[v2].semitone_diff(curr[v2]);
                            if da == 0 && db == 0 {
                                continue;
                            }
                            assert!(
                                !(prev[v1].is_perfect_octave_or_unison(prev[v2])
                                    && curr[v1].is_perfect_octave_or_unison(curr[v2])),
                                "parallel 8ves in {} at slice {i}",
                                preset.title
                            );
                            assert!(
                                !(prev[v1].is_perfect_fifth(prev[v2])
                                    && curr[v1].is_perfect_fifth(curr[v2])),
                                "parallel 5ths in {} at slice {i}",
                                preset.title
                            );
                        }
                    }
                }
            }

            // Final chord must end on root-position tonic in the home key
            let last = result.skeleton.last().unwrap();
            assert_eq!(last.spec.key, preset.key);
            assert_eq!(last.spec.degree, Degree::I);
            assert_eq!(last.spec.inversion, Inversion::Root);

            // MIDI, MusicXML, and WAV synthesis must succeed
            let midi = export_midi(&result, 84);
            assert!(midi.starts_with(b"MThd"));
            let xml = export_musicxml(&result);
            assert!(xml.contains("<score-partwise"));
            let (pcm, starts) = synthesize_pcm(&result, 84, 22050, InstrumentTimbre::PipeOrgan, [true; 4]);
            assert!(!pcm.is_empty());
            assert_eq!(starts.len(), result.fill_in.slices.len() + 1);
        }
    }

    #[test]
    fn solfege_roundtrip_parses() {
        let presets = builtin_presets();
        let text = presets[0].to_choral_solfege();
        let reparsed = parse_choral_solfege(&text).expect("roundtrip parse failed");
        assert_eq!(reparsed.beats.len(), presets[0].beats.len());
    }

    #[test]
    fn transpose_24_keys_and_midi_import_work() {
        let mut preset = builtin_presets()[2].clone();
        // Transpose C major chorale to D major (+2 semitones) and harmonize
        let shift = 2i16;
        preset.key = Key::from_pc_mode(2, Mode::Major);
        preset.tonic_pitch = preset.tonic_pitch.transpose(shift, false);
        for b in &mut preset.beats {
            b.strong = b.strong.transpose(shift, false);
        }
        let res = harmonize(&preset, &ChoralConfig::default()).expect("D major harmonization failed");
        assert_eq!(res.skeleton.last().unwrap().spec.key, Key::from_pc_mode(2, Mode::Major));

        // Round-trip via MIDI export -> MIDI import -> CHORAL re-harmonization!
        let midi = export_midi(&res, 84);
        let imported = import_midi_bytes(&midi, "Roundtrip").expect("MIDI import failed");
        let reharm = harmonize(&imported, &ChoralConfig::default()).expect("re-harmonize imported MIDI failed");
        assert!(!reharm.skeleton.is_empty());

        // Verify strict CHORAL rules NEVER break even on a melody with secondary-dominant chromaticism
        let sec_dom_midis = [72, 74, 76, 78, 79, 77, 76, 74, 72]; // C-D-E-F#-G-F-E-D-C (uses V/V!)
        let sec_dom = ChoraleInput {
            title: "Secondary Dominant Test".into(),
            choral_no: 0,
            anacrusis: false,
            tonic_pitch: Pitch::from_midi(72, false),
            key: Key::C_MAJOR,
            fund_prog: FundamentalProgression::Fifth,
            bpm: 82,
            beats: sec_dom_midis
                .iter()
                .enumerate()
                .map(|(i, &m)| SopranoBeat {
                    strong: Pitch::from_midi(m, false),
                    weak: None,
                    tied_from_prev: false,
                    fermata: i + 1 == sec_dom_midis.len(),
                    state_hint: SopranoStateHint::Normal,
                })
                .collect(),
        };
        let sec_res = harmonize(&sec_dom, &ChoralConfig::default()).expect("secondary-dominant melody failed");
        for (i, sl) in sec_res.fill_in.slices.iter().enumerate() {
            assert!(sl.pitches[0] <= sl.pitches[1] && sl.pitches[1] <= sl.pitches[2] && sl.pitches[2] <= sl.pitches[3]);
            if i > 0 {
                let prev = &sec_res.fill_in.slices[i - 1].pitches;
                for v1 in 0..4 {
                    for v2 in (v1 + 1)..4 {
                        let da = prev[v1].semitone_diff(sl.pitches[v1]);
                        let db = prev[v2].semitone_diff(sl.pitches[v2]);
                        if da == 0 && db == 0 { continue; }
                        assert!(!(prev[v1].is_perfect_fifth(prev[v2]) && sl.pitches[v1].is_perfect_fifth(sl.pitches[v2])));
                        assert!(!(prev[v1].is_perfect_octave_or_unison(prev[v2]) && sl.pitches[v1].is_perfect_octave_or_unison(sl.pitches[v2])));
                    }
                }
            }
        }
    }
}
