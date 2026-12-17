//! The icons of the applications: those of "hicolor", the theme every
//! application adds its icon to, then those outside the themes, without sizes.

use std::fs;
use std::path::{Path, PathBuf};
use quickfiles_core::files::Thumbnail;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use crate::icon_image::fit;

/// The folders with icons, each with the size of its images.
pub struct IconFolders(Vec<(Size, PathBuf)>);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    Pixels(u32),
    /// Drawings, good for any size
    Scalable,
    Unknown,
}

impl IconFolders {
    pub fn find(home: Option<&Path>, data_dirs: &[PathBuf]) -> Self {
        let roots = home.map(|home| home.join(".icons")).into_iter().chain(data_dirs.iter().map(|dir| dir.join("icons")));
        let roots: Vec<PathBuf> = roots.collect();
        let mut folders = Vec::new();
        for root in &roots {
            let Ok(sizes) = fs::read_dir(root.join("hicolor")) else { continue };
            folders.extend(sizes.flatten().filter_map(|entry| {
                Some((folder_size(entry.file_name().to_str()?)?, entry.path().join("apps")))
            }));
        }
        // Where the specification looks last: the roots of the themes themselves, and "pixmaps"
        let outside_themes = roots.into_iter().chain(data_dirs.iter().map(|dir| dir.join("pixmaps")));
        folders.extend(outside_themes.map(|folder| (Size::Unknown, folder)));
        Self(folders)
    }

    /// The icon with this name, or at this path, to fit in a square of `side` pixels.
    pub fn load(&self, icon: &str, side: u32) -> Option<Thumbnail> {
        if Path::new(icon).is_absolute() {
            return read(Path::new(icon), side);
        }
        // Some have an extension, which the specification doesn't want
        let name = ["png", "svg", "xpm"].iter().find_map(|extension| icon.strip_suffix(extension)?.strip_suffix('.')).unwrap_or(icon);
        let mut files: Vec<(Size, PathBuf)> = self.0.iter()
            .flat_map(|(size, folder)| ["svg", "png"].map(|extension| (*size, folder.join(format!("{name}.{extension}")))))
            .filter(|(_, path)| path.is_file())
            .collect();
        files.sort_by_key(|(size, _)| distance(*size, side));
        files.iter().find_map(|(_, path)| read(path, side))
    }
}

/// The size of a folder of the theme: "48x48", "48x48@2" with twice the pixels, "scalable".
fn folder_size(name: &str) -> Option<Size> {
    if name == "scalable" {
        return Some(Size::Scalable);
    }
    let (size, scale) = name.split_once('@').unwrap_or((name, "1"));
    let (width, _) = size.split_once('x')?;
    Some(Size::Pixels(width.parse::<u32>().ok()?.checked_mul(scale.parse().ok()?)?))
}

/// How far an image of this size is from the best one for `side`: that very
/// size, then a drawing, then what has to be reduced, and what is too small last.
fn distance(size: Size, side: u32) -> (u8, u32) {
    match size {
        Size::Pixels(pixels) if pixels == side => (0, 0),
        Size::Scalable => (1, 0),
        Size::Pixels(pixels) if pixels > side => (2, pixels - side),
        Size::Pixels(pixels) => (3, side - pixels),
        Size::Unknown => (4, 0),
    }
}

fn read(path: &Path, side: u32) -> Option<Thumbnail> {
    let bytes = fs::read(path).ok()?;
    if path.extension().is_some_and(|extension| extension == "svg" || extension == "svgz") {
        draw(&bytes, side)
    } else {
        Some(fit(&image::load_from_memory(&bytes).ok()?.into_rgba8(), side))
    }
}

/// Draws an SVG in the middle of a square.
fn draw(svg: &[u8], side: u32) -> Option<Thumbnail> {
    let tree = Tree::from_data(svg, &Options::default()).ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = side as f32 / width.max(height);
    let middle = |length: f32| (side as f32 - length * scale) / 2.0;
    let mut pixels = Pixmap::new(side, side)?;
    let transform = Transform::from_scale(scale, scale).post_translate(middle(width), middle(height));
    resvg::render(&tree, transform, &mut pixels.as_mut());
    let rgba = pixels.pixels().iter()
        .map(|pixel| pixel.demultiply())
        .flat_map(|color| [color.red(), color.green(), color.blue(), color.alpha()])
        .collect();
    Some(Thumbnail { width: side, height: side, rgba })
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};
    use super::*;

    #[test]
    fn the_folders_say_their_size() {
        assert_eq!(folder_size("48x48"), Some(Size::Pixels(48)));
        assert_eq!(folder_size("16x16@2"), Some(Size::Pixels(32)));
        assert_eq!(folder_size("scalable"), Some(Size::Scalable));
        assert_eq!(folder_size("symbolic"), None);
        assert_eq!(folder_size("index.theme"), None);
    }

    #[test]
    fn the_closest_size_is_the_best() {
        let mut sizes = [Size::Unknown, Size::Pixels(16), Size::Pixels(22), Size::Pixels(256), Size::Pixels(48), Size::Scalable, Size::Pixels(24)];
        sizes.sort_by_key(|size| distance(*size, 24));
        assert_eq!(sizes, [Size::Pixels(24), Size::Scalable, Size::Pixels(48), Size::Pixels(256), Size::Pixels(22), Size::Pixels(16), Size::Unknown]);
    }

    #[test]
    fn a_drawing_fills_the_square_in_its_middle() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#f00" fill-opacity="0.5"/></svg>"##;
        let icon = draw(svg, 4).unwrap();
        let pixel = |x: usize, y: usize| &icon.rgba[(y * 4 + x) * 4..][..4];
        assert_eq!((icon.width, icon.height), (4, 4));
        assert_eq!(pixel(0, 0), [0, 0, 0, 0]);
        assert_eq!(pixel(0, 1), [255, 0, 0, 128]);
        assert_eq!(pixel(3, 3), [0, 0, 0, 0]);
    }

    #[test]
    fn an_icon_is_found_by_name_and_by_path() {
        let dir = std::env::temp_dir().join(format!("quickfiles-icons-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let save = |path: &str, side: u32, red: u8| {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            RgbaImage::from_pixel(side, side, Rgba([red, 0, 0, 255])).save(path).unwrap();
        };
        save("icons/hicolor/16x16/apps/app.png", 16, 1);
        save("icons/hicolor/64x64/apps/app.png", 64, 2);
        save("pixmaps/old.png", 32, 3);
        save("icons/loose.png", 32, 4);
        fs::write(dir.join("icons/hicolor/16x16/apps/broken.png"), "not an image").unwrap();

        let folders = IconFolders::find(None, std::slice::from_ref(&dir));
        let loaded = |icon: &str| folders.load(icon, 24).map(|icon| (icon.width, icon.rgba[0]));
        assert_eq!(loaded("app"), Some((24, 2)));
        assert_eq!(loaded("old.png"), Some((24, 3)));
        assert_eq!(loaded("loose"), Some((24, 4)));
        assert_eq!(loaded(dir.join("pixmaps/old.png").to_str().unwrap()), Some((24, 3)));
        assert_eq!(loaded("broken"), None);
        assert_eq!(loaded("missing"), None);

        let _ = fs::remove_dir_all(&dir);
    }
}
