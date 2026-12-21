//! T2.8: exported files read back with the same music.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};
use mm_core::export::{Format, export};
use mm_score::Score;

fn fixtures() -> Vec<(String, String)> {
    let dir = format!("{}/../../fixtures/musicxml", env!("CARGO_MANIFEST_DIR"));
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "musicxml"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect();
    all.sort();
    assert!(all.len() > 20);
    all
}

#[test]
fn musicxml_and_mxl_read_back_the_same() {
    for (name, xml) in fixtures() {
        let score = Score::from_musicxml(&xml).unwrap();
        let text = export(&xml, Format::MusicXml, &[]).unwrap();
        let back = Score::from_musicxml(&String::from_utf8(text).unwrap()).unwrap();
        assert_eq!(back.parts, score.parts, "{name}");
        let mxl = Score::from_mxl(&export(&xml, Format::Mxl, &[]).unwrap()).unwrap();
        assert_eq!(mxl.parts, score.parts, "{name}");
    }
}

/// (part, key, start, length) of every note in a MIDI file, in seconds,
/// read with nothing but the file.
fn midi_notes(bytes: &[u8]) -> Vec<(usize, u8, f64, f64)> {
    let smf = Smf::parse(bytes).unwrap();
    let midly::Timing::Metrical(per_quarter) = smf.header.timing else {
        panic!("not in ticks");
    };
    let mut tempos = Vec::new();
    let mut at = 0;
    for e in &smf.tracks[0] {
        at += e.delta.as_int();
        if let TrackEventKind::Meta(MetaMessage::Tempo(t)) = e.kind {
            tempos.push((at, f64::from(t.as_int()) / 1e6));
        }
    }
    let secs = |tick: u32| {
        let mut s = 0.0;
        for (k, &(from, quarter)) in tempos.iter().enumerate() {
            let to = tempos.get(k + 1).map_or(u32::MAX, |t| t.0).min(tick);
            s += f64::from(to.saturating_sub(from)) / f64::from(per_quarter.as_int()) * quarter;
        }
        s
    };
    let mut notes = Vec::new();
    for (part, track) in smf.tracks[1..].iter().enumerate() {
        let mut on: HashMap<u8, Vec<u32>> = HashMap::new();
        let mut at = 0;
        for e in track {
            at += e.delta.as_int();
            match e.kind {
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOn { key, .. },
                    ..
                } => on.entry(key.as_int()).or_default().push(at),
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOff { key, .. },
                    ..
                } => {
                    let start = on.get_mut(&key.as_int()).unwrap().remove(0);
                    notes.push((part, key.as_int(), secs(start), secs(at) - secs(start)));
                }
                _ => {}
            }
        }
        assert!(on.values().all(Vec::is_empty), "a note never stops");
    }
    notes
}

#[test]
fn midi_reads_back_with_the_same_notes_and_times() {
    let order = |a: &(usize, u8, f64, f64), b: &(usize, u8, f64, f64)| {
        (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2))
    };
    for (name, xml) in fixtures() {
        let playback = mm_score::playback(&Score::from_musicxml(&xml).unwrap(), 1.0);
        let mut want: Vec<_> = playback
            .notes
            .iter()
            .map(|n| (n.part, n.key, n.start, n.length))
            .collect();
        let mut got = midi_notes(&export(&xml, Format::Midi, &[]).unwrap());
        want.sort_by(order);
        got.sort_by(order);
        assert_eq!(got.len(), want.len(), "{name}");
        for (g, w) in got.iter().zip(&want) {
            assert_eq!((g.0, g.1), (w.0, w.1), "{name}");
            assert!((g.2 - w.2).abs() < 0.003, "{name}: start {g:?} {w:?}");
            assert!((g.3 - w.3).abs() < 0.003, "{name}: length {g:?} {w:?}");
        }
    }
}

#[test]
fn midi_keeps_the_written_tempos() {
    let xml = fixtures()
        .into_iter()
        .find(|f| f.0 == "tempo.musicxml")
        .unwrap()
        .1;
    let bytes = export(&xml, Format::Midi, &[]).unwrap();
    let tempos: Vec<f64> = Smf::parse(&bytes).unwrap().tracks[0]
        .iter()
        .filter_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                Some((6e8 / f64::from(t.as_int())).round() / 10.0)
            }
            _ => None,
        })
        .collect();
    assert_eq!(tempos, [132.0, 60.5]);
}

#[test]
fn wav_holds_the_whole_piece_without_clipping() {
    let xml = fixtures()
        .into_iter()
        .find(|f| f.0 == "chords.musicxml")
        .unwrap()
        .1;
    let length = mm_score::playback(&Score::from_musicxml(&xml).unwrap(), 1.0).length;
    let bytes = export(&xml, Format::Wav, &[]).unwrap();
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).unwrap();
    let seconds = f64::from(reader.duration()) / f64::from(reader.spec().sample_rate);
    assert!(seconds >= length && seconds <= length + 3.1, "{seconds}");
    let loudest = reader
        .samples::<i16>()
        .map(|s| i32::from(s.unwrap()).abs())
        .max()
        .unwrap();
    assert!((1_000..=32_767).contains(&loudest), "{loudest}");
}

#[test]
fn pdf_has_every_page() {
    let page = |n: usize| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="2100" height="2970"><text x="99" y="200" font-family="Times, serif" font-size="90">Page {n}</text></svg>"#
        )
    };
    let xml = &fixtures()[0].1;
    for count in [1, 3, 12] {
        let pages: Vec<String> = (1..=count).map(page).collect();
        let bytes = export(xml, Format::Pdf, &pages).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(text.matches("/Type /Page\n").count(), count);
        assert!(text.contains(&format!("/Count {count}")));
        assert!(text.contains("LiberationSerif"), "our own font is used");
    }
    assert!(export(xml, Format::Pdf, &[]).is_err());
    assert!(export(xml, Format::Pdf, &["nonsense".into()]).is_err());
}
