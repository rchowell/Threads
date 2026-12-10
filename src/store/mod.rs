pub mod discover;
mod load;
mod save;
mod schema;

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use crate::error::{Error, Result};
use crate::model::Snapshot;

const GITIGNORE_FILE_NAME: &str = ".gitignore";
const GITIGNORE_CONTENTS: &str = "*\n";

#[derive(Debug)]
pub struct Store {
    conn: Connection,
}

impl Store {
    /// §5.1: creates `dir` (with parents), the database, its schema, and `.gitignore`.
    pub fn init(dir: &Path) -> Result<Self> {
        if discover::has_database(dir) {
            return Err(Error::StoreExists(dir.to_path_buf()));
        }
        create_dir(dir).map_err(|source| Error::CreateStore {
            path: dir.to_path_buf(),
            source,
        })?;
        Self::connect(dir, OpenFlags::default())
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let flags = OpenFlags::default() - OpenFlags::SQLITE_OPEN_CREATE;
        Self::connect(dir, flags)
    }

    /// One deferred transaction, so every query sees the same state.
    pub fn read(&mut self) -> Result<Snapshot> {
        let tx = self.conn.transaction()?;
        let snapshot = load::load_snapshot(&tx)?;
        tx.commit()?;
        Ok(snapshot)
    }

    /// Unit of work: under `BEGIN IMMEDIATE`, loads every issue, lets `f` change the
    /// snapshot, and saves the issues that changed. Any error from `f` rolls back.
    pub fn write<T>(&mut self, f: impl FnOnce(&mut Snapshot) -> Result<T>) -> Result<T> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.pragma_update(None, "defer_foreign_keys", true)?;
        let before = load::load_snapshot(&tx)?;
        let mut after = before.clone();
        let value = f(&mut after)?;
        for issue in after.changed_since(&before) {
            save::save_issue(&tx, issue)?;
        }
        tx.commit()?;
        Ok(value)
    }

    fn connect(dir: &Path, flags: OpenFlags) -> Result<Self> {
        let mut conn = Connection::open_with_flags(dir.join(discover::DB_FILE_NAME), flags)?;
        schema::configure(&conn)?;
        schema::migrate(&mut conn)?;
        Ok(Self { conn })
    }
}

fn create_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join(GITIGNORE_FILE_NAME), GITIGNORE_CONTENTS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue, label};
    use crate::model::{Comment, Issue};

    fn fresh_store() -> (tempfile::TempDir, Store) {
        let root = tempfile::tempdir().unwrap();
        let store = Store::init(root.path()).unwrap();
        (root, store)
    }

    fn comment(body: &str, seconds: u32) -> Comment {
        Comment::new("alice".into(), body.into(), at(seconds)).unwrap()
    }

    /// A closed issue using every field, plus the blocker and parent it points at.
    fn populated() -> Vec<Issue> {
        let mut subject = issue("aaaaa");
        subject.description = "details".into();
        subject.assignee = Some("alice".into());
        subject.parent = Some(id("bbbbb"));
        subject.labels = [label("x"), label("y")].into();
        subject.blocked_by.insert(id("bbbbb"));
        subject.comments = vec![comment("first", 1), comment("second", 2)];
        subject.close(Some("done".into()), at(3)).unwrap();
        vec![subject, issue("bbbbb")]
    }

    fn save_all(store: &mut Store, issues: Vec<Issue>) {
        store
            .write(|snapshot| {
                for issue in issues {
                    snapshot.insert(issue);
                }
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn init_creates_database_and_gitignore() {
        let (root, _store) = fresh_store();
        assert!(root.path().join(discover::DB_FILE_NAME).is_file());
        let gitignore = fs::read_to_string(root.path().join(GITIGNORE_FILE_NAME)).unwrap();
        assert_eq!(gitignore, "*\n");
    }

    #[test]
    fn init_fails_when_database_exists() {
        let (root, _store) = fresh_store();
        let error = Store::init(root.path()).unwrap_err();
        assert!(matches!(error, Error::StoreExists(dir) if dir == root.path()));
    }

    #[test]
    fn init_names_path_when_directory_cannot_be_created() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("file");
        fs::write(&file, "").unwrap();
        let message = Store::init(&file).unwrap_err().to_string();
        let prefix = format!("cannot create store at {}: ", file.display());
        assert!(message.starts_with(&prefix), "{message}");
    }

    #[test]
    fn open_reads_initialized_store() {
        let (root, _store) = fresh_store();
        let mut reopened = Store::open(root.path()).unwrap();
        assert_eq!(reopened.read().unwrap(), Snapshot::default());
    }

    #[test]
    fn open_fails_without_database() {
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(Store::open(root.path()), Err(Error::Db(_))));
        assert!(!discover::has_database(root.path()));
    }

    #[test]
    fn write_then_read_round_trips_every_field() {
        let (_root, mut store) = fresh_store();
        save_all(&mut store, populated());
        assert_eq!(store.read().unwrap(), Snapshot::from_issues(populated()));
    }

    #[test]
    fn write_replaces_labels_deps_and_comments() {
        let (_root, mut store) = fresh_store();
        save_all(&mut store, populated());
        let mut changed = populated().remove(0);
        changed.labels = [label("z")].into();
        changed.blocked_by.clear();
        changed.comments = vec![comment("only", 4)];
        save_all(&mut store, vec![changed.clone()]);
        assert_eq!(store.read().unwrap().get(&id("aaaaa")), Some(&changed));
    }

    #[test]
    fn write_rolls_back_when_closure_fails() {
        let (_root, mut store) = fresh_store();
        let result: Result<()> = store.write(|snapshot| {
            snapshot.insert(issue("aaaaa"));
            Err(Error::invalid("stop"))
        });
        assert!(result.is_err());
        assert_eq!(store.read().unwrap(), Snapshot::default());
    }

    #[test]
    fn open_rejects_newer_schema() {
        let (root, store) = fresh_store();
        store.conn.pragma_update(None, "user_version", 2).unwrap();
        let error = Store::open(root.path()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "store schema v2 is newer than this th (v1)"
        );
    }
}
