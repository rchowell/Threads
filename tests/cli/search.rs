use crate::sandbox::Sandbox;

#[test]
fn search_matches_title_and_description_case_insensitively() {
    let sandbox = Sandbox::new();
    let in_title = sandbox.create("Login FAILS with SSO", &[]);
    let in_description = sandbox.create("Auth bug", &["-d", "Sometimes LOGIN fails on mobile"]);
    sandbox.create("Unrelated", &["-d", "fail"]);
    assert_eq!(
        sandbox.ids(&["search", "login Fails"]),
        [in_title, in_description]
    );
}

#[test]
fn search_matches_comment_body() {
    let sandbox = Sandbox::new();
    let commented = sandbox.create("Auth bug", &[]);
    sandbox.create("Unrelated", &[]);
    sandbox
        .run(&["comment", &commented, "Repro on STAGING"])
        .success();
    assert_eq!(sandbox.ids(&["search", "staging"]), [commented]);
}

#[test]
fn search_prints_issue_lines() {
    let sandbox = Sandbox::new();
    let id = sandbox.create("Add CSV export", &["-t", "feature", "-p", "1"]);
    let expected = format!("{id}  P1  open         feature  Add CSV export\n");
    assert_eq!(sandbox.run(&["search", "csv"]).success().stdout, expected);
}

#[test]
fn search_hides_closed_unless_all() {
    let sandbox = Sandbox::new();
    let open = sandbox.create("Export open", &[]);
    let closed = sandbox.create("Export closed", &[]);
    sandbox.run(&["close", &closed]).success();
    assert_eq!(sandbox.ids(&["search", "export"]), [&*open]);
    assert_eq!(sandbox.ids(&["search", "export", "--all"]), [open, closed]);
}

#[test]
fn search_limit_truncates_sorted_rows() {
    let sandbox = Sandbox::new();
    sandbox.create("Export later", &["-p", "4"]);
    let urgent = sandbox.create("Export now", &["-p", "0"]);
    assert_eq!(sandbox.ids(&["search", "export", "-n", "1"]), [urgent]);
}

#[test]
fn search_prints_nothing_without_hits() {
    let sandbox = Sandbox::new();
    sandbox.create("Export", &[]);
    assert_eq!(sandbox.run(&["search", "import"]).success().stdout, "");
    assert_eq!(
        sandbox
            .run(&["--json", "search", "import"])
            .success()
            .stdout,
        "[]\n"
    );
}
