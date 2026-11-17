use anyhow::{anyhow, Result};
use gpui::AssetSource;
use rust_embed::RustEmbed;

#[derive(RustEmbed, Debug)]
#[folder = "../assets"]
#[include = "icons/**/*"]
#[include = "keymaps/**/*"]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        log::debug!("Loading asset {}", path);
        Self::get(path)
            .map(|f| Some(f.data))
            .ok_or_else(|| anyhow!("Could not find asset at path {}", path))
    }

    fn list(&self, path: &str) -> Result<Vec<gpui::SharedString>> {
        Ok(Self::iter()
            .filter_map(|p| {
                if p.starts_with(path) {
                    Some(p.into())
                } else {
                    None
                }
            })
            .collect())
    }
}
