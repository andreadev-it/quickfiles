use std::path::PathBuf;

pub struct Tab {
    pub path: PathBuf
}

impl Tab {
    pub fn new(path: PathBuf) -> Self {
        Self { path: path }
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
