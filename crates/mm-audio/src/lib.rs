//! `mm-audio`: placeholder crate created by task T0.1. Real code comes in later tasks.
// No forbid(unsafe_code) here: platform audio APIs may need it (AGENTS.md rule 8).

/// Returns the crate name. Placeholder so the crate has one tested function.
///
/// ```
/// assert_eq!(mm_audio::name(), "mm-audio");
/// ```
pub fn name() -> &'static str {
    "mm-audio"
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_is_crate_name() {
        assert_eq!(super::name(), "mm-audio");
    }
}
