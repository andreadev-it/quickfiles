use std::path::PathBuf;
use gpui::{App, Entity, AppContext};

pub struct TabData {
    pub id: usize,
    pub path: Entity<PathBuf>,
}

impl TabData {
    pub fn new(id: usize, path: PathBuf, cx: &mut App) -> Self {
        Self {
            id, 
            path: cx.new(|_| path),
        }
    }
    
    pub fn path(&self, cx: &App) -> PathBuf {
        self.path.read(cx).clone()
    }
    
    pub fn change_path(&mut self, new_path: PathBuf, cx: &mut App) {
        self.path.update(cx, |p, cx| {
            p.clone_from(&new_path);
            cx.notify();
        });
    }

    pub fn get_name(&self, cx: &App) -> String {
        let first_chars = self.path.read(cx).components()
            .map(|comp| comp
                .as_os_str()
                .to_str()
                .unwrap_or("?")
                .chars()
                .next()
                .unwrap() // A path component will always have at least one character
                .to_string()
            )
            .collect::<Vec<String>>();
        first_chars.join("/")
    }
}
