//! Review mode (T2.6): the bars to check in a scanned score, and fixing
//! the notes in them.

pub use mm_score::{Edit, NoteRef};
use mm_score::{Error, Score, bar_problems};

/// A bar that doesn't add up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// Part, from 0.
    pub part: usize,
    /// Measure in the part, from 0.
    pub measure: usize,
    /// The part's name.
    pub part_name: String,
    /// The printed bar number.
    pub number: String,
    /// Too many notes (`true`) or too few (`false`).
    pub too_long: bool,
}

/// Bars to check, in score order, without the `kept` ones.
///
/// ```
/// let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
/// <part id="P1"><measure number="7"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
/// <note><rest/><duration>3</duration></note></measure></part></score-partwise>"#;
/// let spots = mm_core::review::spots(xml, &[]).unwrap();
/// assert_eq!((spots[0].number.as_str(), spots[0].too_long), ("7", false));
/// assert!(mm_core::review::spots(xml, &[(0, 0)]).unwrap().is_empty());
/// ```
pub fn spots(xml: &str, kept: &[(usize, usize)]) -> Result<Vec<Spot>, Error> {
    let score = Score::from_musicxml(xml)?;
    let mut out: Vec<Spot> = Vec::new();
    for p in bar_problems(&score) {
        let known = out
            .last()
            .is_some_and(|s| (s.part, s.measure) == (p.part, p.measure));
        if known || kept.contains(&(p.part, p.measure)) {
            continue;
        }
        let part = score.parts.get(p.part);
        out.push(Spot {
            part: p.part,
            measure: p.measure,
            part_name: part.map(|x| x.name.clone()).unwrap_or_default(),
            number: part
                .and_then(|x| x.measures.get(p.measure))
                .map(|m| m.number.clone())
                .unwrap_or_default(),
            too_long: p.found.num * p.expected.den > p.expected.num * p.found.den,
        });
    }
    out.sort_by_key(|s| (s.measure, s.part));
    Ok(out)
}

/// The score with one note fixed.
///
/// ```
/// use mm_core::review::{Edit, fix};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let fixed = fix(&xml, "mm-0-0-0".parse().unwrap(), Edit::Up).unwrap();
/// assert!(fixed.contains("<step>D</step>"));
/// ```
pub fn fix(xml: &str, at: NoteRef, edit: Edit) -> Result<String, Error> {
    Ok(Score::from_musicxml(xml)?.edit(at, edit)?.to_musicxml())
}

/// The score with note ids, for drawing. See [`Score::to_musicxml_with_ids`].
///
/// ```
/// assert!(mm_core::review::to_draw("not music").is_err());
/// ```
pub fn to_draw(xml: &str) -> Result<String, Error> {
    Ok(Score::from_musicxml(xml)?.to_musicxml_with_ids())
}
