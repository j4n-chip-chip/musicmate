//! T2.3: bars that don't add up are always flagged, and full bars never are.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Score, bar_problems};
use proptest::prelude::*;

/// A one-part score: each bar is a list of (voice, durations in eighths),
/// in 3/4 or 4/4 with divisions = 2 (an eighth is 1).
fn score(beats: u32, bars: &[Vec<(u8, Vec<u32>)>], pickup: bool) -> String {
    let mut xml = String::from(
        r#"<score-partwise><part-list><score-part id="P1"/></part-list><part id="P1">"#,
    );
    for (i, bar) in bars.iter().enumerate() {
        let implicit = if pickup && i == 0 {
            r#" implicit="yes""#
        } else {
            ""
        };
        xml.push_str(&format!(r#"<measure number="{i}"{implicit}>"#));
        if i == 0 {
            xml.push_str(&format!("<attributes><divisions>2</divisions><time><beats>{beats}</beats><beat-type>4</beat-type></time></attributes>"));
        }
        for (v, (voice, notes)) in bar.iter().enumerate() {
            if v > 0 {
                let back: u32 = bar[v - 1].1.iter().sum();
                xml.push_str(&format!("<backup><duration>{back}</duration></backup>"));
            }
            for d in notes {
                xml.push_str(&format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>{d}</duration><voice>{voice}</voice></note>"));
            }
        }
        xml.push_str("</measure>");
    }
    xml.push_str("</part></score-partwise>");
    xml
}

/// Durations (in eighths) that add up to `total`.
fn filling(total: u32) -> impl Strategy<Value = Vec<u32>> {
    proptest::collection::vec(1u32..=4, 1..12).prop_map(move |mut ds| {
        let mut out = Vec::new();
        let mut left = total;
        for d in ds.drain(..) {
            if left == 0 {
                break;
            }
            let d = d.min(left);
            out.push(d);
            left -= d;
        }
        if left > 0 {
            out.push(left);
        }
        out
    })
}

proptest! {
    #[test]
    fn full_bars_pass_and_changed_bars_are_flagged(
        beats in 3u32..=4,
        fills in proptest::collection::vec((filling(8), filling(8)), 1..6),
        broken in proptest::collection::vec((any::<bool>(), -3i32..=3), 6),
        two_voices in any::<bool>(),
    ) {
        let total = beats * 2;
        let mut bars = Vec::new();
        let mut should_flag = Vec::new();
        for (i, (a, b)) in fills.iter().enumerate() {
            // Rescale the 4/4 fillings to this meter by trimming the end.
            let fit = |ds: &[u32]| {
                let mut out = Vec::new();
                let mut left = total;
                for &d in ds { if left == 0 { break; } let d = d.min(left); out.push(d); left -= d; }
                if left > 0 { out.push(left); }
                out
            };
            let mut v1 = fit(a);
            let v2 = fit(b);
            let (change, by) = broken[i];
            if change && by != 0 {
                // Clamping to 1 can leave the total right; should_flag below uses the real total.
                let last = v1.last_mut().unwrap();
                *last = u32::try_from(i64::from(*last) + i64::from(by)).unwrap_or(0).max(1);
            }
            let found: u32 = v1.iter().sum();
            should_flag.push(found != total);
            let mut bar = vec![(1u8, v1)];
            if two_voices { bar.push((2u8, v2)); }
            bars.push(bar);
        }
        let s = Score::from_musicxml(&score(beats, &bars, false)).unwrap();
        let flagged: Vec<usize> = bar_problems(&s).iter().map(|p| p.measure).collect();
        for (i, flag) in should_flag.iter().enumerate() {
            prop_assert_eq!(flagged.contains(&i), *flag, "bar {}", i);
        }
    }
}

#[test]
fn a_short_pickup_is_fine_but_a_long_one_is_not() {
    let short =
        Score::from_musicxml(&score(4, &[vec![(1, vec![2])], vec![(1, vec![8])]], true)).unwrap();
    assert!(bar_problems(&short).is_empty());
    let long =
        Score::from_musicxml(&score(4, &[vec![(1, vec![10])], vec![(1, vec![8])]], true)).unwrap();
    assert_eq!(bar_problems(&long).len(), 1);
}

#[test]
fn the_cc0_fixtures_have_no_problems() {
    for entry in std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/musicxml"
    ))
    .unwrap()
    {
        let path = entry.unwrap().path();
        let s = match path.extension().and_then(|e| e.to_str()) {
            Some("musicxml") => Score::from_musicxml(&std::fs::read_to_string(&path).unwrap()),
            Some("mxl") => Score::from_mxl(&std::fs::read(&path).unwrap()),
            _ => continue,
        };
        let problems = bar_problems(&s.unwrap());
        assert!(problems.is_empty(), "{}: {problems:?}", path.display());
    }
}
