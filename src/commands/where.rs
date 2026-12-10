use crate::context::Context;
use crate::error::Result;
use crate::output::{Output, Report};
use crate::store::discover;

pub fn run(context: &Context) -> Result<Output> {
    let dir = discover::find_store_dir(&context.cwd, context.threads_dir.as_deref())?;
    Ok(Report::StorePath(dir).into())
}
