use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use rusqlite::{Connection, Row};

use crate::error::{Error, Result};
use crate::model::{Comment, Issue, IssueId, Priority, Snapshot};

const SELECT_ISSUES: &str = "SELECT id, title, description, status, type, priority, assignee, \
     parent, created_at, updated_at, closed_at, close_reason FROM issues";
const SELECT_LABELS: &str = "SELECT issue_id, label FROM labels";
const SELECT_DEPS: &str = "SELECT issue_id, blocker_id FROM deps";
const SELECT_COMMENTS: &str = "SELECT issue_id, author, body, created_at FROM comments ORDER BY id";

pub fn load_snapshot(conn: &Connection) -> Result<Snapshot> {
    let mut issues: BTreeMap<IssueId, Issue> = load_rows(conn, SELECT_ISSUES, issue_from_row)?
        .into_iter()
        .map(|issue| (issue.id.clone(), issue))
        .collect();
    for (id, label) in load_rows(conn, SELECT_LABELS, pair_from_row)? {
        require_mut(&mut issues, &id)?.labels.insert(label);
    }
    for (id, blocker) in load_rows(conn, SELECT_DEPS, pair_from_row)? {
        require_mut(&mut issues, &id)?.blocked_by.insert(blocker);
    }
    for (id, comment) in load_rows(conn, SELECT_COMMENTS, comment_from_row)? {
        require_mut(&mut issues, &id)?.comments.push(comment);
    }
    Ok(Snapshot::from_issues(issues.into_values()))
}

fn load_rows<T>(
    conn: &Connection,
    sql: &str,
    from_row: impl Fn(&Row<'_>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut statement = conn.prepare(sql)?;
    let mut rows = statement.query([])?;
    let mut values = Vec::new();
    while let Some(row) = rows.next()? {
        values.push(from_row(row)?);
    }
    Ok(values)
}

fn require_mut<'a>(
    issues: &'a mut BTreeMap<IssueId, Issue>,
    id: &IssueId,
) -> Result<&'a mut Issue> {
    issues
        .get_mut(id)
        .ok_or_else(|| Error::NotFound(id.to_string()))
}

fn issue_from_row(row: &Row<'_>) -> Result<Issue> {
    Ok(Issue {
        id: parse_column(row, 0)?,
        title: parse_column(row, 1)?,
        description: row.get(2)?,
        status: parse_column(row, 3)?,
        issue_type: parse_column(row, 4)?,
        priority: Priority::try_from(row.get::<_, u8>(5)?)?,
        assignee: row.get(6)?,
        parent: parse_optional_column(row, 7)?,
        labels: BTreeSet::new(),
        blocked_by: BTreeSet::new(),
        created_at: parse_column(row, 8)?,
        updated_at: parse_column(row, 9)?,
        closed_at: parse_optional_column(row, 10)?,
        close_reason: row.get(11)?,
        comments: Vec::new(),
    })
}

fn pair_from_row<T: FromStr<Err = Error>>(row: &Row<'_>) -> Result<(IssueId, T)> {
    Ok((parse_column(row, 0)?, parse_column(row, 1)?))
}

fn comment_from_row(row: &Row<'_>) -> Result<(IssueId, Comment)> {
    let comment = Comment {
        author: row.get(1)?,
        body: row.get(2)?,
        created_at: parse_column(row, 3)?,
    };
    Ok((parse_column(row, 0)?, comment))
}

fn parse_column<T: FromStr<Err = Error>>(row: &Row<'_>, index: usize) -> Result<T> {
    row.get::<_, String>(index)?.parse()
}

fn parse_optional_column<T: FromStr<Err = Error>>(
    row: &Row<'_>,
    index: usize,
) -> Result<Option<T>> {
    row.get::<_, Option<String>>(index)?
        .map(|text| text.parse())
        .transpose()
}
