use crate::cli::ListArgs;
use crate::error::Result;
use crate::model::IssueFilter;
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::{parse_id, parse_labels, trimmed, visible_statuses};

pub fn run(store: &mut Store, args: &ListArgs) -> Result<Output> {
    let filter = parse_filter(args)?;
    let snapshot = store.read()?;
    if let Some(parent) = &filter.parent {
        snapshot.require(parent)?;
    }
    Ok(Report::Listed(snapshot.select(&filter)).into())
}

/// `-s` overrides the default hiding of closed issues (§5.4).
fn parse_filter(args: &ListArgs) -> Result<IssueFilter> {
    let statuses = if args.statuses.is_empty() {
        visible_statuses(args.all)
    } else {
        args.statuses.clone()
    };
    Ok(IssueFilter {
        statuses,
        types: args.types.clone(),
        priorities: args.priorities.clone(),
        assignee: args.assignee.as_deref().map(trimmed),
        labels: parse_labels(&args.labels)?,
        parent: args.parent.as_deref().map(parse_id).transpose()?,
        blocked: args.blocked.then_some(true),
        text: None,
        limit: args.limit,
    })
}
