use std::collections::BTreeSet;

use crate::cli::{DepAction, DepArgs, DepEdge};
use crate::error::Result;
use crate::model::{Issue, IssueId, Snapshot, Timestamp};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::parse_id;

pub fn run(store: &mut Store, args: &DepArgs) -> Result<Output> {
    match &args.action {
        DepAction::Add(edge) => add(store, edge),
        DepAction::Rm(edge) => remove(store, edge),
    }
}

/// §3.2; adding an existing dependency changes nothing.
fn add(store: &mut Store, edge: &DepEdge) -> Result<Output> {
    let (id, blocker) = parse_edge(edge)?;
    let issue = store.write(|snapshot| {
        snapshot.check_dependency(&id, &blocker)?;
        modify_blockers(snapshot, &id, |blockers| {
            blockers.insert(blocker.clone());
        })
    })?;
    Ok(Report::Changed {
        message: format!("{id} blocked by {blocker}"),
        issue,
    }
    .into())
}

/// Both issues must exist; only a missing edge is a no-op (PLAN §11.15).
fn remove(store: &mut Store, edge: &DepEdge) -> Result<Output> {
    let (id, blocker) = parse_edge(edge)?;
    let issue = store.write(|snapshot| {
        snapshot.require(&id)?;
        snapshot.require(&blocker)?;
        modify_blockers(snapshot, &id, |blockers| {
            blockers.remove(&blocker);
        })
    })?;
    Ok(Report::Changed {
        message: format!("{id} no longer blocked by {blocker}"),
        issue,
    }
    .into())
}

fn parse_edge(edge: &DepEdge) -> Result<(IssueId, IssueId)> {
    Ok((parse_id(&edge.id)?, parse_id(&edge.blocker)?))
}

fn modify_blockers(
    snapshot: &mut Snapshot,
    id: &IssueId,
    edit: impl FnOnce(&mut BTreeSet<IssueId>),
) -> Result<Issue> {
    snapshot
        .modify(id, Timestamp::now(), |issue| {
            edit(&mut issue.blocked_by);
            Ok(())
        })
        .cloned()
}
