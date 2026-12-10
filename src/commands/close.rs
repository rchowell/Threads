use crate::cli::CloseArgs;
use crate::error::Result;
use crate::model::Timestamp;
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::{non_empty, parse_unique_ids};
use super::modify_each;

pub fn run(store: &mut Store, args: &CloseArgs) -> Result<Output> {
    let ids = parse_unique_ids(&args.ids)?;
    let reason = args.reason.clone().and_then(non_empty);
    let issues = store.write(|snapshot| {
        let now = Timestamp::now();
        modify_each(snapshot, &ids, now, |issue| {
            issue.close(reason.clone(), now)
        })
    })?;
    Ok(Report::ChangedEach {
        verb: "Closed",
        issues,
    }
    .into())
}
