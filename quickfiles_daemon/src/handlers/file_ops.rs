use std::cell::Cell;
use std::path::PathBuf;
use quickfiles_core::files::FileOpError;
use quickfiles_core::protocol::{FileOp, RequestId, Response};
use quickfiles_core::storage::Storage;
use crate::jobs::Jobs;

/// Does every change in order, answering with the result of each and showing
/// the progress in `jobs`, file by file. The work goes on when `respond` fails:
/// the client may be gone, but the user still wants the files changed.
pub fn file_ops(id: RequestId, ops: Vec<FileOp>, storage: &impl Storage, jobs: &Jobs, respond: &(dyn Fn(Response) -> bool + Sync)) -> bool {
    let last = ops.len().saturating_sub(1);
    // Shown before counting: reading a big folder takes a while
    let progress = jobs.start(&ops);
    let sizes: Vec<u64> = ops.iter().map(|op| size(op, storage)).collect();
    if let Some(progress) = &progress {
        progress.set_total(sizes.iter().sum());
    }
    let mut done = 0;
    for (index, (op, size)) in ops.into_iter().zip(sizes).enumerate() {
        if let Some(progress) = &progress {
            progress.advance(done, &op);
        }
        let copied = Cell::new(0);
        let on_file_copied = || {
            copied.set(copied.get() + 1);
            // Files added since counting don't push the job past this change
            if let Some(progress) = &progress {
                progress.set_done(done + copied.get().min(size));
            }
        };
        let result = apply(&op, storage, &on_file_copied);
        done += size;
        if let Err(e) = &result {
            log::warn!("{op:?} failed: {e}");
        }
        respond(Response::FileOps { id, result, done: index == last });
    }
    true
}

/// How much the change weighs in the job: the files it copies, at least one.
fn size(op: &FileOp, storage: &impl Storage) -> u64 {
    let files = match op {
        FileOp::Copy { from, .. } => storage.count_files(from),
        FileOp::Move { from, to, .. } if !storage.moves_by_renaming(from, to) => storage.count_files(from),
        _ => 1,
    };
    files.max(1)
}

fn apply(op: &FileOp, storage: &impl Storage, on_file_copied: &dyn Fn()) -> Result<(), FileOpError> {
    match op {
        FileOp::Move { from, to, overwrite } => storage.move_item(from, to, *overwrite, on_file_copied),
        FileOp::Copy { from, to, overwrite } => storage.copy(from, to, *overwrite, on_file_copied),
        FileOp::Trash { path } => storage.trash(path),
        FileOp::Delete { path } => storage.delete(path),
        FileOp::Create { folder, fragments, is_dir } => {
            relative_path(fragments).and_then(|relative| storage.create_item(folder, &relative, *is_dir))
        }
    }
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
    use std::path::Path;
    use std::sync::Mutex;
    use quickfiles_core::storage::LocalFs;
    use super::*;

    #[test]
    fn goes_on_when_nobody_listens() {
        let dir = std::env::temp_dir().join(format!("quickfiles-file-ops-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ops: Vec<FileOp> = (0..3)
            .map(|i| {
                let from = dir.join(format!("{i}.txt"));
                fs::write(&from, "").unwrap();
                FileOp::Copy { from, to: dir.join(format!("{i}.copy")), overwrite: false }
            })
            .chain([FileOp::Delete { path: dir.join("missing") }])
            .collect();

        let answers = Mutex::new(Vec::new());
        let jobs = Jobs::default();
        file_ops(1, ops, &LocalFs, &jobs, &|response| {
            answers.lock().unwrap().push(response);
            false
        });

        for i in 0..3 {
            assert!(dir.join(format!("{i}.copy")).is_file());
        }
        assert!(jobs.snapshot().1.is_empty());
        let answers = answers.into_inner().unwrap();
        assert_eq!(answers.len(), 4);
        assert!(matches!(answers[3], Response::FileOps { id: 1, result: Err(_), done: true }));
        assert!(answers[..3].iter().all(|answer| matches!(answer, Response::FileOps { result: Ok(()), done: false, .. })));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_weighs_the_files_it_copies() {
        let dir = std::env::temp_dir().join(format!("quickfiles-file-ops-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = dir.join("folder");
        fs::create_dir_all(folder.join("inner")).unwrap();
        fs::create_dir_all(dir.join("empty")).unwrap();
        for file in ["a", "b", "inner/c"] {
            fs::write(folder.join(file), "").unwrap();
        }

        let copy = |from: &str| FileOp::Copy { from: dir.join(from), to: dir.join("copy"), overwrite: false };
        assert_eq!(size(&copy("folder"), &LocalFs), 3);
        assert_eq!(size(&copy("empty"), &LocalFs), 1);
        assert_eq!(size(&copy("folder/a"), &LocalFs), 1);
        // Renamed on the same disk: nothing to copy
        assert_eq!(size(&FileOp::Move { from: folder.clone(), to: dir.join("moved"), overwrite: false }, &LocalFs), 1);
        assert_eq!(size(&FileOp::Delete { path: folder }, &LocalFs), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    fn create(folder: &Path, fragments: &[&str], is_dir: bool) -> Result<(), FileOpError> {
        let fragments = fragments.iter().map(|f| f.to_string()).collect();
        apply(&FileOp::Create { folder: folder.to_path_buf(), fragments, is_dir }, &LocalFs, &|| {})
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
