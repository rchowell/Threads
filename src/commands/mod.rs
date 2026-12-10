mod agents;
mod close;
mod comment;
mod create;
mod dep;
mod export;
mod import;
mod init;
mod input;
mod list;
mod ready;
mod reopen;
mod search;
mod show;
mod update;
mod r#where;

use crate::cli::Command;
use crate::context::Context;
use crate::error::Result;
use crate::model::{Issue, IssueId, Snapshot, Timestamp};
use crate::output::Output;
use crate::store::{Store, discover};

pub fn dispatch(command: Command, context: &Context) -> Result<Output> {
    match command {
        Command::Init => init::run(context),
        Command::Where => r#where::run(context),
        Command::Agents => Ok(agents::run()),
        Command::Create(args) => create::run(&mut open_store(context)?, &args),
        Command::Show(args) => show::run(&mut open_store(context)?, &args),
        Command::List(args) => list::run(&mut open_store(context)?, &args),
        Command::Ready(args) => ready::run(&mut open_store(context)?, &args),
        Command::Search(args) => search::run(&mut open_store(context)?, &args),
        Command::Update(args) => update::run(&mut open_store(context)?, context, &args),
        Command::Close(args) => close::run(&mut open_store(context)?, &args),
        Command::Reopen(args) => reopen::run(&mut open_store(context)?, &args),
        Command::Dep(args) => dep::run(&mut open_store(context)?, &args),
        Command::Comment(args) => comment::run(&mut open_store(context)?, context, &args),
        Command::Export => export::run(&mut open_store(context)?),
        Command::Import => import::run(&mut open_store(context)?),
    }
}

fn open_store(context: &Context) -> Result<Store> {
    Store::open(&discover::find_store_dir(
        &context.cwd,
        context.threads_dir.as_deref(),
    )?)
}

/// Applies `change` to each issue in order; the first failure rolls back the whole
/// command (§4).
fn modify_each(
    snapshot: &mut Snapshot,
    ids: &[IssueId],
    now: Timestamp,
    change: impl Fn(&mut Issue) -> Result<()>,
) -> Result<Vec<Issue>> {
    ids.iter()
        .map(|id| snapshot.modify(id, now, &change).cloned())
        .collect()
}
