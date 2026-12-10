use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};

use super::{IssueId, IssueType, Label, Priority, Status, Timestamp, Title};
use crate::error::{Error, Result};

const EMPTY_COMMENT: &str = "comment must not be empty";

/// Field order is the JSON key order (§6.2).
#[expect(
    clippy::struct_field_names,
    reason = "`type` is a keyword; serialized as \"type\""
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub id: IssueId,
    pub title: Title,
    pub description: String,
    pub status: Status,
    #[serde(rename = "type")]
    pub issue_type: IssueType,
    pub priority: Priority,
    #[serde(deserialize_with = "nullable_trimmed")]
    pub assignee: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub parent: Option<IssueId>,
    pub labels: BTreeSet<Label>,
    pub blocked_by: BTreeSet<IssueId>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(deserialize_with = "nullable")]
    pub closed_at: Option<Timestamp>,
    #[serde(deserialize_with = "nullable")]
    pub close_reason: Option<String>,
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comment {
    pub author: String,
    pub body: String,
    pub created_at: Timestamp,
}

/// With `deserialize_with`, serde stops treating a missing `Option` key as `None`,
/// so an import line must be a complete Issue object (§5.15) while `null` stays allowed.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}

/// Trims like `-a` does; a blank value stays `Some("")` so `check_invariants` rejects it.
fn nullable_trimmed<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(nullable::<D, String>(deserializer)?.map(|text| text.trim().to_owned()))
}

#[derive(Debug)]
pub struct NewIssue {
    pub title: Title,
    pub description: String,
    pub issue_type: IssueType,
    pub priority: Priority,
    pub assignee: Option<String>,
    pub parent: Option<IssueId>,
    pub labels: BTreeSet<Label>,
    pub blocked_by: BTreeSet<IssueId>,
}

impl NewIssue {
    pub fn into_issue(self, id: IssueId, now: Timestamp) -> Issue {
        Issue {
            id,
            title: self.title,
            description: self.description,
            status: Status::Open,
            issue_type: self.issue_type,
            priority: self.priority,
            assignee: self.assignee,
            parent: self.parent,
            labels: self.labels,
            blocked_by: self.blocked_by,
            created_at: now,
            updated_at: now,
            closed_at: None,
            close_reason: None,
            comments: Vec::new(),
        }
    }
}

impl Comment {
    pub fn new(author: String, body: String, now: Timestamp) -> Result<Self> {
        if is_blank(&body) {
            return Err(Error::invalid(EMPTY_COMMENT));
        }
        Ok(Self {
            author,
            body,
            created_at: now,
        })
    }
}

impl Issue {
    /// Aggregate rules serde cannot express (PLAN §11.14).
    pub fn check_invariants(&self) -> Result<()> {
        self.find_violation()
            .map_or(Ok(()), |message| Err(Error::invalid(message)))
    }

    fn find_violation(&self) -> Option<&'static str> {
        if self.closed_at.is_some() != self.is_closed() {
            return Some("closed_at must be set if and only if status is closed");
        }
        if self.close_reason.is_some() && !self.is_closed() {
            return Some("close_reason must be null unless status is closed");
        }
        if self.comments.iter().any(|comment| is_blank(&comment.body)) {
            return Some(EMPTY_COMMENT);
        }
        self.assignee
            .as_deref()
            .is_some_and(is_blank)
            .then_some("assignee must not be empty (use null)")
    }

    pub fn is_closed(&self) -> bool {
        self.status == Status::Closed
    }

    /// Case-insensitive substring over title, description, and comment bodies (§5.6).
    pub fn mentions(&self, needle_lowercase: &str) -> bool {
        let contains = |haystack: &str| haystack.to_lowercase().contains(needle_lowercase);
        contains(self.title.as_str())
            || contains(&self.description)
            || self.comments.iter().any(|comment| contains(&comment.body))
    }

    /// §3.6: priority, then creation time, then id.
    pub const fn sort_key(&self) -> (Priority, Timestamp, &IssueId) {
        (self.priority, self.created_at, &self.id)
    }
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue, label};

    const FULL_JSON: &str = concat!(
        r#"{"id":"th-a3f9k","title":"Login fails with SSO","description":"","status":"open","#,
        r#""type":"bug","priority":1,"assignee":null,"parent":"th-q0e4d","labels":["auth"],"#,
        r#""blocked_by":["th-x8k2m"],"created_at":"2026-01-01T00:00:00.000000Z","#,
        r#""updated_at":"2026-01-01T00:00:01.000000Z","closed_at":null,"close_reason":null,"#,
        r#""comments":[{"author":"connor","body":"Repro on staging","#,
        r#""created_at":"2026-01-01T00:00:02.000000Z"}]}"#,
    );

    type Corruption = fn(&mut Issue);

    fn spec_example() -> Issue {
        let mut example = issue("a3f9k");
        example.title = "Login fails with SSO".parse().unwrap();
        example.issue_type = IssueType::Bug;
        example.priority = Priority::try_from(1).unwrap();
        example.parent = Some(id("q0e4d"));
        example.labels.insert(label("auth"));
        example.blocked_by.insert(id("x8k2m"));
        example.updated_at = at(1);
        example
            .comments
            .push(Comment::new("connor".into(), "Repro on staging".into(), at(2)).unwrap());
        example
    }

    fn without_key(key: &str) -> String {
        let mut value: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(FULL_JSON).unwrap();
        value.remove(key);
        serde_json::to_string(&value).unwrap()
    }

    #[test]
    fn serialize_keeps_spec_key_order_and_nulls() {
        assert_eq!(serde_json::to_string(&spec_example()).unwrap(), FULL_JSON);
    }

    #[test]
    fn deserialize_accepts_complete_object() {
        assert_eq!(
            serde_json::from_str::<Issue>(FULL_JSON).unwrap(),
            spec_example()
        );
    }

    #[test]
    fn deserialize_trims_assignee() {
        let json = FULL_JSON.replace(r#""assignee":null"#, r#""assignee":" bob ""#);
        let parsed: Issue = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.assignee.as_deref(), Some("bob"));
    }

    #[test]
    fn deserialize_rejects_unknown_key() {
        let json = FULL_JSON.replacen("{\"id\"", "{\"extra\":1,\"id\"", 1);
        let error = serde_json::from_str::<Issue>(&json).unwrap_err();
        assert!(
            error.to_string().contains("unknown field `extra`"),
            "{error}"
        );
    }

    #[test]
    fn deserialize_rejects_missing_nullable_key() {
        for key in ["assignee", "parent", "closed_at", "close_reason"] {
            let error = serde_json::from_str::<Issue>(&without_key(key)).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains(&format!("missing field `{key}`")),
                "{error}"
            );
        }
    }

    #[test]
    fn deserialize_rejects_missing_collection_key() {
        assert!(serde_json::from_str::<Issue>(&without_key("labels")).is_err());
    }

    #[test]
    fn deserialize_reports_domain_message_for_bad_status() {
        let json = FULL_JSON.replace("\"open\"", "\"blocked\"");
        let error = serde_json::from_value::<Issue>(serde_json::from_str(&json).unwrap());
        assert_eq!(error.unwrap_err().to_string(), "unknown status \"blocked\"");
    }

    #[test]
    fn new_issue_starts_open_with_equal_timestamps() {
        let created = issue("aaaaa");
        assert_eq!(created.status, Status::Open);
        assert_eq!(created.created_at, created.updated_at);
        assert_eq!(created.closed_at, None);
        assert_eq!(created.comments, Vec::new());
    }

    #[test]
    fn comment_rejects_blank_body() {
        let error = Comment::new("me".into(), " \n".into(), at(0)).unwrap_err();
        assert_eq!(error.to_string(), "comment must not be empty");
    }

    #[test]
    fn check_invariants_accepts_valid_issues() {
        let mut closed = issue("aaaaa");
        closed.status = Status::Closed;
        closed.closed_at = Some(at(1));
        closed.close_reason = Some("done".into());
        assert!(spec_example().check_invariants().is_ok());
        assert!(closed.check_invariants().is_ok());
    }

    #[test]
    fn check_invariants_rejects_each_violation() {
        let cases: [(Corruption, &str); 6] = [
            (
                |issue| issue.status = Status::Closed,
                "closed_at must be set",
            ),
            (
                |issue| issue.closed_at = Some(at(1)),
                "closed_at must be set",
            ),
            (
                |issue| issue.close_reason = Some("x".into()),
                "close_reason must be null",
            ),
            (
                |issue| issue.assignee = Some(String::new()),
                "assignee must not be empty",
            ),
            (
                |issue| issue.assignee = Some(" \t".into()),
                "assignee must not be empty",
            ),
            (
                |issue| issue.comments[0].body = "  ".into(),
                "comment must not be empty",
            ),
        ];
        for (corrupt, message) in cases {
            let mut broken = spec_example();
            corrupt(&mut broken);
            let error = broken.check_invariants().unwrap_err().to_string();
            assert!(error.starts_with(message), "{error}");
        }
    }

    #[test]
    fn mentions_matches_title_description_and_comments_case_insensitively() {
        let mut searched = spec_example();
        searched.description = "Steps: open the PORTAL".into();
        for needle in ["sso", "portal", "staging"] {
            assert!(searched.mentions(needle), "{needle}");
        }
        assert!(!searched.mentions("absent"));
    }

    #[test]
    fn mentions_folds_non_ascii_case() {
        let mut searched = issue("aaaaa");
        searched.title = "ÉCOLE".parse().unwrap();
        assert!(searched.mentions("école"));
    }
}
