//! Any bytes, as MusicXML text or as an .mxl zip, must give a score or an
//! error, never a crash; and a score that was read must write and read back the same.
#![no_main]

use libfuzzer_sys::fuzz_target;
use mm_score::Score;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    for read in [Score::from_musicxml(&text), Score::from_mxl(data)] {
        if let Ok(s) = read {
            assert_eq!(Score::from_musicxml(&s.to_musicxml()).ok(), Some(s));
        }
    }
});
