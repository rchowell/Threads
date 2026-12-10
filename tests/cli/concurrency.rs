//! Parallel processes serialize on the store's write lock (§7, PLAN §9.2).

use std::collections::BTreeSet;
use std::process::{Command, Stdio};

use crate::sandbox::{Run, Sandbox};

const CLAIMANTS: usize = 8;
const CREATORS: usize = 20;

/// Starts every command before waiting on any of them.
fn run_in_parallel(commands: Vec<Command>) -> Vec<Run> {
    #[expect(
        clippy::needless_collect,
        reason = "spawn every child before waiting so they race"
    )]
    let children: Vec<_> = commands
        .into_iter()
        .map(|mut command| {
            command
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    children
        .into_iter()
        .map(|child| Run::from_output(child.wait_with_output().unwrap()))
        .collect()
}

#[test]
fn update_claim_has_exactly_one_winner_among_parallel_actors() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Contested", &[]);
    let commands = (0..CLAIMANTS)
        .map(|index| {
            let mut command = sandbox.command();
            command
                .env("THREADS_ACTOR", format!("agent-{index}"))
                .args(["update", &id, "--claim"]);
            command
        })
        .collect();
    let runs = run_in_parallel(commands);
    let winners: Vec<usize> = (0..CLAIMANTS)
        .filter(|&index| runs[index].code == 0)
        .collect();
    assert_eq!(winners.len(), 1, "winners: {winners:?}");
    let winner = format!("agent-{}", winners[0]);
    for (index, run) in runs.into_iter().enumerate() {
        if index != winners[0] {
            run.failure(1, &format!("{id} is claimed by {winner}"));
        }
    }
    let issue = sandbox.issue(&id);
    assert_eq!(issue["assignee"], *winner);
    assert_eq!(issue["status"], "in_progress");
}

#[test]
fn create_in_parallel_yields_distinct_ids() {
    let sandbox = Sandbox::new();
    let commands = (0..CREATORS)
        .map(|index| {
            let mut command = sandbox.command();
            command.args(["create", &format!("Issue {index}")]);
            command
        })
        .collect();
    let printed: BTreeSet<String> = run_in_parallel(commands)
        .into_iter()
        .map(|run| run.success().stdout.trim_end().to_owned())
        .collect();
    assert_eq!(printed.len(), CREATORS);
    let listed: BTreeSet<String> = sandbox.ids(&["list"]).into_iter().collect();
    assert_eq!(listed, printed);
}
