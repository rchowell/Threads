use crate::cli::ReadyArgs;
use crate::error::Result;
use crate::model::{IssueFilter, Status};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::{parse_labels, trimmed};

/// §3.5: open and not blocked.
pub fn run(store: &mut Store, args: &ReadyArgs) -> Result<Output> {
    let filter = IssueFilter {
        statuses: vec![Status::Open],
        types: args.types.clone(),
        assignee: args.assignee.as_deref().map(trimmed),
        labels: parse_labels(&args.labels)?,
        blocked: Some(false),
        limit: args.limit,
        ..IssueFilter::default()
    };
    Ok(Report::Listed(store.read()?.select(&filter)).into())
}
