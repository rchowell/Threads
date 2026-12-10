use crate::cli::CommentArgs;
use crate::context::{Context, STDIN_MARKER, read_text};
use crate::error::Result;
use crate::model::{Comment, Timestamp};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::parse_id;

/// The body is read and validated before the write lock is taken (PLAN §5.5).
/// Omitted text reads stdin exactly like `-` (§5.12).
pub fn run(store: &mut Store, context: &Context, args: &CommentArgs) -> Result<Output> {
    let id = parse_id(&args.id)?;
    let body = read_text(args.text.as_deref().unwrap_or(STDIN_MARKER))?;
    let now = Timestamp::now();
    let comment = Comment::new(context.actor.clone(), body, now)?;
    let issue = store.write(|snapshot| {
        snapshot
            .modify(&id, now, |issue| {
                issue.comments.push(comment);
                Ok(())
            })
            .cloned()
    })?;
    Ok(Report::Changed {
        message: format!("Commented on {id}"),
        issue,
    }
    .into())
}
