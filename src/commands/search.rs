use crate::cli::SearchArgs;
use crate::error::Result;
use crate::model::IssueFilter;
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::visible_statuses;

pub fn run(store: &mut Store, args: &SearchArgs) -> Result<Output> {
    let filter = IssueFilter {
        statuses: visible_statuses(args.all),
        text: Some(args.query.to_lowercase()),
        limit: args.limit,
        ..IssueFilter::default()
    };
    Ok(Report::Listed(store.read()?.select(&filter)).into())
}
