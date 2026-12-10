use std::path::PathBuf;

use serde::Serialize;

use crate::model::{Issue, IssueDetail};

/// What a command produced, independent of output format.
#[expect(
    clippy::large_enum_variant,
    reason = "built once per process, so boxing would save nothing"
)]
#[derive(Debug)]
pub enum Output {
    /// Shaped by `--json`: text or a JSON document.
    Report(Report),
    /// JSONL whether or not `--json` is given (§5.14, PLAN §11.18).
    Exported(Vec<Issue>),
    /// The agents snippet, whether or not `--json` is given (PLAN §11.18).
    Snippet(&'static str),
}

#[derive(Debug)]
pub enum Report {
    Initialized(PathBuf),
    StorePath(PathBuf),
    Created(Issue),
    Listed(Vec<Issue>),
    Shown(Vec<IssueDetail>),
    Changed {
        message: String,
        issue: Issue,
    },
    ChangedEach {
        verb: &'static str,
        issues: Vec<Issue>,
    },
    Imported(ImportSummary),
}

impl From<Report> for Output {
    fn from(report: Report) -> Self {
        Self::Report(report)
    }
}

#[derive(Debug, Default, Serialize)]
pub struct ImportSummary {
    pub added: usize,
    pub updated: usize,
}
