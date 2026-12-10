use crate::error::Result;
use crate::output::Output;
use crate::store::Store;

/// §5.14: every issue, closed ones included, in id order.
pub fn run(store: &mut Store) -> Result<Output> {
    let snapshot = store.read()?;
    Ok(Output::Exported(snapshot.issues().cloned().collect()))
}
