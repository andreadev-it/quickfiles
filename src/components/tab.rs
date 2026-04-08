use std::path::PathBuf;

pub struct TabData {
    pub id: usize,
    pub path: PathBuf,
}

impl TabData {
    pub fn new(id: usize, path: PathBuf) -> Self {
        Self {
            id, 
            path,
        }
    }
    
    pub fn change_path(&mut self, new_path: PathBuf) {
        self.path = new_path;
    }

    pub fn get_name(&self) -> String {
        let first_chars = self.path.components()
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
