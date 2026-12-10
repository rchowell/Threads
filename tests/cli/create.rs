use serde_json::json;

use crate::sandbox::Sandbox;

fn is_issue_id(text: &str) -> bool {
    text.strip_prefix("th-").is_some_and(|suffix| {
        suffix.len() == 5
            && suffix
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
    })
}

#[test]
fn create_prints_only_the_new_id() {
    let run = Sandbox::new().run(&["create", "Fix login"]).success();
    let id = run.stdout.strip_suffix('\n').unwrap();
    assert!(is_issue_id(id), "unexpected stdout: {:?}", run.stdout);
}

#[test]
fn create_applies_defaults() {
    let sandbox = Sandbox::new();
    let issue = sandbox.issue(&sandbox.create("  Fix login  ", &[]));
    assert_eq!(issue["title"], "Fix login");
    assert_eq!(issue["description"], "");
    assert_eq!(issue["status"], "open");
    assert_eq!(issue["type"], "task");
    assert_eq!(issue["priority"], 2);
    for key in ["assignee", "parent", "closed_at", "close_reason"] {
        assert_eq!(issue[key], json!(null), "{key}");
    }
    for key in ["labels", "blocked_by", "comments"] {
        assert_eq!(issue[key], json!([]), "{key}");
    }
    assert_eq!(issue["created_at"], issue["updated_at"]);
}

#[test]
fn create_sets_every_field_from_flags() {
    let sandbox = Sandbox::new();
    let flags = [
        "-d", "Details", "-t", "bug", "-p", "P1", "-a", "alice", "-l", "b,a", "-l", "c",
    ];
    let issue = sandbox.issue(&sandbox.create("Fix login", &flags));
    assert_eq!(issue["description"], "Details");
    assert_eq!(issue["type"], "bug");
    assert_eq!(issue["priority"], 1);
    assert_eq!(issue["assignee"], "alice");
    assert_eq!(issue["labels"], json!(["a", "b", "c"]));
}

#[test]
fn create_reads_description_from_stdin() {
    let sandbox = Sandbox::new();
    let run = sandbox
        .run_with_stdin(
            &["create", "Fix login", "-d", "-"],
            "# Steps\n\n1. log in\n",
        )
        .success();
    let issue = sandbox.issue(run.stdout.trim_end());
    assert_eq!(issue["description"], "# Steps\n\n1. log in");
}

#[test]
fn create_resolves_parent_and_blockers_from_lenient_ids() {
    let sandbox = Sandbox::new();
    let parent = sandbox.create("Epic", &[]);
    let blocker = sandbox.create("Blocker", &[]);
    let bare_parent = parent.strip_prefix("th-").unwrap().to_uppercase();
    let flags = ["--parent", &bare_parent, "--blocked-by", &blocker];
    let issue = sandbox.issue(&sandbox.create("Child", &flags));
    assert_eq!(issue["parent"], json!(parent));
    assert_eq!(issue["blocked_by"], json!([blocker]));
}

#[test]
fn create_treats_empty_assignee_as_unassigned() {
    let sandbox = Sandbox::new();
    let issue = sandbox.issue(&sandbox.create("Fix login", &["-a", ""]));
    assert_eq!(issue["assignee"], json!(null));
}

#[test]
fn create_trims_assignee_and_treats_whitespace_as_unassigned() {
    let sandbox = Sandbox::new();
    let blank = sandbox.issue(&sandbox.create("Fix login", &["-a", " \t "]));
    assert_eq!(blank["assignee"], json!(null));
    let padded = sandbox.issue(&sandbox.create("Fix login", &["-a", " alice "]));
    assert_eq!(padded["assignee"], "alice");
}

#[test]
fn create_changes_nothing_when_parent_unknown() {
    let sandbox = Sandbox::new();
    let run = sandbox.run(&["create", "Child", "--parent", "zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
    assert_eq!(sandbox.ids(&["list", "--all"]), Vec::<String>::new());
}

#[test]
fn create_fails_when_blocker_unknown() {
    let sandbox = Sandbox::new();
    let run = sandbox.run(&["create", "Child", "--blocked-by", "th-zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn create_rejects_blank_title() {
    let run = Sandbox::new().run(&["create", "   "]);
    run.failure(1, "title must not be empty");
}

#[test]
fn create_rejects_multiline_title() {
    let sandbox = Sandbox::new();
    for title in ["line1\nline2", "a\rb", "a\tb"] {
        let run = sandbox.run(&["create", title]);
        run.failure(1, "title must be a single line without control characters");
    }
    assert_eq!(sandbox.ids(&["list", "--all"]), Vec::<String>::new());
}

#[test]
fn create_rejects_invalid_label() {
    let run = Sandbox::new().run(&["create", "Fix login", "-l", "two words"]);
    run.failure(
        1,
        "invalid label \"two words\": labels cannot contain whitespace or commas",
    );
}

#[test]
fn create_rejects_unknown_type_as_usage_error() {
    let run = Sandbox::new().run(&["create", "Fix login", "-t", "nope"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
}

#[test]
fn create_prints_issue_object_with_json_before_or_after_subcommand() {
    let sandbox = Sandbox::new();
    let before = sandbox.json(&["create", "First"]);
    let run = sandbox.run(&["create", "Second", "--json"]).success();
    let after: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(before["title"], "First");
    assert_eq!(after["title"], "Second");
    assert_eq!(sandbox.issue(after["id"].as_str().unwrap()), after);
}
