use super::{Issue, IssueId, IssueType, Label, Priority, Snapshot, Status};

/// Criteria shared by `list`, `ready`, and `search`; all combine with AND.
#[derive(Debug, Default)]
pub struct IssueFilter {
    /// Empty means any status.
    pub statuses: Vec<Status>,
    /// Empty means any type.
    pub types: Vec<IssueType>,
    /// Empty means any priority.
    pub priorities: Vec<Priority>,
    pub assignee: Option<String>,
    /// The issue must have all of these.
    pub labels: Vec<Label>,
    pub parent: Option<IssueId>,
    /// `Some(true)` keeps only blocked issues, `Some(false)` only unblocked ones.
    pub blocked: Option<bool>,
    /// Lowercase search needle (§5.6).
    pub text: Option<String>,
    /// 0 means unlimited.
    pub limit: usize,
}

impl IssueFilter {
    fn matches(&self, issue: &Issue, snapshot: &Snapshot) -> bool {
        allows(&self.statuses, &issue.status)
            && allows(&self.types, &issue.issue_type)
            && allows(&self.priorities, &issue.priority)
            && self
                .assignee
                .as_ref()
                .is_none_or(|wanted| issue.assignee.as_ref() == Some(wanted))
            && self.labels.iter().all(|label| issue.labels.contains(label))
            && self
                .parent
                .as_ref()
                .is_none_or(|wanted| issue.parent.as_ref() == Some(wanted))
            && self
                .blocked
                .is_none_or(|wanted| snapshot.is_blocked(issue) == wanted)
            && self
                .text
                .as_deref()
                .is_none_or(|needle| issue.mentions(needle))
    }

    const fn effective_limit(&self) -> usize {
        if self.limit == 0 {
            usize::MAX
        } else {
            self.limit
        }
    }
}

fn allows<T: PartialEq>(accepted: &[T], value: &T) -> bool {
    accepted.is_empty() || accepted.contains(value)
}

impl Snapshot {
    /// Matching issues in §3.6 order, truncated to the filter's limit.
    pub fn select(&self, filter: &IssueFilter) -> Vec<Issue> {
        let mut selected: Vec<&Issue> = self
            .issues()
            .filter(|issue| filter.matches(issue, self))
            .collect();
        selected.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
        selected
            .into_iter()
            .take(filter.effective_limit())
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue, label};

    fn select(issues: impl IntoIterator<Item = Issue>, filter: &IssueFilter) -> Vec<String> {
        let snapshot = Snapshot::from_issues(issues);
        snapshot
            .select(filter)
            .into_iter()
            .map(|issue| issue.id.to_string())
            .collect()
    }

    fn priority(value: u8) -> Priority {
        Priority::try_from(value).unwrap()
    }

    #[test]
    fn select_with_empty_filter_returns_everything() {
        let selected = select([issue("aaaaa"), issue("bbbbb")], &IssueFilter::default());
        assert_eq!(selected, ["th-aaaaa", "th-bbbbb"]);
    }

    #[test]
    fn select_filters_by_status_type_and_priority() {
        let mut started = issue("aaaaa");
        started.status = Status::InProgress;
        let mut bug = issue("bbbbb");
        bug.issue_type = IssueType::Bug;
        let mut urgent = issue("ccccc");
        urgent.priority = priority(0);
        let issues = [started, bug, urgent, issue("ddddd")];
        let by_status = IssueFilter {
            statuses: vec![Status::InProgress],
            ..Default::default()
        };
        let by_type = IssueFilter {
            types: vec![IssueType::Bug],
            ..Default::default()
        };
        let by_priority = IssueFilter {
            priorities: vec![priority(0)],
            ..Default::default()
        };
        assert_eq!(select(issues.clone(), &by_status), ["th-aaaaa"]);
        assert_eq!(select(issues.clone(), &by_type), ["th-bbbbb"]);
        assert_eq!(select(issues, &by_priority), ["th-ccccc"]);
    }

    #[test]
    fn select_filters_by_exact_assignee() {
        let mut assigned = issue("aaaaa");
        assigned.assignee = Some("alice".into());
        let mut other = issue("bbbbb");
        other.assignee = Some("alicia".into());
        let filter = IssueFilter {
            assignee: Some("alice".into()),
            ..Default::default()
        };
        assert_eq!(
            select([assigned, other, issue("ccccc")], &filter),
            ["th-aaaaa"]
        );
    }

    #[test]
    fn select_requires_every_label() {
        let mut both = issue("aaaaa");
        both.labels.extend([label("x"), label("y")]);
        let mut one = issue("bbbbb");
        one.labels.insert(label("x"));
        let filter = IssueFilter {
            labels: vec![label("x"), label("y")],
            ..Default::default()
        };
        assert_eq!(select([both, one], &filter), ["th-aaaaa"]);
    }

    #[test]
    fn select_filters_by_direct_parent() {
        let mut child = issue("bbbbb");
        child.parent = Some(id("aaaaa"));
        let mut grandchild = issue("ccccc");
        grandchild.parent = Some(id("bbbbb"));
        let filter = IssueFilter {
            parent: Some(id("aaaaa")),
            ..Default::default()
        };
        assert_eq!(
            select([issue("aaaaa"), child, grandchild], &filter),
            ["th-bbbbb"]
        );
    }

    #[test]
    fn select_filters_by_blocked_state() {
        let mut blocked = issue("aaaaa");
        blocked.blocked_by.insert(id("bbbbb"));
        let issues = [blocked, issue("bbbbb")];
        let only_blocked = IssueFilter {
            blocked: Some(true),
            ..Default::default()
        };
        let only_unblocked = IssueFilter {
            blocked: Some(false),
            ..Default::default()
        };
        assert_eq!(select(issues.clone(), &only_blocked), ["th-aaaaa"]);
        assert_eq!(select(issues, &only_unblocked), ["th-bbbbb"]);
    }

    #[test]
    fn select_filters_by_text() {
        let mut described = issue("aaaaa");
        described.description = "Mentions OAuth".into();
        let filter = IssueFilter {
            text: Some("oauth".into()),
            ..Default::default()
        };
        assert_eq!(select([described, issue("bbbbb")], &filter), ["th-aaaaa"]);
    }

    #[test]
    fn select_sorts_by_priority_then_creation_then_id() {
        let mut late_urgent = issue("zzzzz");
        late_urgent.priority = priority(1);
        late_urgent.created_at = at(9);
        let mut early_urgent = issue("yyyyy");
        early_urgent.priority = priority(1);
        early_urgent.created_at = at(1);
        let issues = [issue("bbbbb"), late_urgent, issue("aaaaa"), early_urgent];
        assert_eq!(
            select(issues, &IssueFilter::default()),
            ["th-yyyyy", "th-zzzzz", "th-aaaaa", "th-bbbbb"]
        );
    }

    #[test]
    fn select_limit_truncates_after_sorting_and_zero_means_all() {
        let issues = [issue("ccccc"), issue("aaaaa"), issue("bbbbb")];
        let limited = IssueFilter {
            limit: 2,
            ..Default::default()
        };
        assert_eq!(select(issues.clone(), &limited), ["th-aaaaa", "th-bbbbb"]);
        assert_eq!(select(issues, &IssueFilter::default()).len(), 3);
    }
}
