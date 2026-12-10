use crate::cli::CreateArgs;
use crate::context::read_text;
use crate::error::Result;
use crate::model::{Issue, IssueId, NewIssue, Snapshot, Timestamp, parse_assignee};
use crate::output::{Output, Report};
use crate::store::Store;

use super::input::{parse_id, parse_ids, parse_labels};

pub fn run(store: &mut Store, args: &CreateArgs) -> Result<Output> {
    let new_issue = parse_new_issue(args)?;
    let issue = store.write(|snapshot| insert(snapshot, new_issue))?;
    Ok(Report::Created(issue).into())
}

fn parse_new_issue(args: &CreateArgs) -> Result<NewIssue> {
    Ok(NewIssue {
        title: args.title.parse()?,
        description: args
            .description
            .as_deref()
            .map(read_text)
            .transpose()?
            .unwrap_or_default(),
        issue_type: args.issue_type,
        priority: args.priority,
        assignee: args.assignee.as_deref().and_then(parse_assignee),
        parent: args.parent.as_deref().map(parse_id).transpose()?,
        labels: parse_labels(&args.labels)?.into_iter().collect(),
        blocked_by: parse_ids(&args.blocked_by)?.into_iter().collect(),
    })
}

/// A new issue cannot close a cycle, so its references only need to exist.
fn insert(snapshot: &mut Snapshot, new_issue: NewIssue) -> Result<Issue> {
    for reference in new_issue.parent.iter().chain(&new_issue.blocked_by) {
        snapshot.require(reference)?;
    }
    let id = snapshot.unique_id(IssueId::random)?;
    let issue = new_issue.into_issue(id, Timestamp::now());
    snapshot.insert(issue.clone());
    Ok(issue)
}
