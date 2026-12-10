use std::fs;

use crate::sandbox::{Run, Sandbox, assert_same_path};

#[test]
fn init_creates_database_and_gitignore() {
    let sandbox = Sandbox::new();
    assert!(sandbox.store_dir().join("threads.db").is_file());
    let gitignore = fs::read_to_string(sandbox.store_dir().join(".gitignore")).unwrap();
    assert_eq!(gitignore, "*\n");
}

#[test]
fn init_prints_absolute_store_dir() {
    let sandbox = Sandbox::uninitialized();
    let run = sandbox.run(&["init"]).success();
    let expected = format!(
        "Initialized threads store at {}\n",
        sandbox.store_dir().display()
    );
    assert_eq!(run.stdout, expected);
}

#[test]
fn init_prints_json_path() {
    let sandbox = Sandbox::uninitialized();
    let document = sandbox.json(&["init"]);
    let path = sandbox.store_dir().display().to_string();
    assert_eq!(document, serde_json::json!({ "path": path }));
}

#[test]
fn init_fails_when_store_exists() {
    let sandbox = Sandbox::new();
    let message = format!("store already exists at {}", sandbox.store_dir().display());
    sandbox.run(&["init"]).failure(1, &message);
}

#[test]
fn init_creates_dot_threads_in_cwd_without_threads_dir() {
    let sandbox = Sandbox::uninitialized();
    let run = Run::capture(sandbox.command().env_remove("THREADS_DIR").arg("init")).success();
    let store = sandbox.path().join(".threads");
    assert!(store.join("threads.db").is_file());
    let printed = run
        .stdout
        .trim_end()
        .strip_prefix("Initialized threads store at ");
    assert_same_path(printed.unwrap(), store);
}

#[test]
fn init_treats_empty_threads_dir_as_unset() {
    let sandbox = Sandbox::uninitialized();
    Run::capture(sandbox.command().env("THREADS_DIR", "").arg("init")).success();
    assert!(sandbox.path().join(".threads/threads.db").is_file());
}

#[test]
fn init_creates_missing_threads_dir_with_parents() {
    let sandbox = Sandbox::uninitialized();
    let nested = sandbox.path().join("a/b/store");
    Run::capture(sandbox.command().env("THREADS_DIR", &nested).arg("init")).success();
    assert!(nested.join("threads.db").is_file());
}

#[test]
fn init_makes_relative_threads_dir_absolute() {
    let sandbox = Sandbox::uninitialized();
    let run = Run::capture(sandbox.command().env("THREADS_DIR", "rel").arg("init")).success();
    let printed = run
        .stdout
        .trim_end()
        .strip_prefix("Initialized threads store at ");
    assert_same_path(printed.unwrap(), sandbox.path().join("rel"));
}

#[test]
fn init_names_path_when_threads_dir_is_a_file() {
    let sandbox = Sandbox::uninitialized();
    fs::write(sandbox.store_dir(), "").unwrap();
    let run = sandbox.run(&["init"]);
    assert_eq!(run.code, 1);
    let prefix = format!(
        "error: cannot create store at {}: ",
        sandbox.store_dir().display()
    );
    assert!(run.stderr.starts_with(&prefix), "{}", run.stderr);
}
