use std::fmt;
use std::path::PathBuf;

use crate::model::IssueId;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no threads store found (run 'th init')")]
    NoStore,
    #[error("THREADS_DIR is not a threads store: {}", .0.display())]
    BadThreadsDir(PathBuf),
    #[error("store already exists at {}", .0.display())]
    StoreExists(PathBuf),
    #[error("cannot create store at {}: {source}", .path.display())]
    CreateStore {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("store schema v{found} is newer than this th (v{supported})")]
    SchemaTooNew { found: usize, supported: usize },
    #[error("issue not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{kind} would create a cycle: {}", join_path(.path))]
    Cycle { kind: CycleKind, path: Vec<IssueId> },
    #[error("{id} is claimed by {owner}")]
    Claimed { id: IssueId, owner: String },
    #[error("{0} is closed")]
    Closed(IssueId),
    #[error("{0} is already closed")]
    AlreadyClosed(IssueId),
    #[error("{0} is not closed")]
    NotClosed(IssueId),
    #[error("could not generate a unique issue id")]
    IdsExhausted,
    #[error("line {line}: {source}")]
    Import { line: usize, source: Box<Self> },
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleKind {
    Dependency,
    Parent,
}

impl fmt::Display for CycleKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Self::Dependency => "dependency",
            Self::Parent => "parent",
        })
    }
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    #[must_use]
    pub fn at_line(self, line: usize) -> Self {
        Self::Import {
            line,
            source: Box::new(self),
        }
    }
}

fn join_path(path: &[IssueId]) -> String {
    path.iter()
        .map(IssueId::as_str)
        .collect::<Vec<_>>()
        .join(" -> ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_message_joins_path_with_arrows() {
        let path = ["th-aaaaa", "th-bbbbb", "th-aaaaa"].map(|id| id.parse().unwrap());
        let error = Error::Cycle {
            kind: CycleKind::Dependency,
            path: path.to_vec(),
        };
        assert_eq!(
            error.to_string(),
            "dependency would create a cycle: th-aaaaa -> th-bbbbb -> th-aaaaa"
        );
    }

    #[test]
    fn at_line_prefixes_line_number() {
        let error = Error::invalid("unknown status \"blocked\"").at_line(12);
        assert_eq!(error.to_string(), "line 12: unknown status \"blocked\"");
    }
}
