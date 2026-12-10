use crate::context::Context;
use crate::error::Result;
use crate::output::{Output, Report};
use crate::store::{Store, discover};

pub fn run(context: &Context) -> Result<Output> {
    let dir = discover::init_dir(&context.cwd, context.threads_dir.as_deref());
    Store::init(&dir)?;
    Ok(Report::Initialized(dir).into())
}
