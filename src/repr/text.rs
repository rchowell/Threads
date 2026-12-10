//! Issue line (§6.1) and detail block (§6.3).

use crate::model::{Issue, IssueDetail, IssueRef, Label};
use crate::output::{ImportSummary, Report};

pub fn repr_report(report: &Report) -> String {
    match report {
        Report::Initialized(path) => {
            line(format!("Initialized threads store at {}", path.display()))
        }
        Report::StorePath(path) => line(path.display().to_string()),
        Report::Created(issue) => line(issue.id.to_string()),
        Report::Listed(issues) => repr_lines(issues.iter().map(repr_issue_line)),
        Report::Shown(details) => repr_details(details),
        Report::Changed { message, .. } => line(message.clone()),
        Report::ChangedEach { verb, issues } => {
            repr_lines(issues.iter().map(|issue| format!("{verb} {}", issue.id)))
        }
        Report::Imported(summary) => line(repr_summary(summary)),
    }
}

pub fn repr_issue_line(issue: &Issue) -> String {
    format!(
        "{}  P{}  {:<11}  {:<7}  {}",
        issue.id, issue.priority, issue.status, issue.issue_type, issue.title
    )
}

/// Header lines, then a blank line before the description and before each comment.
pub fn repr_detail(detail: &IssueDetail) -> String {
    let mut lines = header_lines(detail);
    for section in body_sections(&detail.issue) {
        lines.push(String::new());
        lines.push(section);
    }
    lines.join("\n")
}

fn repr_details(details: &[IssueDetail]) -> String {
    let blocks: Vec<String> = details.iter().map(repr_detail).collect();
    line(blocks.join("\n\n"))
}

fn header_lines(detail: &IssueDetail) -> Vec<String> {
    let issue = &detail.issue;
    let mut lines = vec![format!("{}  {}", issue.id, issue.title), status_line(issue)];
    lines.extend(
        issue
            .parent
            .as_ref()
            .map(|parent| format!("parent: {parent}")),
    );
    lines.extend(labels_line(issue));
    lines.extend(relation_lines("blocked by", &detail.blocked_by));
    lines.extend(relation_lines("blocks", &detail.blocks));
    lines.extend(relation_lines("children", &detail.children));
    lines.push(format!(
        "created: {}   updated: {}",
        issue.created_at.format_seconds(),
        issue.updated_at.format_seconds()
    ));
    lines.extend(closed_line(issue));
    lines
}

fn status_line(issue: &Issue) -> String {
    format!(
        "status: {}   type: {}   priority: P{}   assignee: {}",
        issue.status,
        issue.issue_type,
        issue.priority,
        issue.assignee.as_deref().unwrap_or("-")
    )
}

fn labels_line(issue: &Issue) -> Option<String> {
    let labels: Vec<&str> = issue.labels.iter().map(Label::as_str).collect();
    (!labels.is_empty()).then(|| format!("labels: {}", labels.join(", ")))
}

fn relation_lines<'a>(name: &'a str, refs: &'a [IssueRef]) -> impl Iterator<Item = String> + 'a {
    refs.iter()
        .map(move |other| format!("{name}: {} ({}) {}", other.id, other.status, other.title))
}

fn closed_line(issue: &Issue) -> Option<String> {
    let closed_at = issue.closed_at?.format_seconds();
    let reason = issue
        .close_reason
        .as_ref()
        .map(|reason| format!(" ({reason})"))
        .unwrap_or_default();
    Some(format!("closed: {closed_at}{reason}"))
}

fn body_sections(issue: &Issue) -> Vec<String> {
    let description = issue.description.trim_end();
    let comments = issue.comments.iter().map(|comment| {
        format!(
            "-- {}, {}\n{}",
            comment.author,
            comment.created_at.format_seconds(),
            comment.body.trim_end()
        )
    });
    (!description.is_empty())
        .then(|| description.to_owned())
        .into_iter()
        .chain(comments)
        .collect()
}

fn repr_summary(summary: &ImportSummary) -> String {
    let total = summary.added + summary.updated;
    let noun = if total == 1 { "issue" } else { "issues" };
    format!(
        "Imported {total} {noun} ({} added, {} updated)",
        summary.added, summary.updated
    )
}

fn repr_lines(lines: impl Iterator<Item = String>) -> String {
    lines.map(line).collect()
}

fn line(text: String) -> String {
    text + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{at, id, issue, label};
    use crate::model::{Comment, IssueType, Priority, Status};

    fn reference(suffix: &str, status: Status) -> IssueRef {
        let mut other = IssueRef::from(&issue(suffix));
        other.status = status;
        other
    }

    fn bare_detail() -> IssueDetail {
        IssueDetail {
            issue: issue("aaaaa"),
            blocked_by: Vec::new(),
            blocks: Vec::new(),
            children: Vec::new(),
        }
    }

    fn full_detail() -> IssueDetail {
        let mut subject = issue("aaaaa");
        subject.issue_type = IssueType::Bug;
        subject.priority = Priority::try_from(1).unwrap();
        subject.assignee = Some("alice".into());
        subject.parent = Some(id("ppppp"));
        subject.labels = [label("auth"), label("api")].into();
        subject.description = "Steps\n\n".into();
        let note = Comment::new("connor".into(), "Repro on staging\n".into(), at(61));
        subject.comments = vec![note.unwrap()];
        subject
            .close(Some("fixed upstream".into()), at(125))
            .unwrap();
        IssueDetail {
            issue: subject,
            blocked_by: vec![reference("bbbbb", Status::Open)],
            blocks: vec![
                reference("ccccc", Status::Open),
                reference("ddddd", Status::Open),
            ],
            children: vec![reference("eeeee", Status::Closed)],
        }
    }

    #[test]
    fn issue_line_pads_status_and_type() {
        let mut started = issue("aaaaa");
        started.status = Status::InProgress;
        started.issue_type = IssueType::Feature;
        assert_eq!(
            repr_issue_line(&issue("aaaaa")),
            "th-aaaaa  P2  open         task     Issue aaaaa"
        );
        assert_eq!(
            repr_issue_line(&started),
            "th-aaaaa  P2  in_progress  feature  Issue aaaaa"
        );
    }

    #[test]
    fn detail_omits_empty_optional_lines_and_sections() {
        assert_eq!(
            repr_detail(&bare_detail()),
            "th-aaaaa  Issue aaaaa\n\
             status: open   type: task   priority: P2   assignee: -\n\
             created: 2026-01-01T00:00:00Z   updated: 2026-01-01T00:00:00Z"
        );
    }

    #[test]
    fn detail_includes_every_optional_line_and_section() {
        assert_eq!(
            repr_detail(&full_detail()),
            "th-aaaaa  Issue aaaaa\n\
             status: closed   type: bug   priority: P1   assignee: alice\n\
             parent: th-ppppp\n\
             labels: api, auth\n\
             blocked by: th-bbbbb (open) Issue bbbbb\n\
             blocks: th-ccccc (open) Issue ccccc\n\
             blocks: th-ddddd (open) Issue ddddd\n\
             children: th-eeeee (closed) Issue eeeee\n\
             created: 2026-01-01T00:00:00Z   updated: 2026-01-01T00:00:00Z\n\
             closed: 2026-01-01T00:02:05Z (fixed upstream)\n\
             \n\
             Steps\n\
             \n\
             -- connor, 2026-01-01T00:01:01Z\n\
             Repro on staging"
        );
    }

    #[test]
    fn closed_line_omits_reason_when_absent() {
        let mut closed = issue("aaaaa");
        closed.close(None, at(5)).unwrap();
        assert_eq!(
            closed_line(&closed).as_deref(),
            Some("closed: 2026-01-01T00:00:05Z")
        );
    }

    #[test]
    fn shown_details_are_separated_by_a_blank_line() {
        let output = Report::Shown(vec![bare_detail(), bare_detail()]);
        let block = repr_detail(&bare_detail());
        assert_eq!(repr_report(&output), format!("{block}\n\n{block}\n"));
    }

    #[test]
    fn listing_repr_has_one_line_per_issue_or_nothing() {
        let output = Report::Listed(vec![issue("aaaaa"), issue("bbbbb")]);
        assert_eq!(repr_report(&output).lines().count(), 2);
        assert_eq!(repr_report(&Report::Listed(Vec::new())), "");
    }

    #[test]
    fn confirmations_repr_as_single_lines() {
        let closed = Report::ChangedEach {
            verb: "Closed",
            issues: vec![issue("aaaaa"), issue("bbbbb")],
        };
        assert_eq!(repr_report(&closed), "Closed th-aaaaa\nClosed th-bbbbb\n");
        let summary = ImportSummary {
            added: 2,
            updated: 1,
        };
        assert_eq!(
            repr_report(&Report::Imported(summary)),
            "Imported 3 issues (2 added, 1 updated)\n"
        );
        assert_eq!(repr_report(&Report::Created(issue("aaaaa"))), "th-aaaaa\n");
    }

    #[test]
    fn import_summary_uses_singular_only_for_one_issue() {
        let cases = [
            ((0, 0), "Imported 0 issues (0 added, 0 updated)"),
            ((1, 0), "Imported 1 issue (1 added, 0 updated)"),
            ((0, 1), "Imported 1 issue (0 added, 1 updated)"),
            ((1, 1), "Imported 2 issues (1 added, 1 updated)"),
        ];
        for ((added, updated), expected) in cases {
            let summary = ImportSummary { added, updated };
            assert_eq!(repr_summary(&summary), expected);
        }
    }
}
