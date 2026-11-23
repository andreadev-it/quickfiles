use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use gpui::{App, Global, Hsla, hsla};
use serde::{Deserialize, Serialize};
use quickfiles_core::json::strip_comments;
use quickfiles_core::paths::themes_dir;

const THEME_EXTENSION: &str = "json";

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("the system has no configuration folder")]
    NoConfigDir,
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// The colors of the interface, read from a file of the themes folder.
/// Each color is a hex string ("#ff001a") or an object with h, s, l and a
/// from 0 to 1; the colors missing from the file keep the built-in ones.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    #[serde(with = "color")]
    pub background: Hsla,
    /// Bars, sidebar headers, text fields and key hints
    #[serde(with = "color")]
    pub panel_background: Hsla,
    /// Under the mouse, and the row under the cursor
    #[serde(with = "color")]
    pub hover_background: Hsla,
    #[serde(with = "color")]
    pub selected_background: Hsla,
    #[serde(with = "color")]
    pub cut_background: Hsla,
    #[serde(with = "color")]
    pub copied_background: Hsla,
    /// Behind the markers' letters
    #[serde(with = "color")]
    pub marker_background: Hsla,
    #[serde(with = "color")]
    pub text: Hsla,
    #[serde(with = "color")]
    pub text_muted: Hsla,
    /// The current folder in the breadcrumbs
    #[serde(with = "color")]
    pub text_highlighted: Hsla,
    #[serde(with = "color")]
    pub folder_text: Hsla,
    /// Around the characters matching a search
    #[serde(with = "color")]
    pub match_border: Hsla,
    /// The text cursor, and the border of a folder items are dragged over
    #[serde(with = "color")]
    pub cursor: Hsla,
    #[serde(with = "color")]
    pub border: Hsla,
    #[serde(with = "color")]
    pub warning: Hsla,
    #[serde(with = "color")]
    pub error: Hsla,
    #[serde(with = "color")]
    pub progress: Hsla,
}

impl Global for Theme {}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: hsla(0.0, 0.0, 0.15, 1.0),
            panel_background: hsla(0.0, 0.0, 0.1, 1.0),
            hover_background: hsla(0.0, 0.0, 0.13, 1.0),
            selected_background: hsla(0.6, 0.35, 0.25, 1.0),
            cut_background: hsla(0.0, 0.35, 0.25, 1.0),
            copied_background: hsla(0.15, 0.35, 0.25, 1.0),
            marker_background: hsla(0.0, 0.5, 0.35, 1.0),
            text: hsla(0.0, 0.0, 0.8, 1.0),
            text_muted: hsla(0.0, 0.0, 0.5, 1.0),
            text_highlighted: hsla(0.0, 0.0, 1.0, 1.0),
            folder_text: hsla(0.3, 1.0, 0.5, 1.0),
            match_border: hsla(0.15, 1.0, 0.5, 1.0),
            cursor: hsla(0.55, 1.0, 0.6, 1.0),
            border: hsla(0.0, 0.0, 0.3, 1.0),
            warning: hsla(0.11, 0.9, 0.55, 1.0),
            error: hsla(0.0, 0.7, 0.6, 1.0),
            progress: hsla(0.6, 0.5, 0.5, 1.0),
        }
    }
}

impl Theme {
    pub fn load(name: &str) -> Result<Self, ThemeError> {
        let path = theme_path(name).ok_or(ThemeError::NoConfigDir)?;
        let source = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&strip_comments(&source))?)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// The names of the theme files, sorted; none without the themes folder.
    pub fn names() -> Result<Vec<String>, ThemeError> {
        let dir = themes_dir().ok_or(ThemeError::NoConfigDir)?;
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut names = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == THEME_EXTENSION)
                && let Some(name) = path.file_stem()
            {
                names.push(name.to_string_lossy().into_owned());
            }
        }
        names.sort();
        Ok(names)
    }
}

fn theme_path(name: &str) -> Option<PathBuf> {
    themes_dir().map(|dir| dir.join(name).with_extension(THEME_EXTENSION))
}

pub trait ThemeExtension {
    fn theme(&self) -> &Theme;
    /// Replaces the theme and draws every window again with it.
    fn set_theme(&mut self, theme: Theme);
}

impl ThemeExtension for App {
    fn theme(&self) -> &Theme {
        // Panics without the global, but themes::init sets it before any window is opened
        self.global::<Theme>()
    }

    fn set_theme(&mut self, theme: Theme) {
        self.set_global(theme);
        self.refresh_windows();
    }
}

/// A color as written in a theme: a CSS hex string, or an hsla object.
mod color {
    use std::fmt;
    use gpui::{Hsla, Rgba};
    use serde::de::{self, MapAccess, Visitor, value::MapAccessDeserializer};
    use serde::{Deserialize, Deserializer, Serializer};

    /// As "#rrggbb", or "#rrggbbaa" when not opaque.
    pub fn serialize<S: Serializer>(color: &Hsla, serializer: S) -> Result<S::Ok, S::Error> {
        let Rgba { r, g, b, a } = Rgba::from(*color);
        let byte = |component: f32| (component * 255.0).round() as u8;
        let hex = if byte(a) == u8::MAX {
            format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b), byte(a))
        };
        serializer.serialize_str(&hex)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Hsla, D::Error> {
        deserializer.deserialize_any(ColorVisitor)
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct HslaFields {
        h: f32,
        s: f32,
        l: f32,
        a: f32,
    }

    struct ColorVisitor;

    impl<'de> Visitor<'de> for ColorVisitor {
        type Value = Hsla;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str(r##"a hex color like "#ff001a" or an object like { "h": 0.6, "s": 0.5, "l": 0.5, "a": 1.0 }"##)
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<Hsla, E> {
            Rgba::try_from(value).map(Hsla::from).map_err(E::custom)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Hsla, A::Error> {
            let HslaFields { h, s, l, a } = HslaFields::deserialize(MapAccessDeserializer::new(map))?;
            if [h, s, l, a].iter().any(|component| !(0.0..=1.0).contains(component)) {
                return Err(de::Error::custom("h, s, l and a go from 0 to 1"));
            }
            Ok(Hsla { h, s, l, a })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_as_hex_or_hsla() {
        let theme: Theme = serde_json::from_str(r##"{
            "text": "#ff0000",
            "border": { "h": 0.5, "s": 0.4, "l": 0.3, "a": 0.2 }
        }"##).unwrap();
        assert_eq!(theme.text, hsla(0.0, 1.0, 0.5, 1.0));
        assert_eq!(theme.border, hsla(0.5, 0.4, 0.3, 0.2));
        assert_eq!(theme.background, Theme::default().background);
    }

    #[test]
    fn hsla_out_of_range_is_refused() {
        let result = serde_json::from_str::<Theme>(r#"{ "text": { "h": 120, "s": 0.4, "l": 0.3, "a": 1 } }"#);
        assert!(result.is_err());
    }

    #[test]
    fn written_theme_reads_back_the_same_colors() {
        let written = serde_json::to_string(&Theme::default()).unwrap();
        let theme: Theme = serde_json::from_str(&written).unwrap();
        let close = |a: Hsla, b: Hsla| (a.l - b.l).abs() < 0.01 && (a.s - b.s).abs() < 0.02 && (a.a - b.a).abs() < 0.01;
        assert!(close(theme.background, Theme::default().background));
        assert!(close(theme.selected_background, Theme::default().selected_background));
    }
}
