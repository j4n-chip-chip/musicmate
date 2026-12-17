//! `mm-dsp`: placeholder crate created by task T0.1. Real code comes in later tasks.
#![forbid(unsafe_code)]

/// Returns the crate name. Placeholder so the crate has one tested function.
///
/// ```
/// assert_eq!(mm_dsp::name(), "mm-dsp");
/// ```
pub fn name() -> &'static str {
    "mm-dsp"
}

/// Test only: this must make clippy fail.
pub fn bad() -> u8 {
    "1".parse().unwrap()
}
#[cfg(test)]
mod tests {
    #[test]
    fn name_is_crate_name() {
        assert_eq!(super::name(), "mm-dsp");
    }
}
