//! The images of the icons, for the systems that give them in sizes of their own.

use image::RgbaImage;
use image::imageops::{FilterType, resize};
use quickfiles_core::files::Thumbnail;

/// `image`, reduced when needed to fit in a square of `side` pixels.
pub fn fit(image: &RgbaImage, side: u32) -> Thumbnail {
    let (width, height) = image.dimensions();
    let longest = width.max(height);
    if longest <= side {
        return Thumbnail { width, height, rgba: image.as_raw().clone() };
    }
    let scaled = |length: u32| (u64::from(length) * u64::from(side) / u64::from(longest)).max(1) as u32;
    // Weighted by their opacity, or the transparent pixels would leave a dark border
    let mut image = image.clone();
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        pixel.0 = [weighted(red, alpha), weighted(green, alpha), weighted(blue, alpha), alpha];
    }
    let mut reduced = resize(&image, scaled(width), scaled(height), FilterType::Triangle);
    for pixel in reduced.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        pixel.0 = [unweighted(red, alpha), unweighted(green, alpha), unweighted(blue, alpha), alpha];
    }
    Thumbnail { width: reduced.width(), height: reduced.height(), rgba: reduced.into_raw() }
}

fn weighted(color: u8, alpha: u8) -> u8 {
    (u16::from(color) * u16::from(alpha) / 255) as u8
}

fn unweighted(color: u8, alpha: u8) -> u8 {
    (u16::from(color) * 255).checked_div(u16::from(alpha)).unwrap_or(0).min(255) as u8
}

#[cfg(test)]
mod tests {
    use image::Rgba;
    use super::*;

    #[test]
    fn the_transparent_pixels_leave_no_border() {
        // White on the left, transparent black on the right: the pixel in the middle mixes them
        let image = RgbaImage::from_fn(6, 3, |x, _| if x < 3 { Rgba([255; 4]) } else { Rgba([0; 4]) });
        let icon = fit(&image, 3);
        assert_eq!((icon.width, icon.height), (3, 1));
        for pixel in icon.rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0) {
            assert!(pixel[..3].iter().all(|color| *color >= 250), "{pixel:?}");
        }
    }

    #[test]
    fn a_small_image_stays_as_it_is() {
        let image = RgbaImage::from_pixel(2, 1, Rgba([1, 2, 3, 4]));
        assert_eq!(fit(&image, 24), Thumbnail { width: 2, height: 1, rgba: vec![1, 2, 3, 4, 1, 2, 3, 4] });
    }
}
