use clap::{ArgGroup, Args, Parser, Subcommand};

use crate::model::{IssueType, Priority, Status};

#[derive(Debug, Parser)]
#[command(
    name = "th",
    version,
    about = "Minimal local issue tracker",
    subcommand_required = true,
    arg_required_else_help = false
)]
pub struct Cli {
    /// Machine-readable output
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a store in `$THREADS_DIR` or `./.threads`
    Init,
    /// Create an issue and print its id
    Create(CreateArgs),
    /// Show issue details
    Show(ShowArgs),
    /// List issues (closed hidden unless --all or -s)
    List(ListArgs),
    /// List open, unblocked issues
    Ready(ReadyArgs),
    /// Search titles, descriptions, and comments
    Search(SearchArgs),
    /// Change fields on an issue
    Update(UpdateArgs),
    /// Close issues
    Close(CloseArgs),
    /// Reopen closed issues
    Reopen(ReopenArgs),
    /// Add or remove a blocking dependency
    Dep(DepArgs),
    /// Append a comment (text from stdin when omitted or -)
    Comment(CommentArgs),
    /// Print the store directory
    Where,
    /// Write every issue to stdout as JSONL
    Export,
    /// Upsert JSONL issues from stdin
    Import,
    /// Print the agent-instructions snippet
    Agents,
}

#[derive(Debug, Args)]
pub struct CreateArgs {
    pub title: String,
    /// Description (- reads stdin)
    #[arg(short, long)]
    pub description: Option<String>,
    #[arg(short = 't', long = "type", default_value = "task")]
    pub issue_type: IssueType,
    /// 0-4 or P0-P4
    #[arg(short, long, default_value = "2")]
    pub priority: Priority,
    #[arg(short, long)]
    pub assignee: Option<String>,
    /// Repeatable; comma-separated also accepted
    #[arg(
        short = 'l',
        long = "label",
        value_name = "LABEL",
        value_delimiter = ','
    )]
    pub labels: Vec<String>,
    #[arg(long)]
    pub parent: Option<String>,
    #[arg(long = "blocked-by", value_name = "ID")]
    pub blocked_by: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ShowArgs {
    #[arg(required = true)]
    pub ids: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Repeatable; overrides the default hiding of closed issues
    #[arg(short = 's', long = "status", value_name = "STATUS")]
    pub statuses: Vec<Status>,
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    pub types: Vec<IssueType>,
    #[arg(short = 'p', long = "priority", value_name = "PRIORITY")]
    pub priorities: Vec<Priority>,
    #[arg(short, long)]
    pub assignee: Option<String>,
    /// Issue must have all given labels
    #[arg(
        short = 'l',
        long = "label",
        value_name = "LABEL",
        value_delimiter = ','
    )]
    pub labels: Vec<String>,
    /// Direct children of this issue
    #[arg(long)]
    pub parent: Option<String>,
    /// Only blocked issues
    #[arg(long)]
    pub blocked: bool,
    /// Include closed issues
    #[arg(long)]
    pub all: bool,
    /// At most N rows (0 = no limit)
    #[arg(short = 'n', long, default_value_t = 0)]
    pub limit: usize,
}

#[derive(Debug, Args)]
pub struct ReadyArgs {
    #[arg(short, long)]
    pub assignee: Option<String>,
    /// Issue must have all given labels
    #[arg(
        short = 'l',
        long = "label",
        value_name = "LABEL",
        value_delimiter = ','
    )]
    pub labels: Vec<String>,
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    pub types: Vec<IssueType>,
    /// At most N rows (0 = no limit)
    #[arg(short = 'n', long, default_value_t = 0)]
    pub limit: usize,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    pub query: String,
    /// Include closed issues
    #[arg(long)]
    pub all: bool,
    /// At most N rows (0 = no limit)
    #[arg(short = 'n', long, default_value_t = 0)]
    pub limit: usize,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("change").required(true).multiple(true).args([
    "title", "description", "status", "issue_type", "priority", "assignee",
    "parent", "add_labels", "remove_labels", "claim",
])))]
pub struct UpdateArgs {
    pub id: String,
    #[arg(long)]
    pub title: Option<String>,
    /// Replaces the description (- reads stdin)
    #[arg(short, long)]
    pub description: Option<String>,
    /// `open` or `in_progress`
    #[arg(short, long)]
    pub status: Option<Status>,
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    pub issue_type: Option<IssueType>,
    #[arg(short, long)]
    pub priority: Option<Priority>,
    /// "" clears
    #[arg(short, long)]
    pub assignee: Option<String>,
    /// "" clears
    #[arg(long)]
    pub parent: Option<String>,
    #[arg(long = "add-label", value_name = "LABEL", value_delimiter = ',')]
    pub add_labels: Vec<String>,
    #[arg(long = "remove-label", value_name = "LABEL", value_delimiter = ',')]
    pub remove_labels: Vec<String>,
    /// Assign to yourself and mark `in_progress`
    #[arg(long, conflicts_with_all = ["status", "assignee"])]
    pub claim: bool,
}

#[derive(Debug, Args)]
pub struct CloseArgs {
    #[arg(required = true)]
    pub ids: Vec<String>,
    #[arg(short, long)]
    pub reason: Option<String>,
}

#[derive(Debug, Args)]
pub struct ReopenArgs {
    #[arg(required = true)]
    pub ids: Vec<String>,
}

#[derive(Debug, Args)]
#[command(subcommand_required = true, arg_required_else_help = false)]
pub struct DepArgs {
    #[command(subcommand)]
    pub action: DepAction,
}

#[derive(Debug, Subcommand)]
pub enum DepAction {
    /// Make ID blocked by BLOCKER
    Add(DepEdge),
    /// Remove the dependency of ID on BLOCKER
    Rm(DepEdge),
}

#[derive(Debug, Args)]
pub struct DepEdge {
    pub id: String,
    pub blocker: String,
}

#[derive(Debug, Args)]
pub struct CommentArgs {
    pub id: String,
    /// Comment body (- or omitted reads stdin)
    pub text: Option<String>,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;
    use clap::error::ErrorKind;

    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("th").chain(args.iter().copied()))
    }

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn json_flag_is_accepted_after_subcommand() {
        assert!(parse(&["ready", "--json"]).unwrap().json);
        assert!(parse(&["--json", "ready"]).unwrap().json);
    }

    #[test]
    fn create_splits_comma_separated_labels() {
        let cli = parse(&["create", "Title", "-l", "a,b", "-l", "c", "-p", "P1"]).unwrap();
        let Command::Create(args) = cli.command else {
            panic!("expected create")
        };
        assert_eq!(args.labels, ["a", "b", "c"]);
        assert_eq!(args.priority, Priority::try_from(1).unwrap());
        assert_eq!(args.issue_type, IssueType::Task);
    }

    #[test]
    fn create_rejects_unknown_type_as_usage_error() {
        let error = parse(&["create", "Title", "-t", "nope"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ValueValidation);
    }

    #[test]
    fn missing_subcommand_is_usage_error_not_help() {
        for args in [&[][..], &["dep"], &["dep", "--json"]] {
            let error = parse(args).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::MissingSubcommand, "{args:?}");
        }
    }

    #[test]
    fn update_requires_at_least_one_change() {
        let error = parse(&["update", "th-aaaaa"]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn update_accepts_claim_alone() {
        assert!(parse(&["update", "th-aaaaa", "--claim"]).is_ok());
    }

    #[test]
    fn update_rejects_claim_with_status_or_assignee() {
        for flag in [["-s", "open"], ["-a", "bob"]] {
            let error = parse(&["update", "th-aaaaa", "--claim", flag[0], flag[1]]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
        }
    }

    #[test]
    fn list_collects_repeated_filters() {
        let cli = parse(&["list", "-s", "open", "-s", "closed", "-n", "3"]).unwrap();
        let Command::List(args) = cli.command else {
            panic!("expected list")
        };
        assert_eq!(args.statuses, [Status::Open, Status::Closed]);
        assert_eq!(args.limit, 3);
    }
}
