use serde_json::json;

use crate::sandbox::Sandbox;

/// `2026-12-08T17:14:58.641076Z` → `2026-12-08T17:14:58Z`, as the detail block prints it.
fn seconds(timestamp: &serde_json::Value) -> String {
    let (seconds, _fraction) = timestamp.as_str().unwrap().split_once('.').unwrap();
    format!("{seconds}Z")
}

/// A closed, commented issue that uses every detail line: `[id, parent, blocker,
/// dependent, child]`.
fn fully_related(sandbox: &Sandbox) -> [String; 5] {
    let parent = sandbox.create("Epic", &[]);
    let blocker = sandbox.create("Blocker", &[]);
    let flags = [
        "-t",
        "bug",
        "-p",
        "1",
        "-a",
        "alice",
        "-l",
        "ui,auth",
        "--parent",
        &parent,
        "--blocked-by",
        &blocker,
        "-d",
        "Steps to reproduce\n\n",
    ];
    let id = sandbox.create("Login fails", &flags);
    let dependent = sandbox.create("Dependent", &["--blocked-by", &id]);
    let child = sandbox.create("Child", &["--parent", &id]);
    sandbox
        .run(&["comment", &id, "Repro on staging\n"])
        .success();
    sandbox
        .run(&["close", &id, "-r", "fixed upstream"])
        .success();
    [id, parent, blocker, dependent, child]
}

#[test]
fn show_prints_detail_block_with_every_line_kind() {
    let sandbox = Sandbox::new();
    let [id, parent, blocker, dependent, child] = fully_related(&sandbox);
    let issue = sandbox.issue(&id);
    let expected = format!(
        "{id}  Login fails\n\
         status: closed   type: bug   priority: P1   assignee: alice\n\
         parent: {parent}\n\
         labels: auth, ui\n\
         blocked by: {blocker} (open) Blocker\n\
         blocks: {dependent} (open) Dependent\n\
         children: {child} (open) Child\n\
         created: {created}   updated: {updated}\n\
         closed: {closed} (fixed upstream)\n\
         \n\
         Steps to reproduce\n\
         \n\
         -- tester, {commented}\n\
         Repro on staging\n",
        created = seconds(&issue["created_at"]),
        updated = seconds(&issue["updated_at"]),
        closed = seconds(&issue["closed_at"]),
        commented = seconds(&issue["comments"][0]["created_at"]),
    );
    assert_eq!(sandbox.run(&["show", &id]).success().stdout, expected);
}

#[test]
fn show_omits_empty_lines() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Plain", &[]);
    let stdout = sandbox.run(&["show", &id]).success().stdout;
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    assert_eq!(lines[0], format!("{id}  Plain"));
    assert_eq!(
        lines[1],
        "status: open   type: task   priority: P2   assignee: -"
    );
    assert!(lines[2].starts_with("created: "));
}

#[test]
fn show_separates_blocks_with_blank_line() {
    let sandbox = Sandbox::new();
    let first = sandbox.create("First", &[]);
    let second = sandbox.create("Second", &[]);
    let one = |id: &str| sandbox.run(&["show", id]).success().stdout;
    let both = sandbox.run(&["show", &first, &second]).success().stdout;
    assert_eq!(both, format!("{}\n{}", one(&first), one(&second)));
}

#[test]
fn show_json_keeps_argument_order_and_duplicates() {
    let sandbox = Sandbox::new();
    let first = sandbox.create("First", &[]);
    let second = sandbox.create("Second", &[]);
    let shown = sandbox.json(&["show", &second, &first, &second]);
    let ids: Vec<&str> = shown
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [&*second, &*first, &*second]);
    assert_eq!(shown[1]["title"], "First");
    assert_eq!(shown[1]["blocked_by"], json!([]));
}

#[test]
fn show_resolves_uppercase_and_unprefixed_ids() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("First", &[]);
    let suffix = id.strip_prefix("th-").unwrap();
    let canonical = sandbox.run(&["show", &id]).success().stdout;
    for input in [suffix.to_owned(), suffix.to_uppercase(), id.to_uppercase()] {
        assert_eq!(sandbox.run(&["show", &input]).success().stdout, canonical);
    }
}

#[test]
fn show_prints_nothing_when_any_id_unknown() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("First", &[]);
    let run = sandbox.run(&["show", &id, "ZZZZZ"]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn show_reports_malformed_id_as_not_found() {
    let run = Sandbox::new().run(&["show", "th-!!"]);
    run.failure(1, "issue not found: th-!!");
}
