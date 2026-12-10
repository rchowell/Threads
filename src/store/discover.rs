use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

pub const STORE_DIR_NAME: &str = ".threads";
pub const DB_FILE_NAME: &str = "threads.db";

/// §2.2. `threads_dir` is the non-empty `$THREADS_DIR`, already made absolute.
pub fn find_store_dir(cwd: &Path, threads_dir: Option<&Path>) -> Result<PathBuf> {
    match threads_dir {
        Some(dir) if has_database(dir) => Ok(dir.to_path_buf()),
        Some(dir) => Err(Error::BadThreadsDir(dir.to_path_buf())),
        None => cwd
            .ancestors()
            .map(|ancestor| ancestor.join(STORE_DIR_NAME))
            .find(|dir| has_database(dir))
            .ok_or(Error::NoStore),
    }
}

/// §5.1: `$THREADS_DIR`, else `<cwd>/.threads`.
pub fn init_dir(cwd: &Path, threads_dir: Option<&Path>) -> PathBuf {
    threads_dir.map_or_else(|| cwd.join(STORE_DIR_NAME), Path::to_path_buf)
}

pub fn has_database(dir: &Path) -> bool {
    dir.join(DB_FILE_NAME).is_file()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn make_store(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(DB_FILE_NAME), "").unwrap();
    }

    #[test]
    fn find_store_dir_walks_up_from_nested_directory() {
        let root = tempfile::tempdir().unwrap();
        let store = root.path().join(STORE_DIR_NAME);
        make_store(&store);
        let nested = root.path().join("a/b/c");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(find_store_dir(&nested, None).unwrap(), store);
    }

    #[test]
    fn find_store_dir_prefers_threads_dir_over_walk_up() {
        let root = tempfile::tempdir().unwrap();
        make_store(&root.path().join(STORE_DIR_NAME));
        let explicit = root.path().join("elsewhere");
        make_store(&explicit);
        assert_eq!(
            find_store_dir(root.path(), Some(&explicit)).unwrap(),
            explicit
        );
    }

    #[test]
    fn find_store_dir_rejects_threads_dir_without_database() {
        let root = tempfile::tempdir().unwrap();
        make_store(&root.path().join(STORE_DIR_NAME));
        let empty = root.path().join("empty");
        let error = find_store_dir(root.path(), Some(&empty)).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("THREADS_DIR is not a threads store: {}", empty.display())
        );
    }

    #[test]
    fn find_store_dir_fails_when_no_ancestor_has_store() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join(STORE_DIR_NAME)).unwrap();
        let error = find_store_dir(root.path(), None).unwrap_err();
        assert!(matches!(error, Error::NoStore));
    }

    #[test]
    fn init_dir_prefers_threads_dir() {
        let cwd = Path::new("/work");
        assert_eq!(init_dir(cwd, None), Path::new("/work/.threads"));
        assert_eq!(
            init_dir(cwd, Some(Path::new("/store"))),
            Path::new("/store")
        );
    }
}
