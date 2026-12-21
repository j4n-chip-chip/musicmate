//! Checks on a photo of a page before it is sent to be scanned (T2.4):
//! sharp enough, bright enough and big enough.
// shortcut: "whole page in view" is left to the camera's frame guide; a dark-edge test wrongly failed the owner's good photos (table around the page), so it needs a real page-corner finder first.

use image::{GrayImage, imageops::FilterType};

/// Measurements of one photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoStats {
    /// Width and height in pixels.
    pub size: (u32, u32),
    /// Variance of the Laplacian on a 1000-pixel copy: low means blurry.
    pub sharpness: f64,
    /// Average brightness, 0 (black) to 255 (white).
    pub light: f64,
}

/// What is wrong with a photo; empty means it is fine to scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoProblem {
    /// Not a picture we can open.
    Unreadable,
    /// Too small to read the notes.
    TooSmall,
    /// Blurry: hold still or tap to focus.
    Blurry,
    /// Too dark: find more light.
    TooDark,
}

/// Smallest short side, in pixels.
pub const MIN_SIDE: u32 = 900;
/// Below this the photo is too blurry. Chosen from the owner's 18 T0.6 phone
/// photos: the two blurry ones measured 109 and 156, the good ones 381 to 1066.
pub const MIN_SHARPNESS: f64 = 250.0;
/// Below this the photo is too dark (the owner's photos measured 106 to 159).
pub const MIN_LIGHT: f64 = 90.0;

/// Measure a photo (JPEG or PNG bytes).
pub fn measure(bytes: &[u8]) -> Option<PhotoStats> {
    let img = image::load_from_memory(bytes).ok()?;
    let size = (img.width(), img.height());
    let long = size.0.max(size.1).max(1);
    let scale = 1000.0 / f64::from(long);
    let (w, h) = (
        ((f64::from(size.0) * scale).round() as u32).max(3),
        ((f64::from(size.1) * scale).round() as u32).max(3),
    );
    let gray: GrayImage = image::imageops::resize(&img.to_luma8(), w, h, FilterType::Triangle);
    Some(PhotoStats {
        size,
        sharpness: laplacian_variance(&gray),
        light: gray.pixels().map(|p| f64::from(p.0[0])).sum::<f64>() / f64::from(w * h),
    })
}

fn laplacian_variance(g: &GrayImage) -> f64 {
    let (w, h) = g.dimensions();
    let px = |x: u32, y: u32| f64::from(g.get_pixel(x, y).0[0]);
    let mut values = Vec::with_capacity((w as usize) * (h as usize));
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            values.push(px(x - 1, y) + px(x + 1, y) + px(x, y - 1) + px(x, y + 1) - 4.0 * px(x, y));
        }
    }
    let n = values.len().max(1) as f64;
    let mean = values.iter().sum::<f64>() / n;
    values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n
}

/// Everything wrong with a photo, most important first.
///
/// ```
/// // A plain white picture: nothing on it is sharp, and it is small.
/// let mut png = Vec::new();
/// image::GrayImage::from_pixel(200, 200, image::Luma([255]))
///     .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
///     .unwrap();
/// use mm_core::photo::{check, PhotoProblem};
/// assert_eq!(check(&png), vec![PhotoProblem::TooSmall, PhotoProblem::Blurry]);
/// assert_eq!(check(b"not a photo"), vec![PhotoProblem::Unreadable]);
/// ```
pub fn check(bytes: &[u8]) -> Vec<PhotoProblem> {
    let Some(s) = measure(bytes) else {
        return vec![PhotoProblem::Unreadable];
    };
    let mut out = Vec::new();
    if s.size.0.min(s.size.1) < MIN_SIDE {
        out.push(PhotoProblem::TooSmall);
    }
    if s.sharpness < MIN_SHARPNESS {
        out.push(PhotoProblem::Blurry);
    }
    if s.light < MIN_LIGHT {
        out.push(PhotoProblem::TooDark);
    }
    out
}
