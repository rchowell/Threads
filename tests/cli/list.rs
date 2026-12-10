use crate::sandbox::Sandbox;

#[test]
fn list_prints_issue_lines_by_priority_then_creation() {
    let sandbox = Sandbox::new();
    let older = sandbox.create("Older", &[]);
    let urgent = sandbox.create("Urgent", &["-p", "0", "-t", "feature"]);
    let newer = sandbox.create("Newer", &["-t", "bug"]);
    sandbox
        .run(&["update", &newer, "-s", "in_progress"])
        .success();
    let expected = format!(
        "{urgent}  P0  open         feature  Urgent\n\
         {older}  P2  open         task     Older\n\
         {newer}  P2  in_progress  bug      Newer\n"
    );
    assert_eq!(sandbox.run(&["list"]).success().stdout, expected);
}

#[test]
fn list_hides_closed_unless_all_or_status_given() {
    let sandbox = Sandbox::new();
    let open = sandbox.create("Open", &[]);
    let closed = sandbox.create("Closed", &[]);
    sandbox.run(&["close", &closed]).success();
    assert_eq!(sandbox.ids(&["list"]), [&*open]);
    assert_eq!(sandbox.ids(&["list", "--all"]), [&*open, &*closed]);
    assert_eq!(sandbox.ids(&["list", "-s", "closed"]), [&*closed]);
}

#[test]
fn list_filters_by_status_type_and_priority() {
    let sandbox = Sandbox::new();
    let bug = sandbox.create("Bug", &["-t", "bug", "-p", "1"]);
    let chore = sandbox.create("Chore", &["-t", "chore", "-p", "3"]);
    let task = sandbox.create("Task", &[]);
    sandbox
        .run(&["update", &task, "-s", "in_progress"])
        .success();
    assert_eq!(sandbox.ids(&["list", "-s", "in_progress"]), [&*task]);
    assert_eq!(
        sandbox.ids(&["list", "-t", "bug", "-t", "chore"]),
        [&*bug, &*chore]
    );
    assert_eq!(sandbox.ids(&["list", "-p", "P3"]), [&*chore]);
    assert_eq!(
        sandbox.ids(&["list", "-t", "bug", "-p", "3"]),
        Vec::<String>::new()
    );
}

#[test]
fn list_filters_by_exact_assignee() {
    let sandbox = Sandbox::new();
    let alice = sandbox.create("Alice's", &["-a", "alice"]);
    sandbox.create("Alicia's", &["-a", "alicia"]);
    assert_eq!(sandbox.ids(&["list", "-a", "alice"]), [&*alice]);
    assert_eq!(sandbox.ids(&["list", "-a", " alice "]), [alice]);
}

#[test]
fn list_requires_every_label() {
    let sandbox = Sandbox::new();
    let both = sandbox.create("Both", &["-l", "ui,auth"]);
    sandbox.create("Only ui", &["-l", "ui"]);
    assert_eq!(sandbox.ids(&["list", "-l", "ui", "-l", "auth"]), [&*both]);
    assert_eq!(sandbox.ids(&["list", "-l", "auth,ui"]), [&*both]);
}

#[test]
fn list_filters_by_direct_parent() {
    let sandbox = Sandbox::new();
    let epic = sandbox.create("Epic", &[]);
    let child = sandbox.create("Child", &["--parent", &epic]);
    sandbox.create("Grandchild", &["--parent", &child]);
    assert_eq!(sandbox.ids(&["list", "--parent", &epic]), [child]);
}

#[test]
fn list_fails_when_parent_unknown() {
    let run = Sandbox::new().run(&["list", "--parent", "zzzzz"]);
    run.failure(1, "issue not found: th-zzzzz");
}

#[test]
fn list_blocked_shows_only_blocked_issues() {
    let sandbox = Sandbox::new();
    let open_blocker = sandbox.create("Blocker", &[]);
    let dependent = sandbox.create("Dependent", &["--blocked-by", &open_blocker]);
    let closed_blocker = sandbox.create("Closed blocker", &[]);
    sandbox.create("Unblocked", &["--blocked-by", &closed_blocker]);
    sandbox.run(&["close", &closed_blocker]).success();
    assert_eq!(sandbox.ids(&["list", "--blocked"]), [dependent]);
}

#[test]
fn list_limit_truncates_sorted_rows() {
    let sandbox = Sandbox::new();
    let backlog = sandbox.create("Backlog", &["-p", "4"]);
    let urgent = sandbox.create("Urgent", &["-p", "1"]);
    let normal = sandbox.create("Normal", &[]);
    assert_eq!(sandbox.ids(&["list", "-n", "2"]), [&*urgent, &*normal]);
    assert_eq!(sandbox.ids(&["list", "-n", "0"]), [urgent, normal, backlog]);
}

#[test]
fn list_prints_nothing_when_empty() {
    let sandbox = Sandbox::new();
    assert_eq!(sandbox.run(&["list"]).success().stdout, "");
    assert_eq!(sandbox.run(&["list", "--json"]).success().stdout, "[]\n");
    assert_eq!(sandbox.run(&["--json", "list"]).success().stdout, "[]\n");
}
