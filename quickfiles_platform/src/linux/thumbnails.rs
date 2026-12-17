//! The thumbnails shared by the file managers of Linux and BSD, saved as the
//! freedesktop thumbnail specification says.

use std::error::Error;
use std::fmt::Write as _;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{BufWriter, Cursor};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use image::ImageFormat;
use md5::{Digest, Md5};
use quickfiles_core::files::{THUMBNAIL_SIZE, Thumbnail, ThumbnailError};

const SIZE_FOLDER: &str = "x-large";
const _: () = assert!(THUMBNAIL_SIZE == 512, "SIZE_FOLDER must be the one of THUMBNAIL_SIZE");

const URI_KEY: &str = "Thumb::URI";
const MTIME_KEY: &str = "Thumb::MTime";

/// The saved thumbnail of `path`, or the one `make` creates, which is then saved.
pub fn thumbnail(path: &Path, make: impl FnOnce() -> Result<Thumbnail, ThumbnailError>) -> Result<Thumbnail, ThumbnailError> {
    let Some(entry) = cache_root().and_then(|root| Entry::new(path, &root)) else {
        return make();
    };
    if let Some(thumbnail) = entry.read() {
        return Ok(thumbnail);
    }
    let thumbnail = make()?;
    if let Err(e) = entry.write(&thumbnail) {
        log::warn!("Could not save the thumbnail of {}: {e}", path.display());
    }
    Ok(thumbnail)
}

fn cache_root() -> Option<PathBuf> {
    let xdg_cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    let cache = xdg_cache.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(cache.join("thumbnails"))
}

/// The place of a file's thumbnail, and what identifies the version of the file it shows.
struct Entry {
    uri: String,
    mtime: String,
    file: PathBuf,
}

impl Entry {
    /// None for a file whose modification time can't be read.
    fn new(path: &Path, cache_root: &Path) -> Option<Self> {
        let path = std::path::absolute(path).ok()?;
        let modified = fs::metadata(&path).ok()?.modified().ok()?;
        let mtime = modified.duration_since(UNIX_EPOCH).ok()?.as_secs().to_string();
        let uri = file_uri(&path);
        let name = format!("{}.png", hex(&Md5::digest(uri.as_bytes())));
        Some(Self { file: cache_root.join(SIZE_FOLDER).join(name), uri, mtime })
    }

    /// The saved thumbnail, if it shows this version of the file.
    fn read(&self) -> Option<Thumbnail> {
        let bytes = fs::read(&self.file).ok()?;
        let reader = png::Decoder::new(Cursor::new(&bytes)).read_info().ok()?;
        let texts = &reader.info().uncompressed_latin1_text;
        let text = |key: &str| texts.iter().find(|chunk| chunk.keyword == key).map(|chunk| chunk.text.as_str());
        if text(URI_KEY) != Some(&self.uri) || text(MTIME_KEY) != Some(&self.mtime) {
            return None;
        }
        // Other programs may have saved it with another color type
        let image = image::load_from_memory_with_format(&bytes, ImageFormat::Png).ok()?.into_rgba8();
        Some(Thumbnail { width: image.width(), height: image.height(), rgba: image.into_raw() })
    }

    fn write(&self, thumbnail: &Thumbnail) -> Result<(), Box<dyn Error>> {
        // The specification asks that only the user can see the thumbnails, as they show the content of the files
        let Some(folder) = self.file.parent() else {
            return Err("the thumbnail has no folder".into());
        };
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        // Written aside and then renamed, so that other programs never read half a thumbnail
        let temp = self.file.with_extension(format!("{}.tmp", std::process::id()));
        let result = self.write_png(&temp, thumbnail).and_then(|()| Ok(fs::rename(&temp, &self.file)?));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    fn write_png(&self, to: &Path, thumbnail: &Thumbnail) -> Result<(), Box<dyn Error>> {
        let file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(to)?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), thumbnail.width, thumbnail.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.add_text_chunk(URI_KEY.to_string(), self.uri.clone())?;
        encoder.add_text_chunk(MTIME_KEY.to_string(), self.mtime.clone())?;
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&thumbnail.rgba)?;
        writer.finish()?;
        Ok(())
    }
}

/// The `file://` URI of an absolute path, escaped like GLib does: its md5 must
/// be the one other programs compute.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()/:@&=+$,".contains(&byte) {
            uri.push(byte as char);
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, SystemTime};
    use super::*;

    #[test]
    fn names_are_the_ones_of_the_specification() {
        let uri = file_uri(Path::new("/home/jens/photos/me.png"));
        assert_eq!(uri, "file:///home/jens/photos/me.png");
        assert_eq!(hex(&Md5::digest(uri.as_bytes())), "c6ee772d9e49320e97ec29a7eb5b1697");
        assert_eq!(file_uri(Path::new("/a b/c%d#e?.png")), "file:///a%20b/c%25d%23e%3F.png");
    }

    #[test]
    fn a_saved_thumbnail_is_read_back_until_the_file_changes() {
        let dir = std::env::temp_dir().join(format!("quickfiles-thumbnail-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let image = dir.join("image.png");
        fs::write(&image, "").unwrap();
        let thumbnail = Thumbnail { width: 2, height: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] };

        let entry = Entry::new(&image, &dir.join("cache")).unwrap();
        assert_eq!(entry.read(), None);
        entry.write(&thumbnail).unwrap();
        assert_eq!(entry.read(), Some(thumbnail.clone()));

        let later = SystemTime::now() + Duration::from_secs(10);
        File::options().write(true).open(&image).unwrap().set_modified(later).unwrap();
        assert_eq!(Entry::new(&image, &dir.join("cache")).unwrap().read(), None);

        let _ = fs::remove_dir_all(&dir);
    }

}
