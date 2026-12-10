use serde_json::Value;

use crate::sandbox::Sandbox;

fn statuses(sandbox: &Sandbox, ids: &[&str]) -> Vec<String> {
    ids.iter()
        .map(|id| sandbox.issue(id)["status"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn close_prints_one_line_per_id() {
    let sandbox = Sandbox::new();
    let first = sandbox.create("First", &[]);
    let second = sandbox.create("Second", &[]);
    let run = sandbox.run(&["close", &first, &second]).success();
    assert_eq!(run.stdout, format!("Closed {first}\nClosed {second}\n"));
    assert_eq!(statuses(&sandbox, &[&first, &second]), ["closed", "closed"]);
}

#[test]
fn close_prints_issue_array_with_json() {
    let sandbox = Sandbox::new();
    let first = sandbox.create("First", &[]);
    let second = sandbox.create("Second", &[]);
    let closed = sandbox.json(&["close", &second, &first]);
    assert_eq!(closed[0]["id"], *second);
    assert_eq!(closed[1]["id"], *first);
    assert_eq!(closed[1], sandbox.issue(&first));
}

#[test]
fn close_sets_reason_and_closed_at() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox
        .run(&["close", &id, "-r", "fixed upstream"])
        .success();
    let issue = sandbox.issue(&id);
    assert_eq!(issue["status"], "closed");
    assert_eq!(issue["close_reason"], "fixed upstream");
    assert_eq!(issue["closed_at"], issue["updated_at"]);
}

#[test]
fn close_treats_empty_reason_as_none() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["close", &id, "-r", ""]).success();
    assert_eq!(sandbox.issue(&id)["close_reason"], Value::Null);
}

#[test]
fn close_changes_nothing_when_any_id_already_closed() {
    let sandbox = Sandbox::new();
    let open = sandbox.create("Open", &[]);
    let closed = sandbox.create("Closed", &[]);
    sandbox.run(&["close", &closed]).success();
    let run = sandbox.run(&["close", &open, &closed]);
    run.failure(1, &format!("{closed} is already closed"));
    assert_eq!(statuses(&sandbox, &[&open]), ["open"]);
}

#[test]
fn close_changes_nothing_when_any_id_unknown() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Open", &[]);
    sandbox
        .run(&["close", &id, "zzzzz"])
        .failure(1, "issue not found: th-zzzzz");
    assert_eq!(statuses(&sandbox, &[&id]), ["open"]);
}

#[test]
fn close_ignores_repeated_ids() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["close", &id, &id.to_uppercase()]).success();
    assert_eq!(run.stdout, format!("Closed {id}\n"));
}

#[test]
fn close_allows_blocked_issue_with_open_children() {
    let sandbox = Sandbox::new();
    let blocker = sandbox.create("Blocker", &[]);
    let epic = sandbox.create("Epic", &["--blocked-by", &blocker]);
    let child = sandbox.create("Child", &["--parent", &epic]);
    sandbox.run(&["close", &epic]).success();
    assert_eq!(
        statuses(&sandbox, &[&epic, &blocker, &child]),
        ["closed", "open", "open"]
    );
}

#[test]
fn reopen_clears_close_fields() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox.run(&["close", &id, "-r", "wontfix"]).success();
    let run = sandbox.run(&["reopen", &id]).success();
    assert_eq!(run.stdout, format!("Reopened {id}\n"));
    let issue = sandbox.issue(&id);
    assert_eq!(issue["status"], "open");
    assert_eq!(issue["closed_at"], Value::Null);
    assert_eq!(issue["close_reason"], Value::Null);
}

#[test]
fn reopen_prints_issue_array_with_json() {
    let sandbox = Sandbox::new();
    let first = sandbox.create("First", &[]);
    let second = sandbox.create("Second", &[]);
    sandbox.run(&["close", &first, &second]).success();
    let reopened = sandbox.json(&["reopen", &first, &second]);
    assert_eq!(reopened[0], sandbox.issue(&first));
    assert_eq!(reopened[1]["status"], "open");
}

#[test]
fn reopen_changes_nothing_when_any_id_not_closed() {
    let sandbox = Sandbox::new();
    let closed = sandbox.create("Closed", &[]);
    let open = sandbox.create("Open", &[]);
    sandbox.run(&["close", &closed]).success();
    let run = sandbox.run(&["reopen", &closed, &open]);
    run.failure(1, &format!("{open} is not closed"));
    assert_eq!(statuses(&sandbox, &[&closed]), ["closed"]);
}
