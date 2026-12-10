use crate::sandbox::Sandbox;

#[test]
fn ready_excludes_in_progress_blocked_and_closed() {
    let sandbox = Sandbox::new();
    let ready = sandbox.create("Ready", &[]);
    let claimed = sandbox.create("Claimed", &[]);
    sandbox.run(&["update", &claimed, "--claim"]).success();
    sandbox.create("Blocked", &["--blocked-by", &ready]);
    let closed = sandbox.create("Closed", &[]);
    sandbox.run(&["close", &closed]).success();
    let expected = format!("{ready}  P2  open         task     Ready\n");
    assert_eq!(sandbox.run(&["ready"]).success().stdout, expected);
}

#[test]
fn ready_includes_issue_whose_blocker_is_closed() {
    let sandbox = Sandbox::new();
    let blocker = sandbox.create("Blocker", &[]);
    let dependent = sandbox.create("Dependent", &["--blocked-by", &blocker]);
    sandbox.run(&["close", &blocker]).success();
    assert_eq!(sandbox.ids(&["ready"]), [dependent]);
}

#[test]
fn ready_includes_child_of_blocked_parent() {
    let sandbox = Sandbox::new();
    let blocker = sandbox.create("Blocker", &["-p", "0"]);
    let epic = sandbox.create("Epic", &["--blocked-by", &blocker]);
    let child = sandbox.create("Child", &["--parent", &epic]);
    assert_eq!(sandbox.ids(&["ready"]), [blocker, child]);
}

#[test]
fn ready_filters_by_assignee_label_and_type() {
    let sandbox = Sandbox::new();
    let match_all = sandbox.create("All", &["-a", "alice", "-l", "ui,auth", "-t", "bug"]);
    sandbox.create(
        "Other assignee",
        &["-a", "bob", "-l", "ui,auth", "-t", "bug"],
    );
    sandbox.create("Missing label", &["-a", "alice", "-l", "ui", "-t", "bug"]);
    let feature = sandbox.create(
        "Feature",
        &["-a", "alice", "-l", "ui,auth", "-t", "feature"],
    );
    let filters = ["ready", "-a", " alice ", "-l", "ui", "-l", "auth"];
    assert_eq!(sandbox.ids(&filters), [&*match_all, &*feature]);
    assert_eq!(
        sandbox.ids(&[&filters[..], &["-t", "bug"]].concat()),
        [&*match_all]
    );
    let both_types = [&filters[..], &["-t", "bug", "-t", "feature"]].concat();
    assert_eq!(sandbox.ids(&both_types), [match_all, feature]);
}

#[test]
fn ready_limit_keeps_most_urgent() {
    let sandbox = Sandbox::new();
    sandbox.create("Later", &["-p", "3"]);
    let urgent = sandbox.create("Urgent", &["-p", "P0"]);
    assert_eq!(sandbox.ids(&["ready", "-n", "1"]), [urgent]);
}

#[test]
fn ready_prints_nothing_when_no_work() {
    let sandbox = Sandbox::new();
    let claimed = sandbox.create("Claimed", &[]);
    sandbox.run(&["update", &claimed, "--claim"]).success();
    assert_eq!(sandbox.run(&["ready"]).success().stdout, "");
    assert_eq!(sandbox.run(&["ready", "--json"]).success().stdout, "[]\n");
}
