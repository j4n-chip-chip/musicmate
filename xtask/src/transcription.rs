//! `cargo xtask accuracy transcription <answer-keys> <audio>` (T0.7): score audio-to-notes.
//!
//! For each `<audio>/<piece>.mp3|.wav` with a matching `<answer-keys>/<piece>.mxl|.musicxml`:
//! run Basic Pitch, then compare the notes **in order** (longest common sequence of pitches).
//! Timing and note lengths are not scored yet; repeats played in the audio but written once
//! in the key only lower "precision".

use std::fs;
use std::path::Path;
use std::time::Instant;

use quick_xml::events::Event;
use symphonia::core::audio::sample::Sample;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;

/// Concert-pitch MIDI notes of a MusicXML score, in playing order
/// (by bar, then beat, then low to high). Rests, grace and tied-on notes are left out.
fn key_pitches(xml: &str) -> Result<Vec<i32>, String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out: Vec<(usize, i64, i32)> = Vec::new(); // (bar, position in 1/48 quarter, midi)
    let (mut bar, mut pos, mut last_start) = (0usize, 0i64, 0i64);
    let (mut divisions, mut transpose) = (1i64, 0i32);
    let (mut in_note, mut rest, mut grace, mut chord, mut tied_on) =
        (false, false, false, false, false);
    let (mut step, mut alter, mut octave, mut dur) = (String::new(), 0i32, 0i32, 0i64);
    let (mut in_backup, mut in_forward, mut in_transpose) = (false, false, false);
    let (mut chromatic, mut octave_change) = (0i32, 0i32);
    let mut tag = String::new();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                tag = e.name().as_ref().to_string();
                match tag.as_str() {
                    "part" => (bar, pos, transpose) = (0, 0, 0),
                    "measure" => pos = 0,
                    "note" => {
                        (in_note, rest, grace, chord, tied_on) = (true, false, false, false, false);
                        (step, alter, octave, dur) = (String::new(), 0, 0, 0);
                    }
                    "backup" => in_backup = true,
                    "forward" => in_forward = true,
                    "transpose" => (in_transpose, chromatic, octave_change) = (true, 0, 0),
                    _ => {}
                }
            }
            Event::Empty(e) => match e.name().as_ref() {
                "rest" => rest = true,
                "grace" => grace = true,
                "chord" => chord = true,
                "tie" if e.attributes().flatten().any(|a| &*a.value == "stop") => tied_on = true,
                _ => {}
            },
            Event::Text(t) => {
                let v = t.xml10_content().trim().to_string();
                let num = || v.parse::<f64>().unwrap_or(0.0);
                match tag.as_str() {
                    "divisions" => divisions = (num() as i64).max(1),
                    "step" if in_note => step = v.clone(),
                    "alter" if in_note => alter = num().round() as i32,
                    "octave" if in_note => octave = num() as i32,
                    "duration" => {
                        let d = num() as i64 * 48 / divisions;
                        if in_note {
                            dur = d;
                        } else if in_backup {
                            pos -= d;
                        } else if in_forward {
                            pos += d;
                        }
                    }
                    "chromatic" if in_transpose => chromatic = num() as i32,
                    "octave-change" if in_transpose => octave_change = num() as i32,
                    _ => {}
                }
            }
            Event::End(e) => {
                tag.clear();
                match e.name().as_ref() {
                    "measure" => bar += 1,
                    "backup" => in_backup = false,
                    "forward" => in_forward = false,
                    "transpose" => {
                        in_transpose = false;
                        transpose = chromatic + 12 * octave_change;
                    }
                    "note" => {
                        in_note = false;
                        if grace {
                            continue;
                        }
                        let start = if chord { last_start } else { pos };
                        if !chord {
                            last_start = pos;
                            pos += dur;
                        }
                        let base = match step.as_str() {
                            "C" => 0,
                            "D" => 2,
                            "E" => 4,
                            "F" => 5,
                            "G" => 7,
                            "A" => 9,
                            "B" => 11,
                            _ => continue,
                        };
                        if !rest && !tied_on {
                            out.push((bar, start, 12 * (octave + 1) + base + alter + transpose));
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out.sort();
    Ok(out.into_iter().map(|(_, _, m)| m).collect())
}

/// Decodes a sound file to mono at Basic Pitch's 22 050 Hz.
fn load_audio(path: &Path) -> Result<Vec<f32>, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = fs::File::open(path).map_err(|e| err(&e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &Default::default(),
            mss,
            Default::default(),
            Default::default(),
        )
        .map_err(|e| err(&e))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| err(&"no audio track"))?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| err(&"no audio"))?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &Default::default())
        .map_err(|e| err(&e))?;
    let id = track.id;
    let (mut mono, mut rate, mut buf) = (Vec::new(), 0u32, Vec::<f32>::new());
    while let Some(packet) = format.next_packet().map_err(|e| err(&e))? {
        if packet.track_id != id {
            continue;
        }
        let Ok(audio) = decoder.decode(&packet) else {
            continue;
        }; // skip a broken frame
        rate = audio.spec().rate();
        let ch = audio.spec().channels().count().max(1);
        buf.resize(audio.samples_interleaved(), f32::MID);
        audio.copy_to_slice_interleaved(&mut buf);
        mono.extend(buf.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
    }
    Ok(resample(&mono, rate, mm_transcribe::SAMPLE_RATE))
}

/// shortcut: averaging + linear resampling (fine for 44.1/48 kHz input); use a proper
/// band-limited resampler (rubato) when this moves into the app.
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 {
        return x.to_vec();
    }
    let step = f64::from(from) / f64::from(to);
    let w = step.ceil() as usize; // moving average against aliasing
    let smooth: Vec<f32> = (0..x.len())
        .map(|i| x[i..(i + w).min(x.len())].iter().sum::<f32>() / w as f32)
        .collect();
    let n = (x.len() as f64 / step) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let (j, f) = (p as usize, (p.fract()) as f32);
            let a = smooth[j.min(smooth.len() - 1)];
            let b = smooth[(j + 1).min(smooth.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// Found notes in playing order: notes starting within 2 frames (23 ms) count as one chord.
fn found_pitches(notes: &[mm_transcribe::NoteEvent]) -> Vec<i32> {
    let mut groups: Vec<(usize, Vec<i32>)> = Vec::new();
    for n in notes {
        match groups.last_mut() {
            Some((start, g)) if n.start <= *start + 2 => g.push(i32::from(n.midi)),
            _ => groups.push((n.start, vec![i32::from(n.midi)])),
        }
    }
    groups
        .into_iter()
        .flat_map(|(_, mut g)| {
            g.sort_unstable();
            g
        })
        .collect()
}

/// Length of the longest common subsequence.
fn lcs(a: &[i32], b: &[i32]) -> usize {
    let mut prev = vec![0u32; b.len() + 1];
    let mut cur = vec![0u32; b.len() + 1];
    for &x in a {
        for (j, &y) in b.iter().enumerate() {
            cur[j + 1] = if x == y {
                prev[j] + 1
            } else {
                prev[j + 1].max(cur[j])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()] as usize
}

/// Prints one table row per recording.
pub fn accuracy(keys: &Path, audio: &Path) -> Result<(), String> {
    let model = mm_transcribe::BasicPitch::new().map_err(|e| e.to_string())?;
    let mut files: Vec<_> = fs::read_dir(audio)
        .map_err(|e| format!("{}: {e}", audio.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "mp3" || e == "wav"))
        .collect();
    files.sort();
    println!(
        "| Recording | Notes in key | Notes found | Key notes found in order | Found notes that are right | Minutes of audio | Seconds to transcribe |"
    );
    println!("|---|---|---|---|---|---|---|");
    for f in files {
        let piece = f
            .file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().to_string());
        let Some(key_path) = ["mxl", "musicxml", "xml"]
            .iter()
            .map(|x| keys.join(format!("{piece}.{x}")))
            .find(|p| p.exists())
        else {
            println!("| {piece} | no answer key | | | | | |");
            continue;
        };
        let key = key_pitches(&crate::omr::read_score(&key_path)?)?;
        let samples = load_audio(&f)?;
        let t = Instant::now();
        let notes = model.transcribe(&samples).map_err(|e| e.to_string())?;
        let secs = t.elapsed().as_secs_f64();
        let got = found_pitches(&notes);
        let both = lcs(&key, &got);
        let pct = |a: usize, b: usize| {
            if b == 0 {
                "-".to_string()
            } else {
                format!("{:.1}%", 100.0 * a as f64 / b as f64)
            }
        };
        println!(
            "| {piece} | {} | {} | {} | {} | {:.1} | {secs:.1} |",
            key.len(),
            got.len(),
            pct(both, key.len()),
            pct(both, got.len()),
            samples.len() as f64 / f64::from(mm_transcribe::SAMPLE_RATE) / 60.0
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_in_playing_order_at_concert_pitch() {
        // Clarinet in A (sounds 3 semitones lower). Two voices written with <backup>.
        let xml = r#"<score-partwise><part id="P1"><measure>
<attributes><divisions>1</divisions><transpose><diatonic>-2</diatonic><chromatic>-3</chromatic></transpose></attributes>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>2</duration></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><tie type="start"/></note>
<backup><duration>4</duration></backup>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
</measure><measure>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><tie type="stop"/></note>
<note><pitch><step>F</step><octave>5</octave></pitch><duration>1</duration></note>
<note><chord/><pitch><step>A</step><octave>5</octave></pitch><duration>1</duration></note>
</measure></part></score-partwise>"#;
        // bar 1: C4 and E5 together, then D5; bar 2: tied D5 left out, then F5+A5
        let concert: Vec<i32> = [60, 76, 74, 77, 81].iter().map(|m| m - 3).collect();
        assert_eq!(key_pitches(xml).unwrap(), concert);
    }

    #[test]
    fn chords_found_a_frame_apart_are_sorted_low_to_high() {
        let n = |start, midi| mm_transcribe::NoteEvent {
            start,
            end: start + 20,
            midi,
            amplitude: 0.5,
        };
        assert_eq!(
            found_pitches(&[n(10, 64), n(11, 60), n(30, 62)]),
            vec![60, 64, 62]
        );
    }

    #[test]
    fn lcs_counts_notes_in_order() {
        assert_eq!(lcs(&[60, 62, 64, 65], &[60, 99, 64, 65, 62]), 3);
        assert_eq!(lcs(&[], &[1]), 0);
    }

    #[test]
    fn resample_halves_length_from_44_1_khz() {
        assert_eq!(resample(&[0.5; 44_100], 44_100, 22_050).len(), 22_050);
    }
}
