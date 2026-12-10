//! §5.15: all-or-nothing JSONL upsert, validated as normal commands validate.

use crate::context::read_stdin;
use crate::error::{Error, Result};
use crate::model::{Issue, Snapshot};
use crate::output::{ImportSummary, Output, Report};
use crate::store::Store;

struct Record {
    line: usize,
    issue: Issue,
}

pub fn run(store: &mut Store) -> Result<Output> {
    let records = parse_records(&read_stdin()?)?;
    let summary = store.write(|snapshot| {
        let summary = merge(snapshot, &records);
        check_references(snapshot, &records)?;
        Ok(summary)
    })?;
    Ok(Report::Imported(summary).into())
}

/// Skips blank lines; line numbers are 1-based.
fn parse_records(input: &str) -> Result<Vec<Record>> {
    input
        .lines()
        .enumerate()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(index, text)| {
            let line = index + 1;
            let issue = parse_record(text).map_err(|error| error.at_line(line))?;
            Ok(Record { line, issue })
        })
        .collect()
}

/// Syntax errors come from the first step; field errors from the second carry no
/// position, so they read as the bare domain message (PLAN §6.3).
fn parse_record(text: &str) -> Result<Issue> {
    let value: serde_json::Value = serde_json::from_str(text)?;
    let issue: Issue =
        serde_json::from_value(value).map_err(|error| Error::invalid(error.to_string()))?;
    issue.check_invariants()?;
    Ok(issue)
}

/// Applies records in order, so a later line with the same id wins (PLAN §11.12).
fn merge(snapshot: &mut Snapshot, records: &[Record]) -> ImportSummary {
    let mut summary = ImportSummary::default();
    for record in records {
        match snapshot.insert(record.issue.clone()) {
            Some(_) => summary.updated += 1,
            None => summary.added += 1,
        }
    }
    summary
}

/// Runs after every record is merged, so references may point forward (PLAN §11.13).
/// A record superseded by a later line with the same id is checked only there.
fn check_references(snapshot: &Snapshot, records: &[Record]) -> Result<()> {
    let current = records
        .iter()
        .filter(|record| snapshot.get(&record.issue.id) == Some(&record.issue));
    for record in current {
        check_record(snapshot, &record.issue).map_err(|error| error.at_line(record.line))?;
    }
    Ok(())
}

fn check_record(snapshot: &Snapshot, issue: &Issue) -> Result<()> {
    if let Some(parent) = &issue.parent {
        snapshot.check_parent(&issue.id, parent)?;
    }
    for blocker in &issue.blocked_by {
        snapshot.check_dependency(&issue.id, blocker)?;
    }
    Ok(())
}
