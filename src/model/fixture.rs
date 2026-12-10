//! Hand-built values shared by the model unit tests.

use std::collections::BTreeSet;

use super::{Issue, IssueId, IssueType, Label, NewIssue, Priority, Timestamp};

/// `id("aaaaa")` is `th-aaaaa`.
pub fn id(suffix: &str) -> IssueId {
    format!("{}{suffix}", IssueId::PREFIX).parse().unwrap()
}

/// A fixed instant `seconds` after 2026-01-01T00:00:00Z.
pub fn at(seconds: u32) -> Timestamp {
    format!("2026-01-01T00:{:02}:{:02}Z", seconds / 60, seconds % 60)
        .parse()
        .unwrap()
}

pub fn label(text: &str) -> Label {
    text.parse().unwrap()
}

/// An open task `th-{suffix}` titled `Issue {suffix}`, created at `at(0)`.
pub fn issue(suffix: &str) -> Issue {
    NewIssue {
        title: format!("Issue {suffix}").parse().unwrap(),
        description: String::new(),
        issue_type: IssueType::Task,
        priority: Priority::DEFAULT,
        assignee: None,
        parent: None,
        labels: BTreeSet::new(),
        blocked_by: BTreeSet::new(),
    }
    .into_issue(id(suffix), at(0))
}
