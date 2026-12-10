use serde_json::json;

use crate::sandbox::{Run, Sandbox};

fn bodies(sandbox: &Sandbox, id: &str) -> Vec<String> {
    let issue = sandbox.issue(id);
    let comments = issue["comments"].as_array().unwrap();
    comments
        .iter()
        .map(|comment| comment["body"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn comment_appends_positional_text() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let run = sandbox.run(&["comment", &id, "Repro on staging"]).success();
    assert_eq!(run.stdout, format!("Commented on {id}\n"));
    sandbox.run(&["comment", &id, "Second note"]).success();
    assert_eq!(bodies(&sandbox, &id), ["Repro on staging", "Second note"]);
}

#[test]
fn comment_prints_issue_object_with_json() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let changed = sandbox.json(&["comment", &id, "Note"]);
    assert_eq!(changed, sandbox.issue(&id));
    assert_eq!(changed["comments"][0]["author"], "tester");
    assert_eq!(changed["comments"][0]["created_at"], changed["updated_at"]);
}

#[test]
fn comment_reads_stdin_when_text_omitted_or_dash() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox
        .run_with_stdin(&["comment", &id], "From stdin\n")
        .success();
    sandbox
        .run_with_stdin(&["comment", &id, "-"], "Line one\nline two\n\n")
        .success();
    assert_eq!(
        bodies(&sandbox, &id),
        ["From stdin", "Line one\nline two\n"]
    );
}

#[test]
fn comment_rejects_blank_body() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    sandbox
        .run(&["comment", &id, "  "])
        .failure(1, "comment must not be empty");
    sandbox
        .run_with_stdin(&["comment", &id], "\n")
        .failure(1, "comment must not be empty");
    assert_eq!(sandbox.issue(&id)["comments"], json!([]));
}

#[test]
fn comment_reports_unknown_id() {
    let run = Sandbox::new().run(&["comment", "zzzzz", "Note"]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn comment_author_falls_back_to_user_then_unknown() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Fix login", &[]);
    let mut command = sandbox.command();
    command.env_remove("THREADS_ACTOR").env("USER", "alice");
    Run::capture(command.args(["comment", &id, "By user"])).success();
    let mut command = sandbox.command();
    command.env("THREADS_ACTOR", "").env_remove("USER");
    Run::capture(command.args(["comment", &id, "By nobody"])).success();
    let comments = sandbox.issue(&id)["comments"].clone();
    assert_eq!(comments[0]["author"], "alice");
    assert_eq!(comments[1]["author"], "unknown");
}
