//! JSON documents (§6.2) and JSONL export (§5.14); always compact, one per line.

use std::path::Path;

use serde::Serialize;

use crate::error::Result;
use crate::model::Issue;
use crate::output::Report;

#[derive(Serialize)]
struct PathDocument<'a> {
    path: &'a Path,
}

pub fn repr_report(report: &Report) -> Result<String> {
    match report {
        Report::Initialized(path) | Report::StorePath(path) => repr_line(&PathDocument { path }),
        Report::Created(issue) | Report::Changed { issue, .. } => repr_line(issue),
        Report::Listed(issues) | Report::ChangedEach { issues, .. } => repr_line(issues),
        Report::Shown(details) => {
            let issues: Vec<&Issue> = details.iter().map(|detail| &detail.issue).collect();
            repr_line(&issues)
        }
        Report::Imported(summary) => repr_line(summary),
    }
}

pub fn repr_jsonl(issues: &[Issue]) -> Result<String> {
    issues.iter().map(repr_line).collect()
}

fn repr_line(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(value)? + "\n")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::IssueDetail;
    use crate::model::fixture::issue;
    use crate::output::ImportSummary;

    const ISSUE_AAAAA: &str = r#"{"id":"th-aaaaa","title":"Issue aaaaa","description":"","status":"open","type":"task","priority":2,"assignee":null,"parent":null,"labels":[],"blocked_by":[],"created_at":"2026-01-01T00:00:00.000000Z","updated_at":"2026-01-01T00:00:00.000000Z","closed_at":null,"close_reason":null,"comments":[]}"#;

    #[test]
    fn issue_repr_is_compact_single_line() {
        let repr = repr_report(&Report::Created(issue("aaaaa"))).unwrap();
        assert_eq!(repr, format!("{ISSUE_AAAAA}\n"));
    }

    #[test]
    fn shown_repr_lists_bare_issues_in_order() {
        let detail = IssueDetail {
            issue: issue("aaaaa"),
            blocked_by: Vec::new(),
            blocks: Vec::new(),
            children: Vec::new(),
        };
        let repr = repr_report(&Report::Shown(vec![detail.clone(), detail])).unwrap();
        assert_eq!(repr, format!("[{ISSUE_AAAAA},{ISSUE_AAAAA}]\n"));
    }

    #[test]
    fn path_and_summary_repr_as_objects() {
        let path = Report::StorePath(PathBuf::from("/work/.threads"));
        assert_eq!(
            repr_report(&path).unwrap(),
            "{\"path\":\"/work/.threads\"}\n"
        );
        let summary = Report::Imported(ImportSummary {
            added: 2,
            updated: 1,
        });
        assert_eq!(
            repr_report(&summary).unwrap(),
            "{\"added\":2,\"updated\":1}\n"
        );
    }

    #[test]
    fn empty_listing_repr_is_empty_array() {
        assert_eq!(repr_report(&Report::Listed(Vec::new())).unwrap(), "[]\n");
    }

    #[test]
    fn jsonl_puts_each_issue_on_its_own_terminated_line() {
        let repr = repr_jsonl(&[issue("aaaaa"), issue("aaaaa")]).unwrap();
        assert_eq!(repr, format!("{ISSUE_AAAAA}\n{ISSUE_AAAAA}\n"));
        assert_eq!(repr_jsonl(&[]).unwrap(), "");
    }
}
