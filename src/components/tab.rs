use std::{fs::{self}, path::PathBuf};
use anyhow::Result;
use crate::structs::QuickItem;

pub struct Tab {
    pub path: PathBuf,
    pub items: Vec<QuickItem>
}

impl Tab {
    pub fn build(path: PathBuf) -> Result<Self> {
        let items = fs::read_dir(path.clone())?;
        let mut entries = items
            .map(|it| it.unwrap().into())
            .collect::<Vec<QuickItem>>();
            
        entries.sort();
        
        Ok(Self { path: path, items: entries })
    }

    pub fn get_name(&self) -> String {
        let first_chars = self.path.components()
            .filter(|comp| match comp {
                std::path::Component::Normal(_) => true,
                std::path::Component::Prefix(_) => true,
                _ => false
            })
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
