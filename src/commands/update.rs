use crate::cli::UpdateArgs;
use crate::context::{Context, read_text};
use crate::error::Result;
use crate::model::{Issue, IssueId, IssuePatch, Snapshot, Timestamp, parse_assignee};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::{parse_id, parse_labels, parse_optional_id};

pub fn run(store: &mut Store, context: &Context, args: &UpdateArgs) -> Result<Output> {
    let id = parse_id(&args.id)?;
    let claimant = args.claim.then_some(context.actor.as_str());
    let patch = parse_patch(args)?;
    let issue = store.write(|snapshot| update_issue(snapshot, &id, &patch, claimant))?;
    Ok(Report::Changed {
        message: format!("Updated {id}"),
        issue,
    }
    .into())
}

fn parse_patch(args: &UpdateArgs) -> Result<IssuePatch> {
    Ok(IssuePatch {
        title: args.title.as_deref().map(str::parse).transpose()?,
        description: args.description.as_deref().map(read_text).transpose()?,
        status: args.status,
        issue_type: args.issue_type,
        priority: args.priority,
        assignee: args.assignee.as_deref().map(parse_assignee),
        parent: args.parent.as_deref().map(parse_optional_id).transpose()?,
        add_labels: parse_labels(&args.add_labels)?,
        remove_labels: parse_labels(&args.remove_labels)?,
    })
}

fn update_issue(
    snapshot: &mut Snapshot,
    id: &IssueId,
    patch: &IssuePatch,
    claimant: Option<&str>,
) -> Result<Issue> {
    if let Some(Some(parent)) = &patch.parent {
        snapshot.check_parent(id, parent)?;
    }
    snapshot
        .modify(id, Timestamp::now(), |issue| {
            issue.apply(patch)?;
            claimant.map_or(Ok(()), |actor| issue.claim(actor))
        })
        .cloned()
}
