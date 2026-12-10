use std::fs;

use crate::sandbox::{Run, Sandbox};

#[test]
fn help_lists_commands_and_exits_zero() {
    let run = Sandbox::uninitialized().run(&["--help"]).success();
    for command in ["init", "create", "ready", "dep", "agents"] {
        assert!(
            run.stdout.contains(command),
            "--help should mention {command}"
        );
    }
}

#[test]
fn version_prints_crate_version_and_exits_zero() {
    let run = Sandbox::uninitialized().run(&["--version"]).success();
    assert_eq!(run.stdout, format!("th {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_flag_is_usage_error_with_empty_stdout() {
    let run = Sandbox::new().run(&["list", "--bogus"]);
    run.failure(2, "unexpected argument '--bogus' found");
}

#[test]
fn missing_store_is_reported() {
    let sandbox = Sandbox::uninitialized();
    let run = Run::capture(sandbox.command().env_remove("THREADS_DIR").arg("where"));
    run.failure(1, "no threads store found (run 'th init')");
}

#[test]
fn directory_without_database_is_not_a_store() {
    let sandbox = Sandbox::uninitialized();
    fs::create_dir(sandbox.path().join(".threads")).unwrap();
    let run = Run::capture(sandbox.command().env_remove("THREADS_DIR").arg("where"));
    run.failure(1, "no threads store found (run 'th init')");
}

#[test]
fn threads_dir_without_store_is_reported() {
    let sandbox = Sandbox::uninitialized();
    let message = format!(
        "THREADS_DIR is not a threads store: {}",
        sandbox.store_dir().display()
    );
    sandbox.run(&["where"]).failure(1, &message);
}

#[test]
fn threads_dir_takes_precedence_over_walk_up() {
    let sandbox = Sandbox::new();
    Run::capture(sandbox.command().env_remove("THREADS_DIR").arg("init")).success();
    let run = sandbox.run(&["where"]).success();
    assert_eq!(run.stdout, format!("{}\n", sandbox.store_dir().display()));
}

#[test]
fn json_flag_works_before_and_after_subcommand() {
    let sandbox = Sandbox::new();
    let before = sandbox.run(&["--json", "where"]).success();
    let after = sandbox.run(&["where", "--json"]).success();
    assert!(before.stdout.starts_with("{\"path\":"));
    assert_eq!(before.stdout, after.stdout);
}

#[test]
fn runtime_errors_stay_plain_text_in_json_mode() {
    let sandbox = Sandbox::uninitialized();
    let message = format!(
        "THREADS_DIR is not a threads store: {}",
        sandbox.store_dir().display()
    );
    sandbox.run(&["--json", "where"]).failure(1, &message);
}

#[test]
fn missing_subcommand_is_usage_error_not_help() {
    let sandbox = Sandbox::new();
    for args in [&[][..], &["dep"]] {
        let run = sandbox.run(args);
        assert_eq!(run.code, 2, "{args:?}");
        assert_eq!(run.stdout, "");
        assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
    }
}
