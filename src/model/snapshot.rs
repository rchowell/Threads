use std::collections::BTreeMap;

use super::{Issue, IssueId, Status, Timestamp, Title};
use crate::error::{Error, Result};

const MAX_ID_ATTEMPTS: usize = 10;

/// Every issue in the store, keyed (and so iterated) by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    issues: BTreeMap<IssueId, Issue>,
}

/// Another issue as `th show` lists it: `th-x8k2m (open) Add CSV export` (§6.3).
#[derive(Debug, Clone)]
pub struct IssueRef {
    pub id: IssueId,
    pub status: Status,
    pub title: Title,
}

/// An issue plus the relations only `th show` displays (§6.3), each ordered by id.
#[derive(Debug, Clone)]
pub struct IssueDetail {
    pub issue: Issue,
    pub blocked_by: Vec<IssueRef>,
    pub blocks: Vec<IssueRef>,
    pub children: Vec<IssueRef>,
}

impl From<&Issue> for IssueRef {
    fn from(issue: &Issue) -> Self {
        Self {
            id: issue.id.clone(),
            status: issue.status,
            title: issue.title.clone(),
        }
    }
}

impl Snapshot {
    pub fn from_issues(issues: impl IntoIterator<Item = Issue>) -> Self {
        Self {
            issues: issues
                .into_iter()
                .map(|issue| (issue.id.clone(), issue))
                .collect(),
        }
    }

    pub fn issues(&self) -> impl Iterator<Item = &Issue> {
        self.issues.values()
    }

    pub fn get(&self, id: &IssueId) -> Option<&Issue> {
        self.issues.get(id)
    }

    pub fn require(&self, id: &IssueId) -> Result<&Issue> {
        self.get(id).ok_or_else(|| Error::NotFound(id.to_string()))
    }

    pub fn contains(&self, id: &IssueId) -> bool {
        self.issues.contains_key(id)
    }

    pub fn insert(&mut self, issue: Issue) -> Option<Issue> {
        self.issues.insert(issue.id.clone(), issue)
    }

    /// Applies `change` to a copy; only if the copy differs is it stored with
    /// `updated_at = now` (PLAN §11.4).
    pub fn modify(
        &mut self,
        id: &IssueId,
        now: Timestamp,
        change: impl FnOnce(&mut Issue) -> Result<()>,
    ) -> Result<&Issue> {
        let original = self.require(id)?;
        let mut changed = original.clone();
        change(&mut changed)?;
        if changed != *original {
            changed.updated_at = now;
            self.insert(changed);
        }
        self.require(id)
    }

    pub fn unique_id(&self, mut random: impl FnMut() -> Result<IssueId>) -> Result<IssueId> {
        for _ in 0..MAX_ID_ATTEMPTS {
            let id = random()?;
            if !self.contains(&id) {
                return Ok(id);
            }
        }
        Err(Error::IdsExhausted)
    }

    /// Issues that are new or differ from their version in `before`.
    pub fn changed_since<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = &'a Issue> {
        self.issues()
            .filter(move |issue| before.get(&issue.id) != Some(*issue))
    }

    /// §3.5: not closed, with at least one blocker that is not closed.
    pub fn is_blocked(&self, issue: &Issue) -> bool {
        !issue.is_closed()
            && issue
                .blocked_by
                .iter()
                .filter_map(|blocker| self.get(blocker))
                .any(|blocker| !blocker.is_closed())
    }

    pub fn detail(&self, id: &IssueId) -> Result<IssueDetail> {
        let issue = self.require(id)?;
        Ok(IssueDetail {
            blocked_by: issue
                .blocked_by
                .iter()
                .filter_map(|blocker| self.get(blocker))
                .map(IssueRef::from)
                .collect(),
            blocks: self.refs_where(|other| other.blocked_by.contains(id)),
            children: self.refs_where(|other| other.parent.as_ref() == Some(id)),
            issue: issue.clone(),
        })
    }

    fn refs_where(&self, predicate: impl Fn(&Issue) -> bool) -> Vec<IssueRef> {
        self.issues()
            .filter(|issue| predicate(issue))
            .map(IssueRef::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue};

    fn blocked_by(suffix: &str, blocker: &str) -> Issue {
        let mut dependent = issue(suffix);
        dependent.blocked_by.insert(id(blocker));
        dependent
    }

    fn with_status(mut target: Issue, status: Status) -> Issue {
        if status == Status::Closed {
            target.close(None, at(1)).unwrap();
        } else {
            target.status = status;
        }
        target
    }

    fn ids(refs: &[IssueRef]) -> Vec<&str> {
        refs.iter().map(|reference| reference.id.as_str()).collect()
    }

    #[test]
    fn require_reports_missing_id() {
        let error = Snapshot::default().require(&id("aaaaa")).unwrap_err();
        assert_eq!(error.to_string(), "issue not found: th-aaaaa");
    }

    #[test]
    fn is_blocked_depends_on_blocker_status() {
        for (status, expected) in [
            (Status::Open, true),
            (Status::InProgress, true),
            (Status::Closed, false),
        ] {
            let blocker = with_status(issue("bbbbb"), status);
            let snapshot = Snapshot::from_issues([blocked_by("aaaaa", "bbbbb"), blocker]);
            let dependent = snapshot.get(&id("aaaaa")).unwrap();
            assert_eq!(snapshot.is_blocked(dependent), expected, "blocker {status}");
        }
    }

    #[test]
    fn closed_issue_is_never_blocked() {
        let closed = with_status(blocked_by("aaaaa", "bbbbb"), Status::Closed);
        let snapshot = Snapshot::from_issues([closed.clone(), issue("bbbbb")]);
        assert!(!snapshot.is_blocked(&closed));
    }

    #[test]
    fn modify_touches_updated_at_only_on_change() {
        let mut snapshot = Snapshot::from_issues([issue("aaaaa")]);
        let unchanged = snapshot.modify(&id("aaaaa"), at(9), |_| Ok(())).unwrap();
        assert_eq!(unchanged.updated_at, at(0));
        let changed = snapshot
            .modify(&id("aaaaa"), at(9), |target| {
                target.description = "new".into();
                Ok(())
            })
            .unwrap();
        assert_eq!(changed.updated_at, at(9));
    }

    #[test]
    fn modify_keeps_original_when_change_fails() {
        let mut snapshot = Snapshot::from_issues([issue("aaaaa")]);
        let before = snapshot.clone();
        let result = snapshot.modify(&id("aaaaa"), at(9), |target| {
            target.description = "partial".into();
            target.reopen()
        });
        assert!(result.is_err());
        assert_eq!(snapshot, before);
    }

    #[test]
    fn changed_since_yields_new_and_modified_issues() {
        let before = Snapshot::from_issues([issue("aaaaa"), issue("bbbbb")]);
        let mut after = before.clone();
        after.insert(issue("ccccc"));
        after
            .modify(&id("bbbbb"), at(3), |target| target.close(None, at(3)))
            .unwrap();
        let changed: Vec<_> = after
            .changed_since(&before)
            .map(|issue| issue.id.as_str())
            .collect();
        assert_eq!(changed, ["th-bbbbb", "th-ccccc"]);
    }

    #[test]
    fn unique_id_retries_on_collision() {
        let snapshot = Snapshot::from_issues([issue("aaaaa")]);
        let mut candidates = [id("aaaaa"), id("bbbbb")].into_iter();
        let fresh = snapshot
            .unique_id(|| Ok(candidates.next().unwrap()))
            .unwrap();
        assert_eq!(fresh, id("bbbbb"));
    }

    #[test]
    fn unique_id_gives_up_after_ten_attempts() {
        let snapshot = Snapshot::from_issues([issue("aaaaa")]);
        let mut attempts = 0;
        let result = snapshot.unique_id(|| {
            attempts += 1;
            Ok(id("aaaaa"))
        });
        assert_eq!(
            result.unwrap_err().to_string(),
            "could not generate a unique issue id"
        );
        assert_eq!(attempts, 10);
    }

    #[test]
    fn detail_collects_relations_in_id_order() {
        let mut subject = blocked_by("mmmmm", "zzzzz");
        subject.blocked_by.insert(id("bbbbb"));
        let mut child = blocked_by("yyyyy", "mmmmm");
        child.parent = Some(id("mmmmm"));
        let snapshot = Snapshot::from_issues([
            subject,
            issue("bbbbb"),
            issue("zzzzz"),
            child,
            blocked_by("ccccc", "mmmmm"),
        ]);
        let detail = snapshot.detail(&id("mmmmm")).unwrap();
        assert_eq!(ids(&detail.blocked_by), ["th-bbbbb", "th-zzzzz"]);
        assert_eq!(ids(&detail.blocks), ["th-ccccc", "th-yyyyy"]);
        assert_eq!(ids(&detail.children), ["th-yyyyy"]);
        assert_eq!(detail.blocks[0].title.as_str(), "Issue ccccc");
    }
}
