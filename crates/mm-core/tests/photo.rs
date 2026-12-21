//! T2.4: page photos are checked before scanning. The fixture photos are made
//! from our own CC0 scores (drawn by Verovio), then blurred, darkened or shrunk.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::photo::{PhotoProblem, check};

fn photo(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../fixtures/photos/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn a_sharp_page_is_accepted() {
    assert_eq!(check(&photo("page-sharp.jpg")), vec![]);
}

#[test]
fn a_blurry_page_is_rejected_as_blurry() {
    assert_eq!(check(&photo("page-blurry.jpg")), vec![PhotoProblem::Blurry]);
}

#[test]
fn a_dark_page_is_rejected_as_too_dark() {
    assert!(check(&photo("page-dark.jpg")).contains(&PhotoProblem::TooDark));
}

#[test]
fn a_small_photo_is_rejected_as_too_small() {
    assert_eq!(
        check(&photo("page-small.jpg")),
        vec![PhotoProblem::TooSmall]
    );
}

#[test]
fn a_photo_is_judged_the_same_way_turned_sideways() {
    let img = image::load_from_memory(&photo("page-sharp.jpg"))
        .unwrap()
        .rotate90();
    let mut jpg = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut jpg),
        image::ImageFormat::Jpeg,
    )
    .unwrap();
    assert_eq!(check(&jpg), vec![]);
}
