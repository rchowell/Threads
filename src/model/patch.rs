use super::{Issue, IssueId, IssueType, Label, Priority, Status, Title};
use crate::error::Result;

/// The field changes of one `th update` (§5.7).
#[derive(Debug, Default)]
pub struct IssuePatch {
    pub title: Option<Title>,
    pub description: Option<String>,
    pub status: Option<Status>,
    pub issue_type: Option<IssueType>,
    pub priority: Option<Priority>,
    /// Outer `None` keeps the assignee; `Some(None)` clears it.
    #[expect(clippy::option_option, reason = "keep vs. clear vs. set (PLAN §3.3)")]
    pub assignee: Option<Option<String>>,
    /// Outer `None` keeps the parent; `Some(None)` clears it.
    #[expect(clippy::option_option, reason = "keep vs. clear vs. set (PLAN §3.3)")]
    pub parent: Option<Option<IssueId>>,
    pub add_labels: Vec<Label>,
    pub remove_labels: Vec<Label>,
}

impl Issue {
    pub fn apply(&mut self, patch: &IssuePatch) -> Result<()> {
        if let Some(status) = patch.status {
            self.set_status(status)?;
        }
        self.apply_fields(patch);
        self.apply_labels(patch);
        Ok(())
    }

    fn apply_fields(&mut self, patch: &IssuePatch) {
        if let Some(title) = &patch.title {
            self.title.clone_from(title);
        }
        if let Some(description) = &patch.description {
            self.description.clone_from(description);
        }
        if let Some(issue_type) = patch.issue_type {
            self.issue_type = issue_type;
        }
        if let Some(priority) = patch.priority {
            self.priority = priority;
        }
        if let Some(assignee) = &patch.assignee {
            self.assignee.clone_from(assignee);
        }
        if let Some(parent) = &patch.parent {
            self.parent.clone_from(parent);
        }
    }

    fn apply_labels(&mut self, patch: &IssuePatch) {
        self.labels.extend(patch.add_labels.iter().cloned());
        for label in &patch.remove_labels {
            self.labels.remove(label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue, label};

    fn patched(patch: &IssuePatch) -> Issue {
        let mut target = issue("aaaaa");
        target.apply(patch).unwrap();
        target
    }

    #[test]
    fn empty_patch_changes_nothing() {
        assert_eq!(patched(&IssuePatch::default()), issue("aaaaa"));
    }

    #[test]
    fn apply_sets_each_scalar_field() {
        let patch = IssuePatch {
            title: Some("New title".parse().unwrap()),
            description: Some("details".into()),
            status: Some(Status::InProgress),
            issue_type: Some(IssueType::Bug),
            priority: Some(Priority::try_from(0).unwrap()),
            assignee: Some(Some("alice".into())),
            parent: Some(Some(id("bbbbb"))),
            ..IssuePatch::default()
        };
        let result = patched(&patch);
        assert_eq!(result.title.as_str(), "New title");
        assert_eq!(result.description, "details");
        assert_eq!(result.status, Status::InProgress);
        assert_eq!(result.issue_type, IssueType::Bug);
        assert_eq!(result.priority, Priority::try_from(0).unwrap());
        assert_eq!(result.assignee.as_deref(), Some("alice"));
        assert_eq!(result.parent, Some(id("bbbbb")));
    }

    #[test]
    fn apply_clears_assignee_and_parent() {
        let mut target = issue("aaaaa");
        target.assignee = Some("alice".into());
        target.parent = Some(id("bbbbb"));
        let patch = IssuePatch {
            assignee: Some(None),
            parent: Some(None),
            ..IssuePatch::default()
        };
        target.apply(&patch).unwrap();
        assert_eq!(target.assignee, None);
        assert_eq!(target.parent, None);
    }

    #[test]
    fn apply_adds_and_removes_labels_idempotently() {
        let mut target = issue("aaaaa");
        target.labels.insert(label("old"));
        let patch = IssuePatch {
            add_labels: vec![label("new"), label("new"), label("old")],
            remove_labels: vec![label("old"), label("absent")],
            ..IssuePatch::default()
        };
        target.apply(&patch).unwrap();
        let once = target.clone();
        target.apply(&patch).unwrap();
        assert_eq!(target, once);
        assert_eq!(
            target.labels.into_iter().collect::<Vec<_>>(),
            [label("new")]
        );
    }

    #[test]
    fn apply_rejects_status_change_on_closed_issue() {
        let mut target = issue("aaaaa");
        target.close(None, at(1)).unwrap();
        let patch = IssuePatch {
            status: Some(Status::Open),
            ..IssuePatch::default()
        };
        assert_eq!(
            target.apply(&patch).unwrap_err().to_string(),
            "th-aaaaa is closed"
        );
    }

    #[test]
    fn apply_edits_non_status_fields_on_closed_issue() {
        let mut target = issue("aaaaa");
        target.close(None, at(1)).unwrap();
        let patch = IssuePatch {
            description: Some("note".into()),
            ..IssuePatch::default()
        };
        target.apply(&patch).unwrap();
        assert_eq!(target.description, "note");
    }
}
