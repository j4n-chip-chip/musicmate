//! Composer's Workshop questions (T4.2): find the mistake in two chords.

use crate::Topic;
use crate::prompt::Prompt;
use crate::question::Rng;
use crate::voices::{Problem, example};

const NOTHING: &str = "Nothing is wrong";
const FIFTHS: &str = "Parallel fifths";
const OCTAVES: &str = "Parallel octaves";
const RANGE: &str = "A voice sings too high or too low";
const CROSSED: &str = "Two voices are crossed";
const LEADING: &str = "The leading tone does not step up to the key note";

type Is = fn(&Problem) -> bool;

pub(crate) fn make(topic: Topic, rng: &mut Rng) -> Option<(Prompt, String, Vec<String>)> {
    let fifths: (&str, Option<Is>) = (FIFTHS, Some(|p| matches!(p, Problem::ParallelFifths(..))));
    let octaves: (&str, Option<Is>) =
        (OCTAVES, Some(|p| matches!(p, Problem::ParallelOctaves(..))));
    let range: (&str, Option<Is>) = (RANGE, Some(|p| matches!(p, Problem::OutOfRange(_))));
    let crossed: (&str, Option<Is>) = (CROSSED, Some(|p| matches!(p, Problem::Crossing(..))));
    let leading: (&str, Option<Is>) = (LEADING, Some(|p| matches!(p, Problem::LeadingTone(_))));
    let nothing = (NOTHING, None);
    let kinds = match topic {
        Topic::VoiceRanges => [range, crossed, nothing],
        Topic::LeadingTones => [leading, fifths, nothing],
        Topic::VoiceParallels => [fifths, octaves, nothing],
        _ => return None,
    };
    let (right, wish) = rng.pick(&kinds)?;
    let (key, chords) = example(rng, wish)?;
    let wrong = kinds.iter().map(|k| k.0.to_string()).collect();
    Some((Prompt::Voices { key, chords }, right.to_string(), wrong))
}
