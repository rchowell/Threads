use serde_json::json;

use crate::sandbox::Sandbox;

/// A sandbox with two open issues: `(sandbox, issue, blocker)`.
fn pair() -> (Sandbox, String, String) {
    let sandbox = Sandbox::new();
    let issue = sandbox.create("Ship release", &[]);
    let blocker = sandbox.create("Fix login", &[]);
    (sandbox, issue, blocker)
}

#[test]
fn dep_add_prints_confirmation_and_records_blocker() {
    let (sandbox, issue, blocker) = pair();
    let run = sandbox.run(&["dep", "add", &issue, &blocker]).success();
    assert_eq!(run.stdout, format!("{issue} blocked by {blocker}\n"));
    assert_eq!(sandbox.issue(&issue)["blocked_by"], json!([blocker]));
    assert_eq!(sandbox.ids(&["list", "--blocked"]), [issue]);
}

#[test]
fn dep_add_prints_issue_object_with_json() {
    let (sandbox, issue, blocker) = pair();
    let changed = sandbox.json(&["dep", "add", &issue, &blocker]);
    assert_eq!(changed, sandbox.issue(&issue));
}

#[test]
fn dep_add_is_no_op_when_dependency_exists() {
    let (sandbox, issue, blocker) = pair();
    let before = sandbox.json(&["dep", "add", &issue, &blocker]);
    let run = sandbox.run(&["dep", "add", &issue, &blocker]).success();
    assert_eq!(run.stdout, format!("{issue} blocked by {blocker}\n"));
    assert_eq!(sandbox.issue(&issue), before);
}

#[test]
fn dep_add_rejects_self_dependency() {
    let (sandbox, issue, _) = pair();
    let run = sandbox.run(&["dep", "add", &issue, &issue]);
    run.failure(1, &format!("{issue} cannot be blocked by itself"));
}

#[test]
fn dep_add_rejects_cycle() {
    let (sandbox, issue, blocker) = pair();
    sandbox.run(&["dep", "add", &issue, &blocker]).success();
    let run = sandbox.run(&["dep", "add", &blocker, &issue]);
    run.failure(
        1,
        &format!("dependency would create a cycle: {blocker} -> {issue} -> {blocker}"),
    );
    assert_eq!(sandbox.issue(&blocker)["blocked_by"], json!([]));
}

#[test]
fn dep_add_reports_unknown_ids() {
    let (sandbox, issue, _) = pair();
    let run = sandbox.run(&["dep", "add", &issue, "zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
    let run = sandbox.run(&["dep", "add", "zzzzz", &issue]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn dep_rm_removes_dependency() {
    let (sandbox, issue, blocker) = pair();
    sandbox.run(&["dep", "add", &issue, &blocker]).success();
    let run = sandbox.run(&["dep", "rm", &issue, &blocker]).success();
    assert_eq!(
        run.stdout,
        format!("{issue} no longer blocked by {blocker}\n")
    );
    assert_eq!(sandbox.issue(&issue)["blocked_by"], json!([]));
}

#[test]
fn dep_rm_is_no_op_when_dependency_absent() {
    let (sandbox, issue, blocker) = pair();
    let before = sandbox.issue(&issue);
    let changed = sandbox.json(&["dep", "rm", &issue, &blocker]);
    assert_eq!(changed, before);
}

#[test]
fn dep_rm_reports_unknown_ids() {
    let (sandbox, issue, _) = pair();
    let run = sandbox.run(&["dep", "rm", &issue, "zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
    let run = sandbox.run(&["dep", "rm", "zzzzz", &issue]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn dep_rm_reports_issue_before_blocker_when_both_unknown() {
    let run = Sandbox::new().run(&["dep", "rm", "yyyyy", "zzzzz"]);
    run.failure(1, "issue not found: th-yyyyy");
}
