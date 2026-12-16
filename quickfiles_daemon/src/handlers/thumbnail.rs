use std::path::Path;
use image::{ImageError, ImageReader, Limits};
use quickfiles_core::files::{FileOpError, THUMBNAIL_SIZE, Thumbnail, ThumbnailError};
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;
use quickfiles_platform::thumbnails;

/// About 50 megapixels in RGBA: bigger images would take too much memory to decode.
const MAX_DECODING_BYTES: u64 = 200 * 1024 * 1024;

pub fn thumbnail(id: RequestId, path: &Path, storage: &impl Storage) -> Response {
    Response::Thumbnail { id, result: thumbnails::thumbnail(path, || make_thumbnail(path, storage)) }
}

fn make_thumbnail(path: &Path, storage: &impl Storage) -> Result<Thumbnail, ThumbnailError> {
    let mut reader = ImageReader::new(storage.open_file(path)?)
        .with_guessed_format()
        .map_err(FileOpError::from)?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODING_BYTES);
    reader.limits(limits);
    let image = reader.decode().map_err(thumbnail_error)?;
    // Small images keep their size: `thumbnail` would also enlarge them
    let fits = image.width() <= THUMBNAIL_SIZE && image.height() <= THUMBNAIL_SIZE;
    let small = if fits { image } else { image.thumbnail(THUMBNAIL_SIZE, THUMBNAIL_SIZE) }.into_rgba8();
    Ok(Thumbnail { width: small.width(), height: small.height(), rgba: small.into_raw() })
}

fn thumbnail_error(e: ImageError) -> ThumbnailError {
    match e {
        ImageError::Unsupported(_) => ThumbnailError::UnsupportedFormat,
        ImageError::Limits(_) => ThumbnailError::TooLarge,
        ImageError::IoError(e) => FileOpError::from(e).into(),
        e => ThumbnailError::InvalidImage(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use image::RgbaImage;
    use quickfiles_core::storage::LocalFs;
    use super::*;

    #[test]
    fn large_images_shrink_and_small_ones_keep_their_size() {
        let dir = std::env::temp_dir().join(format!("quickfiles-thumbnail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let large = dir.join("large.png");
        let small = dir.join("small.png");
        let text = dir.join("text.txt");
        RgbaImage::new(THUMBNAIL_SIZE * 4, THUMBNAIL_SIZE * 2).save(&large).unwrap();
        RgbaImage::new(10, 20).save(&small).unwrap();
        fs::write(&text, "not an image").unwrap();

        let large = make_thumbnail(&large, &LocalFs).unwrap();
        assert_eq!((large.width, large.height), (THUMBNAIL_SIZE, THUMBNAIL_SIZE / 2));
        assert_eq!(large.rgba.len(), (large.width * large.height * 4) as usize);
        let small = make_thumbnail(&small, &LocalFs).unwrap();
        assert_eq!((small.width, small.height), (10, 20));
        assert_eq!(make_thumbnail(&text, &LocalFs), Err(ThumbnailError::UnsupportedFormat));
        assert_eq!(make_thumbnail(&dir.join("missing.png"), &LocalFs), Err(ThumbnailError::File(FileOpError::NotFound)));

        let _ = fs::remove_dir_all(&dir);
    }
}
