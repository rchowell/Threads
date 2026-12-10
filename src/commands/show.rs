use crate::cli::ShowArgs;
use crate::error::Result;
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::parse_ids;

/// Duplicates are kept: the output follows argument order (§5.3, PLAN §11.5).
pub fn run(store: &mut Store, args: &ShowArgs) -> Result<Output> {
    let ids = parse_ids(&args.ids)?;
    let snapshot = store.read()?;
    let details = ids
        .iter()
        .map(|id| snapshot.detail(id))
        .collect::<Result<_>>()?;
    Ok(Report::Shown(details).into())
}
