//! `cargo xtask accuracy omr <answer-keys> <results>` (T0.6): score sheet-music scanners.
//!
//! - `<answer-keys>`: one correct `.mxl` / `.musicxml` per piece, e.g. `bach.mxl`.
//! - `<results>`: one folder per scanner, each with a file of the same piece name
//!   (`audiveris/bach.mxl`) or a folder of page files (`oemer/bach/p01.musicxml`),
//!   plus `times.csv` lines `piece,pages,seconds`.
//!
//! A note is (MIDI pitch, length). Bars are lined up first (scanners add or drop bars);
//! each bar's notes (all parts together) are compared as a bag, so voice and part
//! order don't matter.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;

/// (MIDI pitch, length in 1/48 of a quarter note).
type Note = (i32, i64);

/// Notes of each bar, all parts merged, by bar position.
fn bars(xml: &str) -> Result<Vec<Vec<Note>>, String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out: Vec<Vec<Note>> = Vec::new();
    let mut bar = 0usize; // bar position inside the current part
    let mut divisions = 1i64;
    let (mut in_note, mut rest, mut grace) = (false, false, false);
    let (mut step, mut alter, mut octave, mut dur) = (String::new(), 0i32, 0i32, 0i64);
    let mut text_of = String::new();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                let name = e.name().as_ref().to_string();
                match name.as_str() {
                    "part" => bar = 0,
                    "note" => {
                        (in_note, rest, grace) = (true, false, false);
                        (step, alter, octave, dur) = (String::new(), 0, 0, 0);
                    }
                    _ => {}
                }
                text_of = name;
            }
            Event::Empty(e) => match e.name().as_ref() {
                "rest" => rest = true,
                "grace" => grace = true,
                _ => {}
            },
            Event::Text(t) => {
                let v = t.xml10_content().trim().to_string();
                match text_of.as_str() {
                    "divisions" => divisions = v.parse::<f64>().unwrap_or(1.0).max(1.0) as i64,
                    "step" if in_note => step = v,
                    "alter" if in_note => alter = v.parse::<f64>().unwrap_or(0.0).round() as i32,
                    "octave" if in_note => octave = v.parse().unwrap_or(0),
                    "duration" if in_note => dur = v.parse::<f64>().unwrap_or(0.0) as i64,
                    _ => {}
                }
            }
            Event::End(e) => {
                text_of.clear();
                match e.name().as_ref() {
                    "measure" => bar += 1,
                    "note" => {
                        in_note = false;
                        let base = match step.as_str() {
                            "C" => 0,
                            "D" => 2,
                            "E" => 4,
                            "F" => 5,
                            "G" => 7,
                            "A" => 9,
                            "B" => 11,
                            _ => continue, // unpitched or broken note
                        };
                        if rest || grace {
                            continue;
                        }
                        if out.len() <= bar {
                            out.resize(bar + 1, Vec::new());
                        }
                        let midi = 12 * (octave + 1) + base + alter;
                        out[bar].push((midi, dur * 48 / divisions));
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// Reads `.musicxml` / `.xml`, or the main score inside a compressed `.mxl`.
pub(crate) fn read_score(path: &Path) -> Result<String, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    if path.extension().is_some_and(|e| e == "mxl") {
        let file = fs::File::open(path).map_err(|e| err(&e))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| err(&e))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| err(&e))?;
            let name = entry.name().map_err(|e| err(&e))?.to_string();
            if !name.starts_with("META-INF")
                && (name.ends_with(".xml") || name.ends_with(".musicxml"))
            {
                let mut s = String::new();
                entry.read_to_string(&mut s).map_err(|e| err(&e))?;
                return Ok(s);
            }
        }
        Err(format!("{}: no score inside", path.display()))
    } else {
        fs::read_to_string(path).map_err(|e| err(&e))
    }
}

/// Notes two bars have in common (as bags).
fn common(want: &[Note], have: &[Note]) -> usize {
    let mut left: HashMap<Note, usize> = HashMap::new();
    for n in have {
        *left.entry(*n).or_default() += 1;
    }
    want.iter()
        .filter(|n| {
            left.get_mut(*n)
                .filter(|c| **c > 0)
                .map(|c| *c -= 1)
                .is_some()
        })
        .count()
}

/// (correct notes, notes in the key, bars needing a fix, bars in the key).
/// Scanners often add or drop a bar (pickups, repeats), so bars are first lined up
/// (dynamic programming, most notes in common), then compared.
fn compare(key: &[Vec<Note>], got: &[Vec<Note>]) -> (usize, usize, usize, usize) {
    let (n, m) = (key.len(), got.len());
    let mut best = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let pair = common(&key[i], &got[j]) + best[i + 1][j + 1];
            best[i][j] = pair.max(best[i + 1][j]).max(best[i][j + 1]);
        }
    }
    let total = key.iter().map(Vec::len).sum();
    let (mut i, mut j, mut good_bars) = (0, 0, 0);
    while i < n && j < m {
        let c = common(&key[i], &got[j]);
        if best[i][j] == c + best[i + 1][j + 1] && (c > 0 || key[i].is_empty()) {
            if c == key[i].len() && c == got[j].len() {
                good_bars += 1;
            }
            (i, j) = (i + 1, j + 1);
        } else if best[i][j] == best[i + 1][j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (best[0][0], total, n - good_bars, n)
}

fn find(dir: &Path, piece: &str) -> Option<std::path::PathBuf> {
    ["mxl", "musicxml", "xml"]
        .iter()
        .map(|ext| dir.join(format!("{piece}.{ext}")))
        .find(|p| p.exists())
}

/// The scanner's bars for a piece: one file, or a folder of page files read in name order.
/// Nothing found means every note counts as missed.
fn scanned(engine: &Path, piece: &str) -> Result<Vec<Vec<Note>>, String> {
    if let Some(p) = find(engine, piece) {
        return bars(&read_score(&p)?);
    }
    let dir = engine.join(piece);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();
    let mut all = Vec::new();
    for f in files {
        all.extend(bars(&read_score(&f)?)?);
    }
    Ok(all)
}

/// Prints one table row per scanner and piece, then a total per scanner.
/// With `min_notes` (percent), fails if any scanner's total is below it.
pub fn accuracy(keys: &Path, results: &Path, min_notes: Option<f64>) -> Result<(), String> {
    let mut pieces: Vec<String> = fs::read_dir(keys)
        .map_err(|e| format!("{}: {e}", keys.display()))?
        .filter_map(|e| e.ok()?.path().file_stem()?.to_str().map(String::from))
        .collect();
    pieces.sort();
    pieces.dedup();
    let mut engines: Vec<_> = fs::read_dir(results)
        .map_err(|e| format!("{}: {e}", results.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    engines.sort();
    println!(
        "| Scanner | Piece | Correct notes | Bars needing fixes | Seconds per page | Cost per page |"
    );
    println!("|---|---|---|---|---|---|");
    for engine in engines {
        let name = engine
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().to_string());
        let times = fs::read_to_string(engine.join("times.csv")).unwrap_or_default();
        let (mut ok, mut total, mut bad, mut nbars, mut pages, mut secs) = (0, 0, 0, 0, 0.0, 0.0);
        for piece in &pieces {
            let Some(key_path) = find(keys, piece) else {
                continue;
            };
            let key = bars(&read_score(&key_path)?)?;
            let got = scanned(&engine, piece)?;
            let (o, t, b, n) = compare(&key, &got);
            let (p, s) = times
                .lines()
                .filter_map(|l| {
                    let f: Vec<_> = l.split(',').collect();
                    (f.first() == Some(&piece.as_str()))
                        .then(|| {
                            Some((
                                f.get(1)?.trim().parse::<f64>().ok()?,
                                f.get(2)?.trim().parse::<f64>().ok()?,
                            ))
                        })
                        .flatten()
                })
                .next()
                .unwrap_or((0.0, 0.0));
            println!(
                "| {name} | {piece} | {} | {} | {} | $0 |",
                pct(o, t),
                pct(b, n),
                per_page(s, p)
            );
            (ok, total, bad, nbars, pages, secs) =
                (ok + o, total + t, bad + b, nbars + n, pages + p, secs + s);
        }
        println!(
            "| **{name}** | **all** | **{}** | **{}** | **{}** | **$0** |",
            pct(ok, total),
            pct(bad, nbars),
            per_page(secs, pages)
        );
        if let Some(min) = min_notes {
            let got = if total == 0 {
                0.0
            } else {
                100.0 * ok as f64 / total as f64
            };
            if got < min {
                return Err(format!(
                    "{name}: {got:.1}% notes right, below the expected {min}%"
                ));
            }
        }
    }
    Ok(())
}

fn pct(a: usize, b: usize) -> String {
    if b == 0 {
        "-".into()
    } else {
        format!("{:.1}%", 100.0 * a as f64 / b as f64)
    }
}

fn per_page(secs: f64, pages: f64) -> String {
    if pages > 0.0 {
        format!("{:.1}", secs / pages)
    } else {
        "-".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = r#"<score-partwise><part id="P1">
<measure number="1"><attributes><divisions>2</divisions></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note>
<note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration></note>
<note><rest/><duration>2</duration></note>
<note><grace/><pitch><step>D</step><octave>4</octave></pitch></note>
</measure>
<measure number="2">
<note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration></note>
</measure></part></score-partwise>"#;

    #[test]
    fn reads_pitch_and_length_but_skips_rests_and_grace_notes() {
        let b = bars(KEY).unwrap();
        assert_eq!(b, vec![vec![(60, 48), (64, 48)], vec![(66, 96)]]);
    }

    #[test]
    fn counts_right_notes_and_bars_needing_fixes() {
        let key = bars(KEY).unwrap();
        assert_eq!(compare(&key, &key), (3, 3, 0, 2));
        let wrong = vec![vec![(60, 48), (64, 24)], vec![(66, 96), (70, 48)]];
        // bar 1: one wrong length; bar 2: right note plus an extra one
        assert_eq!(compare(&key, &wrong), (2, 3, 2, 2));
        assert_eq!(compare(&key, &[]), (0, 3, 2, 2));
        // an extra bar at the start (e.g. a pickup) must not shift every later bar
        let shifted = vec![vec![(50, 48)], key[0].clone(), key[1].clone()];
        assert_eq!(compare(&key, &shifted), (3, 3, 0, 2));
    }
}
