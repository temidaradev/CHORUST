use crate::pitch::{Mode, LETTER_NAMES};
use crate::solver::HarmonizedChorale;

/// Export a harmonized chorale to Standard MIDI File (SMF Format 1, 4 SATB tracks + tempo track).
pub fn export_midi(chorale: &HarmonizedChorale, bpm: u32) -> Vec<u8> {
    let ticks_per_quarter: u16 = 480;
    let ticks_per_eighth: u32 = (ticks_per_quarter / 2) as u32;
    let bpm = bpm.clamp(30, 240);
    let micros_per_quarter: u32 = 60_000_000 / bpm;

    let mut tracks: Vec<Vec<u8>> = Vec::with_capacity(5);

    // Track 0: Tempo, time signature (4/4), track name
    let mut t0 = Vec::new();
    push_meta_text(&mut t0, 0, 0x03, &chorale.input.title);
    // Set Tempo (FF 51 03 tt tt tt)
    push_vlq(&mut t0, 0);
    t0.extend_from_slice(&[
        0xFF,
        0x51,
        0x03,
        ((micros_per_quarter >> 16) & 0xFF) as u8,
        ((micros_per_quarter >> 8) & 0xFF) as u8,
        (micros_per_quarter & 0xFF) as u8,
    ]);
    // Time Signature 4/4 (FF 58 04 04 02 18 08)
    push_vlq(&mut t0, 0);
    t0.extend_from_slice(&[0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08]);
    // End of track
    push_vlq(&mut t0, 0);
    t0.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    tracks.push(t0);

    // Precompute start tick & duration for every eighth slice (stretch fermata weak eighths slightly)
    let mut slice_ticks: Vec<(u32, u32)> = Vec::with_capacity(chorale.fill_in.slices.len());
    let mut cur_tick = 0u32;
    for s in &chorale.fill_in.slices {
        let dur = if s.is_fermata && !s.is_strong_eighth {
            ticks_per_eighth * 3
        } else {
            ticks_per_eighth
        };
        slice_ticks.push((cur_tick, dur));
        cur_tick += dur;
    }

    // Tracks 1..4: Soprano (ch 0), Alto (ch 1), Tenor (ch 2), Bass (ch 3)
    let voice_order: [(usize, u8, &str, u8); 4] = [
        (3, 0, "Soprano", 52), // GM Choir Aahs / Pipe Organ
        (2, 1, "Alto", 52),
        (1, 2, "Tenor", 52),
        (0, 3, "Bass", 52),
    ];

    for (v_idx, channel, name, program) in voice_order {
        let mut tr = Vec::new();
        push_meta_text(&mut tr, 0, 0x03, name);
        // Program Change
        push_vlq(&mut tr, 0);
        tr.extend_from_slice(&[0xC0 | channel, program]);

        let notes = &chorale.fill_in.melodic_strings[v_idx];
        let mut last_tick = 0u32;
        for note in notes {
            let start = slice_ticks
                .get(note.start_slice)
                .map(|&(t, _)| t)
                .unwrap_or(last_tick);
            let mut dur = 0u32;
            for k in 0..note.duration_eighths {
                if let Some(&(_, d)) = slice_ticks.get(note.start_slice + k) {
                    dur += d;
                }
            }
            if dur == 0 {
                dur = ticks_per_eighth;
            }
            let midi_pitch = note.pitch.midi().clamp(0, 127) as u8;
            let vel = if v_idx == 3 { 92 } else if v_idx == 0 { 88 } else { 78 };

            let delta_on = start.saturating_sub(last_tick);
            push_vlq(&mut tr, delta_on);
            tr.extend_from_slice(&[0x90 | channel, midi_pitch, vel]);

            // Slight articulation release (96% of duration)
            let on_dur = (dur * 96 / 100).max(1);
            push_vlq(&mut tr, on_dur);
            tr.extend_from_slice(&[0x80 | channel, midi_pitch, 0]);
            last_tick = start + on_dur;
        }

        push_vlq(&mut tr, 0);
        tr.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        tracks.push(tr);
    }

    // Assemble SMF container
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // Format 1
    out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    out.extend_from_slice(&ticks_per_quarter.to_be_bytes());

    for tr in tracks {
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(tr.len() as u32).to_be_bytes());
        out.extend_from_slice(&tr);
    }

    out
}

fn push_vlq(buf: &mut Vec<u8>, mut value: u32) {
    let mut bytes = [0u8; 5];
    let mut n = 0usize;
    bytes[0] = (value & 0x7F) as u8;
    n += 1;
    value >>= 7;
    while value > 0 {
        bytes[n] = ((value & 0x7F) as u8) | 0x80;
        n += 1;
        value >>= 7;
    }
    for i in (0..n).rev() {
        buf.push(bytes[i]);
    }
}

fn push_meta_text(buf: &mut Vec<u8>, delta: u32, meta_type: u8, text: &str) {
    push_vlq(buf, delta);
    buf.push(0xFF);
    buf.push(meta_type);
    let bytes = text.as_bytes();
    push_vlq(buf, bytes.len() as u32);
    buf.extend_from_slice(bytes);
}

/// Export a harmonized chorale to MusicXML 4.0 (4-part SATB score with harmonies & fermatas).
pub fn export_musicxml(chorale: &HarmonizedChorale) -> String {
    let mut xml = String::new();
    xml.push_str(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">
<score-partwise version="4.0">
  <work>
    <work-title>"#,
    );
    xml.push_str(&escape_xml(&chorale.input.title));
    xml.push_str(
        r#"</work-title>
  </work>
  <identification>
    <creator type="composer">Harmonized by CHORUST (CHORAL Expert System)</creator>
  </identification>
  <part-list>
    <score-part id="P1"><part-name>Soprano</part-name></score-part>
    <score-part id="P2"><part-name>Alto</part-name></score-part>
    <score-part id="P3"><part-name>Tenor</part-name></score-part>
    <score-part id="P4"><part-name>Bass</part-name></score-part>
  </part-list>
"#,
    );

    let mode_str = match chorale.input.key.mode {
        Mode::Major => "major",
        Mode::Minor => "minor",
    };

    let parts: [(&str, usize, &str, u8); 4] = [
        ("P1", 3, "G", 2),
        ("P2", 2, "G", 2),
        ("P3", 1, "G", 2),
        ("P4", 0, "F", 4),
    ];

    let total_beats = chorale.skeleton.len();
    let total_slices = chorale.fill_in.slices.len();

    // Group beats into measures (anacrusis measure has 1 beat; standard measures have 4 beats)
    let mut measures: Vec<(usize, usize)> = Vec::new(); // (start_beat, end_beat_exclusive)
    let mut idx = 0usize;
    if chorale.input.anacrusis && total_beats > 1 {
        measures.push((0, 1));
        idx = 1;
    }
    while idx < total_beats {
        let end = (idx + 4).min(total_beats);
        measures.push((idx, end));
        idx = end;
    }

    for (part_id, v_idx, clef_sign, clef_line) in parts {
        xml.push_str(&format!("  <part id=\"{part_id}\">\n"));
        for (m_num, &(b_start, b_end)) in measures.iter().enumerate() {
            let implicit = if m_num == 0 && chorale.input.anacrusis {
                " implicit=\"yes\""
            } else {
                ""
            };
            xml.push_str(&format!(
                "    <measure number=\"{}\"{}>\n",
                m_num + 1,
                implicit
            ));
            if m_num == 0 {
                let fifths = chorale.input.key.fifths();
                xml.push_str(&format!(
                    "      <attributes>\n        <divisions>2</divisions>\n        <key><fifths>{fifths}</fifths><mode>{mode_str}</mode></key>\n        <time><beats>4</beats><beat-type>4</beat-type></time>\n        <clef><sign>{clef_sign}</sign><line>{clef_line}</line></clef>\n      </attributes>\n"
                ));
            }

            for b in b_start..b_end {
                let s0_idx = b * 2;
                let s1_idx = b * 2 + 1;
                if s0_idx >= total_slices {
                    break;
                }
                let s0 = &chorale.fill_in.slices[s0_idx];
                let s1 = chorale.fill_in.slices.get(s1_idx);

                // Emit Roman numeral analysis as lyric/direction on Bass part
                if v_idx == 0 {
                    let roman = chorale.skeleton[b].spec.roman_label();
                    xml.push_str(&format!(
                        "      <direction placement=\"below\"><direction-type><words>{}</words></direction-type></direction>\n",
                        escape_xml(&roman)
                    ));
                }

                let p0 = s0.pitches[v_idx];
                let has_subdiv = s1.map_or(false, |s| s.struck[v_idx]);

                if has_subdiv {
                    let p1 = s1.unwrap().pitches[v_idx];
                    emit_note_xml(&mut xml, p0, 1, "eighth", false, !s0.struck[v_idx]);
                    emit_note_xml(&mut xml, p1, 1, "eighth", s0.is_fermata, false);
                } else {
                    emit_note_xml(&mut xml, p0, 2, "quarter", s0.is_fermata, !s0.struck[v_idx]);
                }
            }

            xml.push_str("    </measure>\n");
        }
        xml.push_str("  </part>\n");
    }

    xml.push_str("</score-partwise>\n");
    xml
}

fn emit_note_xml(
    xml: &mut String,
    pitch: crate::pitch::Pitch,
    duration: u8,
    note_type: &str,
    fermata: bool,
    tied_stop: bool,
) {
    let step = LETTER_NAMES[pitch.letter() as usize];
    let alter = pitch.accidental.musicxml_alter();
    let octave = pitch.octave();
    xml.push_str("      <note>\n        <pitch>\n");
    xml.push_str(&format!("          <step>{step}</step>\n"));
    if alter != 0 {
        xml.push_str(&format!("          <alter>{alter}</alter>\n"));
    }
    xml.push_str(&format!("          <octave>{octave}</octave>\n"));
    xml.push_str("        </pitch>\n");
    xml.push_str(&format!("        <duration>{duration}</duration>\n"));
    xml.push_str(&format!("        <type>{note_type}</type>\n"));
    if tied_stop || fermata {
        xml.push_str("        <notations>\n");
        if tied_stop {
            xml.push_str("          <tied type=\"stop\"/>\n");
        }
        if fermata {
            xml.push_str("          <fermata type=\"upright\"/>\n");
        }
        xml.push_str("        </notations>\n");
    }
    xml.push_str("      </note>\n");
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
