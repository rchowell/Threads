use rusqlite::{Connection, params};

use crate::error::Result;
use crate::model::{Issue, IssueId, Label};

const UPSERT_ISSUE: &str = "INSERT INTO issues (id, title, description, status, type, priority, \
     assignee, parent, created_at, updated_at, closed_at, close_reason) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) \
     ON CONFLICT(id) DO UPDATE SET title = excluded.title, \
     description = excluded.description, status = excluded.status, type = excluded.type, \
     priority = excluded.priority, assignee = excluded.assignee, parent = excluded.parent, \
     created_at = excluded.created_at, updated_at = excluded.updated_at, \
     closed_at = excluded.closed_at, close_reason = excluded.close_reason";
const DELETE_LABELS: &str = "DELETE FROM labels WHERE issue_id = ?1";
const INSERT_LABEL: &str = "INSERT INTO labels (issue_id, label) VALUES (?1, ?2)";
const DELETE_DEPS: &str = "DELETE FROM deps WHERE issue_id = ?1";
const INSERT_DEP: &str = "INSERT INTO deps (issue_id, blocker_id) VALUES (?1, ?2)";
const DELETE_COMMENTS: &str = "DELETE FROM comments WHERE issue_id = ?1";
const INSERT_COMMENT: &str =
    "INSERT INTO comments (issue_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4)";

/// Upserts the issue row and replaces its labels, deps, and comments wholesale.
pub fn save_issue(conn: &Connection, issue: &Issue) -> Result<()> {
    save_row(conn, issue)?;
    let labels = issue.labels.iter().map(Label::as_str);
    save_pairs(conn, &issue.id, DELETE_LABELS, INSERT_LABEL, labels)?;
    let blockers = issue.blocked_by.iter().map(IssueId::as_str);
    save_pairs(conn, &issue.id, DELETE_DEPS, INSERT_DEP, blockers)?;
    save_comments(conn, issue)
}

fn save_row(conn: &Connection, issue: &Issue) -> Result<()> {
    conn.prepare_cached(UPSERT_ISSUE)?.execute(params![
        issue.id.as_str(),
        issue.title.as_str(),
        issue.description,
        issue.status.as_str(),
        issue.issue_type.as_str(),
        u8::from(issue.priority),
        issue.assignee,
        issue.parent.as_ref().map(IssueId::as_str),
        issue.created_at.to_string(),
        issue.updated_at.to_string(),
        issue.closed_at.map(|closed_at| closed_at.to_string()),
        issue.close_reason,
    ])?;
    Ok(())
}

fn save_pairs<'a>(
    conn: &Connection,
    id: &IssueId,
    delete: &str,
    insert: &str,
    values: impl Iterator<Item = &'a str>,
) -> Result<()> {
    conn.prepare_cached(delete)?.execute([id.as_str()])?;
    let mut statement = conn.prepare_cached(insert)?;
    for value in values {
        statement.execute([id.as_str(), value])?;
    }
    Ok(())
}

fn save_comments(conn: &Connection, issue: &Issue) -> Result<()> {
    conn.prepare_cached(DELETE_COMMENTS)?
        .execute([issue.id.as_str()])?;
    let mut statement = conn.prepare_cached(INSERT_COMMENT)?;
    for comment in &issue.comments {
        statement.execute(params![
            issue.id.as_str(),
            comment.author,
            comment.body,
            comment.created_at.to_string(),
        ])?;
    }
    Ok(())
}
