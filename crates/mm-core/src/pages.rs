//! Turning pages with a Bluetooth pedal (T4.6). Pedals act as a keyboard;
//! which keys they send depends on the pedal's own setting.

/// The page to show after a key press, from 0. `None` if the key does
/// nothing here, also at the first and the last page. `key` is the web name
/// of the key, like "PageDown".
///
/// ```
/// use mm_core::pages::turn;
/// assert_eq!(turn("PageDown", 0, 3), Some(1));
/// assert_eq!(turn("PageDown", 2, 3), None); // the last page
/// assert_eq!(turn("ArrowLeft", 2, 3), Some(1));
/// assert_eq!(turn("a", 0, 3), None);
/// ```
pub fn turn(key: &str, page: usize, pages: usize) -> Option<usize> {
    match key {
        "PageDown" | "ArrowRight" | "ArrowDown" | " " | "Enter" => {
            Some(page + 1).filter(|p| *p < pages)
        }
        "PageUp" | "ArrowLeft" | "ArrowUp" | "Backspace" => page.checked_sub(1),
        "Home" => (page > 0).then_some(0),
        "End" => pages.checked_sub(1).filter(|p| *p > page),
        _ => None,
    }
}
