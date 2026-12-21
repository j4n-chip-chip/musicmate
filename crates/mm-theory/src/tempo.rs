//! Italian tempo names (T1.7), from `content/tempo_names.toml`.

use serde::Deserialize;

const BUILT_IN: &str = include_str!("../../../content/tempo_names.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    tempo: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    from: u32,
}

/// The tempo names, slowest first, as (name, lowest BPM).
/// Empty if the built-in file is broken (a test makes sure it is not).
///
/// ```
/// let names = mm_theory::tempo_names();
/// assert_eq!(names[0].1, 20);
/// ```
pub fn tempo_names() -> Vec<(String, u32)> {
    toml::from_str::<File>(BUILT_IN)
        .map(|f| f.tempo.into_iter().map(|e| (e.name, e.from)).collect())
        .unwrap_or_default()
}

/// The Italian name for a tempo, like "Allegro" for 120 BPM.
///
/// ```
/// let names = mm_theory::tempo_names();
/// assert_eq!(mm_theory::tempo_name(&names, 120.0), Some("Allegro"));
/// assert_eq!(mm_theory::tempo_name(&names, 72.0), Some("Adagio"));
/// ```
pub fn tempo_name(names: &[(String, u32)], bpm: f64) -> Option<&str> {
    let bpm = bpm.round();
    names
        .iter()
        .rev()
        .find(|(_, from)| f64::from(*from) <= bpm)
        .map(|(name, _)| name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tempo_from_20_to_400_has_one_name() {
        let names = tempo_names();
        assert_eq!(names.len(), 11);
        assert!(
            names.windows(2).all(|w| w[0].1 < w[1].1),
            "slowest first, no overlap"
        );
        assert_eq!(names[0].1, 20);
        for bpm in 20..=400 {
            assert!(tempo_name(&names, f64::from(bpm)).is_some(), "{bpm}");
        }
        assert_eq!(tempo_name(&names, 19.0), None);
    }

    #[test]
    fn each_value_in_the_file() {
        let names = tempo_names();
        let at = |bpm: f64| tempo_name(&names, bpm).unwrap_or("");
        let expected = [
            (20.0, "Larghissimo"),
            (24.4, "Larghissimo"),
            (25.0, "Grave"),
            (40.0, "Largo"),
            (60.0, "Larghetto"),
            (66.0, "Adagio"),
            (76.0, "Andante"),
            (108.0, "Moderato"),
            (119.0, "Moderato"),
            (120.0, "Allegro"),
            (156.0, "Vivace"),
            (176.0, "Presto"),
            (200.0, "Prestissimo"),
            (400.0, "Prestissimo"),
        ];
        for (bpm, name) in expected {
            assert_eq!(at(bpm), name, "{bpm} BPM");
        }
    }
}
