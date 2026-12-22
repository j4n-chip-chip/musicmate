//! T4.6: every key a page-turning pedal may send turns the page.

use mm_core::pages::turn;

#[test]
fn pedal_keys_go_through_a_piece_and_back() {
    for (next, back) in [
        ("PageDown", "PageUp"),
        ("ArrowRight", "ArrowLeft"),
        ("ArrowDown", "ArrowUp"),
        (" ", "Backspace"),
        ("Enter", "Backspace"),
    ] {
        let mut page = 0;
        for want in [1, 2, 3, 3, 3] {
            page = turn(next, page, 4).unwrap_or(page);
            assert_eq!(page, want, "{next}");
        }
        for want in [2, 1, 0, 0] {
            page = turn(back, page, 4).unwrap_or(page);
            assert_eq!(page, want, "{back}");
        }
    }
    assert_eq!((turn("End", 0, 4), turn("Home", 3, 4)), (Some(3), Some(0)));
    assert_eq!(turn("PageDown", 0, 0), None);
}
