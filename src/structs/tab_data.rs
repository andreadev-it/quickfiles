use std::path::PathBuf;
use uuid::Uuid;

pub struct TabData {
    pub id: Uuid,
    pub path: Option<PathBuf>,
}

impl TabData {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            id: Uuid::new_v4(), 
            path
        }
    }
    
    pub fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }
    
    pub fn change_path(&mut self, new_path: PathBuf) {
        self.path = Some(new_path);
    }

    pub fn get_name(&self) -> String {
        if self.path.is_none() {
            return "New Tab".to_string()
        }
        
        let first_chars = self.path.clone()
            .unwrap()
            .components()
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
