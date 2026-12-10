use std::io::{BufRead, BufReader};
use std::process::Stdio;

use serde_json::{Value, json};

use crate::sandbox::{Run, Sandbox};

/// A complete, valid Issue object for `th-{suffix}`.
fn record(suffix: &str) -> Value {
    json!({
        "id": format!("th-{suffix}"),
        "title": format!("Issue {suffix}"),
        "description": "",
        "status": "open",
        "type": "task",
        "priority": 2,
        "assignee": null,
        "parent": null,
        "labels": [],
        "blocked_by": [],
        "created_at": "2026-01-01T00:00:00.000000Z",
        "updated_at": "2026-01-01T00:00:00.000000Z",
        "closed_at": null,
        "close_reason": null,
        "comments": [],
    })
}

fn jsonl(records: &[Value]) -> String {
    records
        .iter()
        .map(|record| record.to_string() + "\n")
        .collect()
}

fn export(sandbox: &Sandbox) -> String {
    sandbox.run(&["export"]).success().stdout
}

/// Every field kind in use: labels, deps, parent, comments, and a closed issue with a reason.
fn populated() -> Sandbox {
    let sandbox = Sandbox::new();
    let epic = sandbox.create("Epic", &["-t", "epic", "-l", "q4"]);
    let blocker = sandbox.create("Blocker", &["-a", "alice", "-p", "0"]);
    let flags = [
        "--parent",
        &epic,
        "--blocked-by",
        &blocker,
        "-d",
        "Details\n",
    ];
    let id = sandbox.create("Login fails", &flags);
    sandbox.run(&["comment", &id, "Repro on staging"]).success();
    sandbox
        .run(&["close", &blocker, "-r", "fixed upstream"])
        .success();
    sandbox
}

#[test]
fn export_prints_id_sorted_jsonl_including_closed() {
    let sandbox = populated();
    let stdout = export(&sandbox);
    let ids: Vec<String> = stdout
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["id"].to_string())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids.len(), 3);
    assert_eq!(ids, sorted);
    assert!(stdout.ends_with('\n'));
    assert!(stdout.contains("\"status\":\"closed\""));
}

/// The export is larger than any pipe buffer, so `th` is still writing when the
/// reader goes away and must see `EPIPE` (PLAN §11.22).
#[test]
fn export_exits_zero_silently_when_reader_closes_early() {
    let sandbox = Sandbox::new();
    let records: Vec<Value> = (0..400)
        .map(|index| record(&format!("{index:05}")))
        .collect();
    sandbox
        .run_with_stdin(&["import"], &jsonl(&records))
        .success();
    let mut child = sandbox
        .command()
        .arg("export")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first_line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first_line)
        .unwrap();
    assert!(
        first_line.starts_with("{\"id\":\"th-00000\""),
        "{first_line}"
    );
    let run = Run::from_output(child.wait_with_output().unwrap());
    assert_eq!(run.code, 0);
    assert_eq!(run.stderr, "");
}

#[test]
fn export_ignores_json_flag() {
    let sandbox = populated();
    let run = sandbox.run(&["--json", "export"]).success();
    assert_eq!(run.stdout, export(&sandbox));
}

#[test]
fn import_restores_export_byte_for_byte_into_fresh_store() {
    let exported = export(&populated());
    let fresh = Sandbox::new();
    let run = fresh.run_with_stdin(&["import"], &exported).success();
    assert_eq!(run.stdout, "Imported 3 issues (3 added, 0 updated)\n");
    assert_eq!(export(&fresh), exported);
}

#[test]
fn import_of_own_export_updates_without_changing_anything() {
    let sandbox = populated();
    let exported = export(&sandbox);
    let run = sandbox.run_with_stdin(&["--json", "import"], &exported);
    assert_eq!(run.success().stdout, "{\"added\":0,\"updated\":3}\n");
    assert_eq!(export(&sandbox), exported);
}

#[test]
fn import_replaces_existing_and_keeps_absent_issues() {
    let sandbox = Sandbox::new();
    let kept = sandbox.create("Kept", &[]);
    let mut replaced = record("aaaaa");
    sandbox
        .run_with_stdin(&["import"], &jsonl(&[replaced.clone()]))
        .success();
    replaced["labels"] = json!(["new"]);
    let input = jsonl(&[replaced, record("bbbbb")]);
    let run = sandbox.run_with_stdin(&["import"], &input).success();
    assert_eq!(run.stdout, "Imported 2 issues (1 added, 1 updated)\n");
    assert_eq!(sandbox.issue("th-aaaaa")["labels"], json!(["new"]));
    assert_eq!(sandbox.issue(&kept)["title"], "Kept");
}

#[test]
fn import_skips_blank_lines() {
    let sandbox = Sandbox::new();
    let input = format!("\n{}  \n\n{}", record("aaaaa"), record("bbbbb"));
    let run = sandbox.run_with_stdin(&["import"], &input).success();
    assert_eq!(run.stdout, "Imported 2 issues (2 added, 0 updated)\n");
}

#[test]
fn import_reports_line_of_bad_field_and_changes_nothing() {
    let sandbox = Sandbox::new();
    let mut bad = record("bbbbb");
    bad["status"] = json!("blocked");
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[record("aaaaa"), bad]));
    run.failure(1, "line 2: unknown status \"blocked\"");
    assert_eq!(export(&sandbox), "");
}

#[test]
fn import_reports_invalid_json_with_line() {
    let input = format!("{}\n\n{{\"id\":", record("aaaaa"));
    let run = Sandbox::new().run_with_stdin(&["import"], &input);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.starts_with("error: line 3: invalid JSON: "),
        "{}",
        run.stderr
    );
}

#[test]
fn import_rejects_missing_and_unknown_keys() {
    let sandbox = Sandbox::new();
    let mut missing = record("aaaaa");
    missing.as_object_mut().unwrap().remove("assignee");
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[missing]));
    run.failure(1, "line 1: missing field `assignee`");
    let mut unknown = record("aaaaa");
    unknown["extra"] = json!(1);
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[unknown]));
    assert_eq!(run.code, 1);
    assert!(
        run.stderr
            .starts_with("error: line 1: unknown field `extra`"),
        "{}",
        run.stderr
    );
}

#[test]
fn import_rejects_invariant_violation() {
    let mut closed = record("aaaaa");
    closed["status"] = json!("closed");
    let run = Sandbox::new().run_with_stdin(&["import"], &jsonl(&[closed]));
    run.failure(
        1,
        "line 1: closed_at must be set if and only if status is closed",
    );
}

#[test]
fn import_rejects_multiline_title_with_line() {
    let mut multiline = record("bbbbb");
    multiline["title"] = json!("line1\nline2");
    let input = jsonl(&[record("aaaaa"), multiline]);
    let run = Sandbox::new().run_with_stdin(&["import"], &input);
    run.failure(
        1,
        "line 2: title must be a single line without control characters",
    );
}

#[test]
fn import_rejects_whitespace_assignee_like_empty() {
    let sandbox = Sandbox::new();
    for assignee in ["", "  "] {
        let mut blank = record("aaaaa");
        blank["assignee"] = json!(assignee);
        let run = sandbox.run_with_stdin(&["import"], &jsonl(&[blank]));
        run.failure(1, "line 1: assignee must not be empty (use null)");
    }
}

#[test]
fn import_trims_assignee() {
    let sandbox = Sandbox::new();
    let mut padded = record("aaaaa");
    padded["assignee"] = json!(" alice ");
    sandbox
        .run_with_stdin(&["import"], &jsonl(&[padded]))
        .success();
    assert_eq!(sandbox.issue("th-aaaaa")["assignee"], "alice");
}

#[test]
fn import_summary_is_singular_only_for_one_issue() {
    let sandbox = Sandbox::new();
    let one = sandbox.run_with_stdin(&["import"], &jsonl(&[record("aaaaa")]));
    assert_eq!(
        one.success().stdout,
        "Imported 1 issue (1 added, 0 updated)\n"
    );
    let none = sandbox.run_with_stdin(&["import"], "").success();
    assert_eq!(none.stdout, "Imported 0 issues (0 added, 0 updated)\n");
}

#[test]
fn import_rolls_back_everything_on_dangling_reference() {
    let sandbox = Sandbox::new();
    let mut dangling = record("bbbbb");
    dangling["blocked_by"] = json!(["th-zzzzz"]);
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[record("aaaaa"), dangling]));
    run.failure(1, "line 2: issue not found: th-zzzzz");
    assert_eq!(export(&sandbox), "");
}

#[test]
fn import_accepts_forward_references() {
    let sandbox = Sandbox::new();
    let mut child = record("aaaaa");
    child["parent"] = json!("th-bbbbb");
    child["blocked_by"] = json!(["th-bbbbb"]);
    let input = jsonl(&[child, record("bbbbb")]);
    sandbox.run_with_stdin(&["import"], &input).success();
    assert_eq!(sandbox.ids(&["list", "--blocked"]), ["th-aaaaa"]);
}

#[test]
fn import_rejects_cycle_across_lines() {
    let sandbox = Sandbox::new();
    let mut first = record("aaaaa");
    first["blocked_by"] = json!(["th-bbbbb"]);
    let mut second = record("bbbbb");
    second["blocked_by"] = json!(["th-aaaaa"]);
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[first, second]));
    run.failure(
        1,
        "line 1: dependency would create a cycle: th-aaaaa -> th-bbbbb -> th-aaaaa",
    );
    assert_eq!(export(&sandbox), "");
}

#[test]
fn import_rejects_parent_cycle_across_lines() {
    let mut first = record("aaaaa");
    first["parent"] = json!("th-bbbbb");
    let mut second = record("bbbbb");
    second["parent"] = json!("th-aaaaa");
    let run = Sandbox::new().run_with_stdin(&["import"], &jsonl(&[first, second]));
    run.failure(
        1,
        "line 1: parent would create a cycle: th-aaaaa -> th-bbbbb -> th-aaaaa",
    );
}

#[test]
fn import_applies_duplicate_ids_in_order() {
    let sandbox = Sandbox::new();
    let mut later = record("aaaaa");
    later["title"] = json!("Later");
    let run = sandbox.run_with_stdin(&["import"], &jsonl(&[record("aaaaa"), later]));
    assert_eq!(
        run.success().stdout,
        "Imported 2 issues (1 added, 1 updated)\n"
    );
    assert_eq!(sandbox.issue("th-aaaaa")["title"], "Later");
}
