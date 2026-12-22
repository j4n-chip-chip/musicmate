//! T3.8: opening recordings and keeping them in the library.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Cursor;

use mm_core::library::{self, FileKind};
use mm_core::recording::{LONGEST, RecordingError, check, open};

fn fixture(name: &str) -> Vec<u8> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/audio/");
    std::fs::read(format!("{dir}{name}")).unwrap()
}

fn wav(rate: u32, channels: u16, samples: impl Iterator<Item = i16>) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    samples.for_each(|s| w.write_sample(s).unwrap());
    w.finalize().unwrap();
    out.into_inner()
}

#[test]
fn every_kind_of_file_gives_its_tone() {
    for name in ["a440.mp3", "a440.m4a", "a440.flac", "a440.ogg"] {
        let bytes = fixture(name);
        check(&bytes).unwrap();
        let r = open(&bytes).unwrap();
        assert_eq!(r.rate, 44_100, "{name}");
        assert!((r.seconds() - 1.0).abs() < 0.1, "{name}: {}", r.seconds());
        let middle = &r.samples[10_000..34_000];
        let ups = middle.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        let hz = ups as f64 * 44_100.0 / 24_000.0;
        assert!((hz - 440.0).abs() < 4.0, "{name}: {hz} Hz");
    }
}

#[test]
fn two_channels_are_mixed_to_one() {
    let bytes = wav(8_000, 2, [1_000, 3_000].into_iter().cycle().take(1_600));
    let r = open(&bytes).unwrap();
    assert_eq!((r.rate, r.samples.len()), (8_000, 800));
    assert!(r.samples.iter().all(|s| (s - 2_000).abs() <= 1));
    assert_eq!(r.sample_at(-1.0), 0);
    assert_eq!(r.sample_at(99.0), 800);
}

#[test]
fn bad_empty_and_too_long_files_say_so() {
    assert!(matches!(open(b"nothing"), Err(RecordingError::Unknown(_))));
    assert!(open(&wav(8_000, 1, std::iter::empty())).is_err());
    let long = wav(
        100,
        1,
        std::iter::repeat_n(5, LONGEST as usize * 100 + 9_000),
    );
    assert!(matches!(open(&long), Err(RecordingError::TooLong)));
    // Cut in half: the first half still plays.
    let mp3 = fixture("a440.mp3");
    assert!(open(&mp3[..mp3.len() / 2]).unwrap().seconds() > 0.3);
}

#[test]
fn a_recording_and_its_marks_stay_in_the_library() {
    let dir = std::env::temp_dir().join(format!("mm-recording-{}", std::process::id()));
    let store = mm_store::Store::open(&dir.join("t.db")).unwrap();
    assert!(library::import(&store, &dir, "x.mp3", b"no").is_err());
    let (id, mut e) = library::import(&store, &dir, "Band.MP3", &fixture("a440.mp3")).unwrap();
    assert_eq!((e.kind, e.title.as_str()), (FileKind::Audio, "Band"));
    assert!(library::musicxml_text(&dir, &e).is_err());
    assert!(library::save_music(&dir, &e, "<score-partwise/>").is_err());
    e.marks = vec![0.25, 0.5];
    library::save_entry(&store, &id, &e).unwrap();
    assert_eq!(
        library::load_entries(&store).unwrap()[0].1.marks,
        [0.25, 0.5]
    );
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
}
