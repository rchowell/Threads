use crate::cli::ReopenArgs;
use crate::error::Result;
use crate::model::{Issue, Timestamp};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::parse_unique_ids;
use super::modify_each;

pub fn run(store: &mut Store, args: &ReopenArgs) -> Result<Output> {
    let ids = parse_unique_ids(&args.ids)?;
    let issues =
        store.write(|snapshot| modify_each(snapshot, &ids, Timestamp::now(), Issue::reopen))?;
    Ok(Report::ChangedEach {
        verb: "Reopened",
        issues,
    }
    .into())
}
