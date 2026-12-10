use super::{Issue, Status, Timestamp};
use crate::error::{Error, Result};

impl Issue {
    pub fn close(&mut self, reason: Option<String>, now: Timestamp) -> Result<()> {
        if self.is_closed() {
            return Err(Error::AlreadyClosed(self.id.clone()));
        }
        self.status = Status::Closed;
        self.closed_at = Some(now);
        self.close_reason = reason;
        Ok(())
    }

    pub fn reopen(&mut self) -> Result<()> {
        if !self.is_closed() {
            return Err(Error::NotClosed(self.id.clone()));
        }
        self.status = Status::Open;
        self.closed_at = None;
        self.close_reason = None;
        Ok(())
    }

    /// §5.7 `--claim`; holding the claim already leaves the issue unchanged (PLAN §11.6).
    pub fn claim(&mut self, actor: &str) -> Result<()> {
        self.check_not_closed()?;
        if let Some(owner) = self.assignee.as_ref().filter(|owner| *owner != actor) {
            return Err(Error::Claimed {
                id: self.id.clone(),
                owner: owner.clone(),
            });
        }
        self.assignee = Some(actor.to_owned());
        self.status = Status::InProgress;
        Ok(())
    }

    /// Closing goes through `close`, and a closed issue changes status only by `reopen`
    /// (PLAN §11.1, §11.3).
    pub fn set_status(&mut self, status: Status) -> Result<()> {
        if status == Status::Closed {
            return Err(Error::invalid("use 'th close' to close an issue"));
        }
        self.check_not_closed()?;
        self.status = status;
        Ok(())
    }

    fn check_not_closed(&self) -> Result<()> {
        if self.is_closed() {
            Err(Error::Closed(self.id.clone()))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, issue};

    fn closed_issue() -> Issue {
        let mut closed = issue("aaaaa");
        closed.close(Some("done".into()), at(5)).unwrap();
        closed
    }

    #[test]
    fn close_sets_status_time_and_reason() {
        let closed = closed_issue();
        assert_eq!(closed.status, Status::Closed);
        assert_eq!(closed.closed_at, Some(at(5)));
        assert_eq!(closed.close_reason.as_deref(), Some("done"));
        assert!(closed.check_invariants().is_ok());
    }

    #[test]
    fn close_fails_when_already_closed() {
        let error = closed_issue().close(None, at(6)).unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa is already closed");
    }

    #[test]
    fn reopen_clears_close_fields() {
        let mut reopened = closed_issue();
        reopened.reopen().unwrap();
        assert_eq!(reopened.status, Status::Open);
        assert_eq!(reopened.closed_at, None);
        assert_eq!(reopened.close_reason, None);
    }

    #[test]
    fn reopen_fails_when_not_closed() {
        let error = issue("aaaaa").reopen().unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa is not closed");
    }

    #[test]
    fn claim_assigns_actor_and_starts_progress() {
        let mut claimed = issue("aaaaa");
        claimed.claim("alice").unwrap();
        assert_eq!(claimed.assignee.as_deref(), Some("alice"));
        assert_eq!(claimed.status, Status::InProgress);
    }

    #[test]
    fn claim_is_no_op_when_actor_already_holds_it() {
        let mut claimed = issue("aaaaa");
        claimed.claim("alice").unwrap();
        let before = claimed.clone();
        claimed.claim("alice").unwrap();
        assert_eq!(claimed, before);
    }

    #[test]
    fn claim_takes_over_own_open_assignment() {
        let mut assigned = issue("aaaaa");
        assigned.assignee = Some("alice".into());
        assigned.claim("alice").unwrap();
        assert_eq!(assigned.status, Status::InProgress);
    }

    #[test]
    fn claim_fails_when_claimed_by_other_actor() {
        let mut claimed = issue("aaaaa");
        claimed.claim("alice").unwrap();
        let error = claimed.claim("bob").unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa is claimed by alice");
    }

    #[test]
    fn claim_fails_when_closed() {
        let error = closed_issue().claim("alice").unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa is closed");
    }

    #[test]
    fn set_status_changes_open_issue() {
        let mut started = issue("aaaaa");
        started.set_status(Status::InProgress).unwrap();
        assert_eq!(started.status, Status::InProgress);
    }

    #[test]
    fn set_status_rejects_closed_target() {
        let error = issue("aaaaa").set_status(Status::Closed).unwrap_err();
        assert_eq!(error.to_string(), "use 'th close' to close an issue");
    }

    #[test]
    fn set_status_rejects_any_change_on_closed_issue() {
        for status in Status::NOT_CLOSED {
            let error = closed_issue().set_status(status).unwrap_err();
            assert_eq!(error.to_string(), "th-aaaaa is closed");
        }
    }
}
