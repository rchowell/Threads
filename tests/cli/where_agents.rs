use std::fs;

use crate::sandbox::{Run, Sandbox, assert_same_path};

/// The fenced snippet in THREADS.md §8, which `th agents` must reproduce byte for byte.
fn spec_snippet() -> &'static str {
    let spec = include_str!("../../THREADS.md");
    let (_before, fenced) = spec.split_once("````markdown\n").unwrap();
    let (snippet, _after) = fenced.split_once("````").unwrap();
    snippet
}

#[test]
fn where_prints_store_dir() {
    let sandbox = Sandbox::new();
    let run = sandbox.run(&["where"]).success();
    assert_eq!(run.stdout, format!("{}\n", sandbox.store_dir().display()));
}

#[test]
fn where_prints_json_path() {
    let sandbox = Sandbox::new();
    let path = sandbox.store_dir().display().to_string();
    assert_eq!(
        sandbox.json(&["where"]),
        serde_json::json!({ "path": path })
    );
}

#[test]
fn where_prints_absolute_path_found_by_walk_up() {
    let sandbox = Sandbox::uninitialized();
    let store = sandbox.path().join(".threads");
    fs::create_dir_all(sandbox.path().join("src/deep")).unwrap();
    Run::capture(sandbox.command().env("THREADS_DIR", &store).arg("init")).success();
    let mut command = sandbox.command();
    command
        .env_remove("THREADS_DIR")
        .current_dir(sandbox.path().join("src/deep"));
    let run = Run::capture(command.arg("where")).success();
    assert!(run.stdout.starts_with('/'));
    assert_same_path(run.stdout.trim_end(), store);
}

#[test]
fn agents_prints_spec_snippet_without_store() {
    let sandbox = Sandbox::uninitialized();
    let run = sandbox.run(&["agents"]).success();
    assert_eq!(run.stdout, spec_snippet());
}

#[test]
fn agents_ignores_json_flag() {
    let sandbox = Sandbox::uninitialized();
    let run = sandbox.run(&["agents", "--json"]).success();
    assert_eq!(run.stdout, spec_snippet());
}
