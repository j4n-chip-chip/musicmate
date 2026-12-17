//! `mm-transpose`: placeholder crate created by task T0.1. Real code comes in later tasks.
#![forbid(unsafe_code)]

/// Returns the crate name. Placeholder so the crate has one tested function.
///
/// ```
/// assert_eq!(mm_transpose::name(), "mm-transpose");
/// ```
pub fn name() -> &'static str {
    "mm-transpose"
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_is_crate_name() {
        assert_eq!(super::name(), "mm-transpose");
    }
}
