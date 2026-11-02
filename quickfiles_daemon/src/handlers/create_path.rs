use std::path::{Path, PathBuf};
use quickfiles_core::files::FileOpError;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn create_path(id: RequestId, folder: &Path, fragments: &[String], is_dir: bool, storage: &impl Storage) -> Response {
    let result = relative_path(fragments).and_then(|relative| storage.create_item(folder, &relative, is_dir));
    Response::FileOp { id, result }
}

/// The fragments joined, if each one is a plain name: nothing may leave the folder.
fn relative_path(fragments: &[String]) -> Result<PathBuf, FileOpError> {
    if fragments.is_empty() {
        return Err(FileOpError::InvalidName(String::new()));
    }
    for fragment in fragments {
        let is_valid = !fragment.is_empty()
            && fragment != "."
            && fragment != ".."
            && !fragment.contains(std::path::is_separator)
            && !fragment.contains('\0');
        if !is_valid {
            return Err(FileOpError::InvalidName(fragment.clone()));
        }
    }
    Ok(fragments.iter().collect())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use quickfiles_core::storage::LocalFs;
    use super::*;

    fn create(folder: &Path, fragments: &[&str], is_dir: bool) -> Result<(), FileOpError> {
        let fragments: Vec<String> = fragments.iter().map(|f| f.to_string()).collect();
        match create_path(0, folder, &fragments, is_dir, &LocalFs) {
            Response::FileOp { result, .. } => result,
            _ => unreachable!("create_path always answers with FileOp"),
        }
    }

    #[test]
    fn creates_files_and_folders_with_their_parents() {
        let dir = std::env::temp_dir().join(format!("quickfiles-create-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        create(&dir, &["folder"], true).unwrap();
        create(&dir, &["parent", "child"], true).unwrap();
        create(&dir, &["nuovo.txt"], false).unwrap();
        create(&dir, &["parent", "file"], false).unwrap();
        assert!(dir.join("folder").is_dir());
        assert!(dir.join("parent/child").is_dir());
        assert!(dir.join("nuovo.txt").is_file());
        assert!(dir.join("parent/file").is_file());
        assert_eq!(create(&dir, &["nuovo.txt"], true), Err(FileOpError::AlreadyExists));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_fragments_leaving_the_folder() {
        let folder = Path::new("/nonexistent");
        for fragments in [&[][..], &[""], &["."], &[".."], &["a", "..", "b"], &["a/b"], &["/abs"]] {
            assert!(matches!(create(folder, fragments, false), Err(FileOpError::InvalidName(_))), "{fragments:?}");
        }
    }
}
