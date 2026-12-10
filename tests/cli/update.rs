use serde_json::json;

use crate::sandbox::{Run, Sandbox};

#[test]
fn update_prints_confirmation() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["update", &id, "-p", "1"]).success();
    assert_eq!(run.stdout, format!("Updated {id}\n"));
}

#[test]
fn update_prints_issue_object_with_json_before_or_after_subcommand() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let before = sandbox.json(&["update", &id, "-p", "1"]);
    let run = sandbox.run(&["update", &id, "-p", "3", "--json"]).success();
    let after: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(before["priority"], 1);
    assert_eq!(after["priority"], 3);
    assert_eq!(sandbox.issue(&id), after);
}

#[test]
fn update_sets_each_field() {
    let sandbox = Sandbox::new();
    let parent = sandbox.create("Epic", &[]);
    let id = sandbox.create("Fix login", &["-l", "old,keep"]);
    let flags = [
        "--title",
        " Fix SSO login ",
        "-d",
        "Details",
        "-s",
        "in_progress",
        "-t",
        "bug",
        "-p",
        "P0",
        "-a",
        "alice",
        "--parent",
        &parent,
        "--add-label",
        "new,more",
        "--remove-label",
        "old",
    ];
    sandbox
        .run(&[&["update", &id], &flags[..]].concat())
        .success();
    let issue = sandbox.issue(&id);
    assert_eq!(issue["title"], "Fix SSO login");
    assert_eq!(issue["description"], "Details");
    assert_eq!(issue["status"], "in_progress");
    assert_eq!(issue["type"], "bug");
    assert_eq!(issue["priority"], 0);
    assert_eq!(issue["assignee"], "alice");
    assert_eq!(issue["parent"], json!(parent));
    assert_eq!(issue["labels"], json!(["keep", "more", "new"]));
}

#[test]
fn update_reads_description_from_stdin() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &["-d", "old"]);
    let run = sandbox.run_with_stdin(&["update", &id, "-d", "-"], "new\ntext\n");
    run.success();
    assert_eq!(sandbox.issue(&id)["description"], "new\ntext");
}

#[test]
fn update_clears_assignee_and_parent_with_empty_values() {
    let sandbox = Sandbox::new();
    let parent = sandbox.create("Epic", &[]);
    let id = sandbox.create("Fix login", &["-a", "alice", "--parent", &parent]);
    sandbox
        .run(&["update", &id, "-a", "", "--parent", ""])
        .success();
    let issue = sandbox.issue(&id);
    assert_eq!(issue["assignee"], json!(null));
    assert_eq!(issue["parent"], json!(null));
}

#[test]
fn update_trims_assignee_and_clears_it_when_whitespace() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["update", &id, "-a", " alice "]).success();
    assert_eq!(sandbox.issue(&id)["assignee"], "alice");
    sandbox.run(&["update", &id, "-a", "   "]).success();
    assert_eq!(sandbox.issue(&id)["assignee"], json!(null));
}

#[test]
fn update_bumps_updated_at_only_on_change() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let created = sandbox.issue(&id)["updated_at"].clone();
    sandbox
        .run(&["update", &id, "--remove-label", "absent", "-p", "2"])
        .success();
    assert_eq!(sandbox.issue(&id)["updated_at"], created);
    sandbox.run(&["update", &id, "-p", "1"]).success();
    let updated = sandbox.issue(&id)["updated_at"].clone();
    assert!(
        updated.as_str() > created.as_str(),
        "{updated} <= {created}"
    );
}

#[test]
fn update_rejects_closing_status() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["update", &id, "-s", "closed"]);
    run.failure(1, "use 'th close' to close an issue");
    assert_eq!(sandbox.issue(&id)["status"], "open");
}

#[test]
fn update_rejects_status_change_on_closed_issue() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["close", &id]).success();
    for status in ["open", "in_progress"] {
        let run = sandbox.run(&["update", &id, "-s", status]);
        run.failure(1, &format!("{id} is closed"));
    }
}

#[test]
fn update_rejects_parent_cycle() {
    let sandbox = Sandbox::new();
    let epic = sandbox.create("Epic", &[]);
    let child = sandbox.create("Child", &["--parent", &epic]);
    let run = sandbox.run(&["update", &epic, "--parent", &child]);
    run.failure(
        1,
        &format!("parent would create a cycle: {epic} -> {child} -> {epic}"),
    );
    let run = sandbox.run(&["update", &epic, "--parent", &epic]);
    run.failure(1, &format!("{epic} cannot be its own parent"));
}

#[test]
fn update_fails_when_issue_or_parent_unknown() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox
        .run(&["update", "zzzzz", "-p", "1"])
        .failure(1, "issue not found: th-zzzzz");
    let run = sandbox.run(&["update", &id, "--parent", "zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn update_rejects_blank_title() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["update", &id, "--title", " "]);
    run.failure(1, "title must not be empty");
}

#[test]
fn update_rejects_multiline_title() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["update", &id, "--title", "line1\nline2"]);
    run.failure(1, "title must be a single line without control characters");
    assert_eq!(sandbox.issue(&id)["title"], "Fix login");
}

#[test]
fn update_without_changes_or_with_claim_conflicts_is_usage_error() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    for args in [
        vec!["update", &id],
        vec!["update", &id, "--claim", "-s", "open"],
        vec!["update", &id, "--claim", "-a", "alice"],
    ] {
        let run = sandbox.run(&args);
        assert_eq!(run.code, 2, "{args:?}");
        assert_eq!(run.stdout, "");
    }
}

#[test]
fn update_claim_assigns_actor_and_starts_work() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["update", &id, "--claim"]).success();
    assert_eq!(run.stdout, format!("Updated {id}\n"));
    let issue = sandbox.issue(&id);
    assert_eq!(issue["assignee"], "tester");
    assert_eq!(issue["status"], "in_progress");
}

#[test]
fn update_claim_is_no_op_when_actor_holds_claim() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["update", &id, "--claim"]).success();
    let claimed = sandbox.issue(&id);
    sandbox.run(&["update", &id, "--claim"]).success();
    assert_eq!(sandbox.issue(&id), claimed);
}

#[test]
fn update_claim_takes_issue_assigned_to_actor() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &["-a", "tester"]);
    sandbox.run(&["update", &id, "--claim"]).success();
    assert_eq!(sandbox.issue(&id)["status"], "in_progress");
}

#[test]
fn update_claim_fails_when_claimed_by_other_actor() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &["-a", "alice"]);
    let run = sandbox.run(&["update", &id, "--claim", "-p", "0"]);
    run.failure(1, &format!("{id} is claimed by alice"));
    let issue = sandbox.issue(&id);
    assert_eq!(issue["status"], "open");
    assert_eq!(issue["priority"], 2);
}

#[test]
fn update_claim_fails_when_closed() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["close", &id]).success();
    let run = sandbox.run(&["update", &id, "--claim"]);
    run.failure(1, &format!("{id} is closed"));
}

#[test]
fn update_claim_falls_back_to_user_then_unknown() {
    let sandbox = Sandbox::new();
    let by_user = sandbox.create("By user", &[]);
    let by_nobody = sandbox.create("By nobody", &[]);
    let mut command = sandbox.command();
    command.env_remove("THREADS_ACTOR").env("USER", "alice");
    Run::capture(command.args(["update", &by_user, "--claim"])).success();
    let mut command = sandbox.command();
    command.env("THREADS_ACTOR", "").env_remove("USER");
    Run::capture(command.args(["update", &by_nobody, "--claim"])).success();
    assert_eq!(sandbox.issue(&by_user)["assignee"], "alice");
    assert_eq!(sandbox.issue(&by_nobody)["assignee"], "unknown");
}
