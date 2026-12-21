//! Exports (T2.8): a score as MusicXML, .mxl, MIDI, PDF or WAV.
//!
//! No MP3: the free encoders (LAME, Shine) are LGPL, so WAV is offered instead.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format as MidiFormat, Header, MetaMessage, MidiMessage, Smf, Timing};
use midly::{TrackEvent, TrackEventKind};
use mm_score::{Playback, Score};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, TextStr};
use svg2pdf::usvg::{Options, Tree, fontdb};

use crate::playback::{PlayOptions, prepare};

/// MIDI ticks in a quarter note.
const TICKS: u16 = 480;
const VELOCITY: u8 = 80;
/// Channel 10 (9 from 0) is drums in every MIDI player.
const DRUM_CHANNEL: usize = 9;
const WAV_RATE: u32 = 44_100;
/// The last notes fade out for at most this long after the end.
const TAIL_SECONDS: u32 = 3;
/// A4 in PDF points.
const A4: [f32; 2] = [595.28, 841.89];

const FONTS: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf"),
    include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf"),
    include_bytes!("../assets/fonts/LiberationSerif-Italic.ttf"),
    include_bytes!("../assets/fonts/LiberationSerif-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/Leipzig.otf"),
];

/// Why an export failed.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// The score could not be read or written.
    #[error(transparent)]
    Score(#[from] mm_score::Error),
    /// Making the sound file failed.
    #[error("Could not make the sound file: {0}")]
    Wav(#[from] hound::Error),
    /// Making the PDF failed.
    #[error("Could not make the PDF: {0}")]
    Pdf(String),
    /// Saving failed.
    #[error("Could not save the file: {0}")]
    Save(String),
}

/// A kind of file to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// MusicXML text, for MuseScore and other programs.
    MusicXml,
    /// Zipped MusicXML.
    Mxl,
    /// Notes for music programs.
    Midi,
    /// Pages to print.
    Pdf,
    /// Sound.
    Wav,
}

impl Format {
    /// Every format, in menu order.
    pub const ALL: [Format; 5] = [
        Format::Pdf,
        Format::MusicXml,
        Format::Mxl,
        Format::Midi,
        Format::Wav,
    ];

    /// The file ending and its media type.
    ///
    /// ```
    /// assert_eq!(mm_core::export::Format::Pdf.kind(), ("pdf", "application/pdf"));
    /// ```
    pub fn kind(self) -> (&'static str, &'static str) {
        match self {
            Format::MusicXml => ("musicxml", "application/vnd.recordare.musicxml+xml"),
            Format::Mxl => ("mxl", "application/vnd.recordare.musicxml"),
            Format::Midi => ("mid", "audio/midi"),
            Format::Pdf => ("pdf", "application/pdf"),
            Format::Wav => ("wav", "audio/x-wav"),
        }
    }
}

/// A file name for `title` that every system accepts.
///
/// ```
/// use mm_core::export::{Format, file_name};
/// assert_eq!(file_name("Étude 1/2: \"Rain\"", Format::Midi), "Étude 1_2_ _Rain_.mid");
/// assert_eq!(file_name(" .. ", Format::Pdf), "score.pdf");
/// ```
pub fn file_name(title: &str, format: Format) -> String {
    let safe: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(60)
        .collect();
    let safe = safe.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let safe = if safe.is_empty() { "score" } else { safe };
    format!("{safe}.{}", format.kind().0)
}

/// Make the file. `pages` are the A4 pages drawn by Verovio (SVG); only
/// the PDF uses them.
///
/// ```
/// use mm_core::export::{Format, export};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// assert!(export(&xml, Format::Midi, &[]).unwrap().starts_with(b"MThd"));
/// assert!(export("not music", Format::Midi, &[]).is_err());
/// ```
pub fn export(xml: &str, format: Format, pages: &[String]) -> Result<Vec<u8>, ExportError> {
    let score = Score::from_musicxml(xml)?;
    match format {
        Format::MusicXml => Ok(score.to_musicxml().into_bytes()),
        Format::Mxl => Ok(score.to_mxl()?),
        Format::Midi => midi(&score),
        Format::Pdf => pdf(&score.title, pages),
        Format::Wav => wav(&mm_score::playback(&score, 1.0)),
    }
}

/// Seconds to MIDI ticks, following the tempo changes.
fn ticks(p: &Playback, secs: f64) -> u32 {
    let mut quarters = 0.0;
    for (k, &(from, bpm)) in p.tempos.iter().enumerate() {
        let to = p.tempos.get(k + 1).map_or(f64::INFINITY, |t| t.0).min(secs);
        if to > from {
            quarters += (to - from) * bpm / 60.0;
        }
    }
    (quarters * f64::from(TICKS)).round() as u32
}

/// Events with their tick, as a track (each event is stored as the wait
/// after the one before).
fn track(mut events: Vec<(u32, TrackEventKind<'_>)>, end: u32) -> Vec<TrackEvent<'_>> {
    events.sort_by_key(|e| e.0);
    events.push((end, TrackEventKind::Meta(MetaMessage::EndOfTrack)));
    let mut last = 0;
    events
        .into_iter()
        .map(|(at, kind)| {
            let delta = u28::from_int_lossy(at.saturating_sub(last));
            last = last.max(at);
            TrackEvent { delta, kind }
        })
        .collect()
}

/// The score in playing order (repeats written out), one track for each part.
fn midi(score: &Score) -> Result<Vec<u8>, ExportError> {
    let p = mm_score::playback(score, 1.0);
    let end = ticks(&p, p.length);
    let tempos = p.tempos.iter().map(|&(at, bpm)| {
        let micros = u24::from_int_lossy((60e6 / bpm).round().clamp(1.0, 16_777_215.0) as u32);
        (
            ticks(&p, at),
            TrackEventKind::Meta(MetaMessage::Tempo(micros)),
        )
    });
    let mut tracks = vec![track(tempos.collect(), end)];
    for (k, part) in score.parts.iter().enumerate() {
        let channel = k % 15;
        let channel = u4::from_int_lossy((channel + usize::from(channel >= DRUM_CHANNEL)) as u8);
        let event = |message| TrackEventKind::Midi { channel, message };
        let mut events = Vec::new();
        // Note-offs first, so a repeated note is let go before it starts again.
        for n in p.notes.iter().filter(|n| n.part == k) {
            let (key, vel) = (u7::from_int_lossy(n.key), u7::from_int_lossy(0));
            events.push((
                ticks(&p, n.start + n.length),
                event(MidiMessage::NoteOff { key, vel }),
            ));
        }
        for n in p.notes.iter().filter(|n| n.part == k) {
            let (key, vel) = (u7::from_int_lossy(n.key), u7::from_int_lossy(VELOCITY));
            events.push((ticks(&p, n.start), event(MidiMessage::NoteOn { key, vel })));
        }
        let name = TrackEventKind::Meta(MetaMessage::TrackName(part.name.as_bytes()));
        events.insert(0, (0, name));
        tracks.push(track(events, end));
    }
    let timing = Timing::Metrical(u15::from_int_lossy(TICKS));
    let mut smf = Smf::new(Header::new(MidiFormat::Parallel, timing));
    smf.tracks = tracks;
    let mut out = Vec::new();
    smf.write_std(&mut out)
        .map_err(|e| ExportError::Save(e.to_string()))?;
    Ok(out)
}

/// The score as the app plays it: mono, 16 bits.
fn wav(p: &Playback) -> Result<Vec<u8>, ExportError> {
    let (mut player, timeline) = prepare(p, &PlayOptions::default(), WAV_RATE);
    let end = timeline.end.unwrap_or(0);
    let stop = end + u64::from(TAIL_SECONDS * WAV_RATE);
    let mut sound = Vec::with_capacity(end as usize);
    while player.position() < end || (!player.is_done() && player.position() < stop) {
        sound.push(player.next_sample());
    }
    // Big chords can go over the top: turn the whole piece down, never clip.
    let peak = sound.iter().fold(1.0_f32, |m, s| m.max(s.abs()));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: WAV_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut out, spec)?;
    for s in sound {
        writer.write_sample((s / peak * f32::from(i16::MAX)) as i16)?;
    }
    writer.finalize()?;
    Ok(out.into_inner())
}

/// One A4 page for each SVG.
fn pdf(title: &str, pages: &[String]) -> Result<Vec<u8>, ExportError> {
    let fail = |e: &dyn std::fmt::Display| ExportError::Pdf(e.to_string());
    if pages.is_empty() {
        return Err(ExportError::Pdf("no pages".into()));
    }
    let mut fonts = fontdb::Database::new();
    for f in FONTS {
        fonts.load_font_data(f.to_vec());
    }
    // The device's own fonts, for letters ours do not have (Japanese, Thai, ...).
    fonts.load_system_fonts();
    if cfg!(target_os = "android") {
        fonts.load_fonts_dir("/system/fonts"); // fontdb does not know Android
    }
    fonts.set_serif_family("Liberation Serif");
    let options = Options {
        fontdb: Arc::new(fonts),
        ..Options::default()
    };

    let mut next = Ref::new(1);
    let (catalog, tree_id, info) = (next.bump(), next.bump(), next.bump());
    let mut out = Pdf::new();
    out.catalog(catalog).pages(tree_id);
    out.document_info(info).title(TextStr(title));
    let ids: Vec<Ref> = pages.iter().map(|_| next.bump()).collect();
    out.pages(tree_id)
        .count(i32::try_from(ids.len()).map_err(|e| fail(&e))?)
        .kids(ids.iter().copied());
    for (svg, &id) in pages.iter().zip(&ids) {
        // Verovio asks for Times, which Macs have: use our font on every device.
        let svg = svg.replace("Times, serif", "Liberation Serif, serif");
        let tree = Tree::from_str(&svg, &options).map_err(|e| fail(&e))?;
        let (chunk, drawing) =
            svg2pdf::to_chunk(&tree, Default::default()).map_err(|e| fail(&e))?;
        let mut new_ids = HashMap::new();
        let chunk = chunk.renumber(|old| *new_ids.entry(old).or_insert_with(|| next.bump()));
        let drawing = new_ids.get(&drawing).ok_or_else(|| fail(&"empty page"))?;
        let content_id = next.bump();
        let mut page = out.page(id);
        page.media_box(Rect::new(0.0, 0.0, A4[0], A4[1]));
        page.parent(tree_id).contents(content_id);
        page.resources().x_objects().pair(Name(b"S"), drawing);
        page.finish();
        let mut content = Content::new();
        content.transform([A4[0], 0.0, 0.0, A4[1], 0.0, 0.0]);
        content.x_object(Name(b"S"));
        out.stream(content_id, &content.finish());
        out.extend(&chunk);
    }
    Ok(out.finish())
}

/// Save an exported file where the user finds it: the Downloads folder.
/// Gives the name it was saved under (a number is added if it was taken).
#[cfg(target_os = "android")]
pub fn save(name: &str, format: Format, bytes: &[u8]) -> Result<String, ExportError> {
    mm_audio::save_download(name, format.kind().1, bytes, false)
        .map(|_| name.to_string())
        .map_err(|e| ExportError::Save(e.to_string()))
}

/// Save an exported file where the user finds it: the Downloads folder.
/// Gives the path it was saved under (a number is added if it was taken).
// shortcut: on iPhone this is the app's own Documents folder; add a share sheet when the owner has an iPhone to test.
#[cfg(not(target_os = "android"))]
pub fn save(name: &str, _format: Format, bytes: &[u8]) -> Result<String, ExportError> {
    let dir =
        mm_store::downloads_dir().ok_or_else(|| ExportError::Save("no Downloads folder".into()))?;
    mm_store::write_new(&dir, name, bytes)
        .map(|path| path.display().to_string())
        .map_err(|e| ExportError::Save(e.to_string()))
}

/// Save an exported file like [`save`] and open it in another app (the
/// phone asks which one). Gives the place, and whether it could be opened.
#[cfg(target_os = "android")]
pub fn save_and_open(
    name: &str,
    format: Format,
    bytes: &[u8],
) -> Result<(String, bool), ExportError> {
    mm_audio::save_download(name, format.kind().1, bytes, true)
        .map(|opened| (name.to_string(), opened))
        .map_err(|e| ExportError::Save(e.to_string()))
}

/// Save an exported file like [`save`] and open it in the program the
/// computer uses for such files. Gives the place, and whether it could be
/// opened (never on iPhone).
#[cfg(not(target_os = "android"))]
pub fn save_and_open(
    name: &str,
    format: Format,
    bytes: &[u8],
) -> Result<(String, bool), ExportError> {
    let place = save(name, format, bytes)?;
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened = !cfg!(target_os = "ios")
        && std::process::Command::new(program)
            .arg(&place)
            .spawn()
            .is_ok();
    Ok((place, opened))
}
