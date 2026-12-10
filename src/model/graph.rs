use std::collections::{HashMap, VecDeque};
use std::iter;

use super::{IssueId, Snapshot};
use crate::error::{CycleKind, Error, Result};

/// Breadth-first search; returns the shortest `[start, …, goal]`, or `None`.
pub fn find_path(
    start: &IssueId,
    goal: &IssueId,
    next: impl Fn(&IssueId) -> Vec<IssueId>,
) -> Option<Vec<IssueId>> {
    let mut previous: HashMap<IssueId, IssueId> = HashMap::new();
    let mut queue = VecDeque::from([start.clone()]);
    while let Some(current) = queue.pop_front() {
        if current == *goal {
            return Some(trace_back(&previous, current));
        }
        for neighbor in next(&current) {
            if neighbor != *start && !previous.contains_key(&neighbor) {
                previous.insert(neighbor.clone(), current.clone());
                queue.push_back(neighbor);
            }
        }
    }
    None
}

fn trace_back(previous: &HashMap<IssueId, IssueId>, goal: IssueId) -> Vec<IssueId> {
    let mut path = vec![goal];
    while let Some(step) = path.last().and_then(|id| previous.get(id)) {
        path.push(step.clone());
    }
    path.reverse();
    path
}

impl Snapshot {
    /// §3.2: both exist, differ, and `blocker` cannot already reach `issue`.
    pub fn check_dependency(&self, issue: &IssueId, blocker: &IssueId) -> Result<()> {
        self.require(issue)?;
        self.require(blocker)?;
        if issue == blocker {
            return Err(Error::invalid(format!(
                "{issue} cannot be blocked by itself"
            )));
        }
        let path = find_path(blocker, issue, |id| self.blockers_of(id));
        check_no_cycle(CycleKind::Dependency, issue, path)
    }

    /// §3.3: both exist, differ, and `child` is not among `parent`'s ancestors.
    pub fn check_parent(&self, child: &IssueId, parent: &IssueId) -> Result<()> {
        self.require(child)?;
        self.require(parent)?;
        if child == parent {
            return Err(Error::invalid(format!("{child} cannot be its own parent")));
        }
        let path = find_path(parent, child, |id| self.parent_of(id));
        check_no_cycle(CycleKind::Parent, child, path)
    }

    fn blockers_of(&self, id: &IssueId) -> Vec<IssueId> {
        self.get(id)
            .map(|issue| issue.blocked_by.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn parent_of(&self, id: &IssueId) -> Vec<IssueId> {
        self.get(id)
            .and_then(|issue| issue.parent.clone())
            .into_iter()
            .collect()
    }
}

/// A path back to `origin` closes a cycle `origin -> … -> origin`.
fn check_no_cycle(kind: CycleKind, origin: &IssueId, path: Option<Vec<IssueId>>) -> Result<()> {
    path.map_or(Ok(()), |path| {
        Err(Error::Cycle {
            kind,
            path: iter::once(origin.clone()).chain(path).collect(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Issue;
    use crate::model::fixture::{id, issue};

    fn chain(edges: &[(&str, &str)]) -> Snapshot {
        let mut snapshot = Snapshot::default();
        for (from, to) in edges {
            for suffix in [from, to] {
                if !snapshot.contains(&id(suffix)) {
                    snapshot.insert(issue(suffix));
                }
            }
            let mut updated = snapshot.get(&id(from)).unwrap().clone();
            updated.blocked_by.insert(id(to));
            snapshot.insert(updated);
        }
        snapshot
    }

    fn with_parent(suffix: &str, parent: &str) -> Issue {
        let mut child = issue(suffix);
        child.parent = Some(id(parent));
        child
    }

    #[test]
    fn find_path_returns_shortest_route() {
        let graph = chain(&[("aaaaa", "bbbbb"), ("bbbbb", "ccccc"), ("aaaaa", "ccccc")]);
        let path = find_path(&id("aaaaa"), &id("ccccc"), |node| graph.blockers_of(node)).unwrap();
        assert_eq!(path, [id("aaaaa"), id("ccccc")]);
    }

    #[test]
    fn find_path_returns_none_when_unreachable() {
        let graph = chain(&[("aaaaa", "bbbbb")]);
        assert!(find_path(&id("bbbbb"), &id("aaaaa"), |node| graph.blockers_of(node)).is_none());
    }

    #[test]
    fn find_path_to_self_is_single_node() {
        let path = find_path(&id("aaaaa"), &id("aaaaa"), |_| Vec::new()).unwrap();
        assert_eq!(path, [id("aaaaa")]);
    }

    #[test]
    fn check_dependency_accepts_acyclic_edge() {
        let graph = chain(&[("aaaaa", "bbbbb"), ("ccccc", "bbbbb")]);
        assert!(graph.check_dependency(&id("aaaaa"), &id("ccccc")).is_ok());
    }

    #[test]
    fn check_dependency_reports_cycle_path() {
        let graph = chain(&[("bbbbb", "ccccc"), ("ccccc", "aaaaa")]);
        let error = graph
            .check_dependency(&id("aaaaa"), &id("bbbbb"))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "dependency would create a cycle: th-aaaaa -> th-bbbbb -> th-ccccc -> th-aaaaa"
        );
    }

    #[test]
    fn check_dependency_reports_two_node_cycle() {
        let graph = chain(&[("bbbbb", "aaaaa")]);
        let error = graph
            .check_dependency(&id("aaaaa"), &id("bbbbb"))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "dependency would create a cycle: th-aaaaa -> th-bbbbb -> th-aaaaa"
        );
    }

    #[test]
    fn check_dependency_rejects_self() {
        let graph = chain(&[("aaaaa", "bbbbb")]);
        let error = graph
            .check_dependency(&id("aaaaa"), &id("aaaaa"))
            .unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa cannot be blocked by itself");
    }

    #[test]
    fn check_dependency_requires_both_issues() {
        let graph = chain(&[("aaaaa", "bbbbb")]);
        let error = graph
            .check_dependency(&id("aaaaa"), &id("zzzzz"))
            .unwrap_err();
        assert_eq!(error.to_string(), "issue not found: th-zzzzz");
    }

    #[test]
    fn check_parent_reports_cycle_path() {
        let snapshot = Snapshot::from_issues([
            issue("aaaaa"),
            with_parent("bbbbb", "aaaaa"),
            with_parent("ccccc", "bbbbb"),
        ]);
        let error = snapshot
            .check_parent(&id("aaaaa"), &id("ccccc"))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "parent would create a cycle: th-aaaaa -> th-ccccc -> th-bbbbb -> th-aaaaa"
        );
    }

    #[test]
    fn check_parent_accepts_reparenting_within_tree() {
        let snapshot = Snapshot::from_issues([
            issue("aaaaa"),
            with_parent("bbbbb", "aaaaa"),
            issue("ccccc"),
        ]);
        assert!(snapshot.check_parent(&id("ccccc"), &id("bbbbb")).is_ok());
    }

    #[test]
    fn check_parent_rejects_self() {
        let snapshot = Snapshot::from_issues([issue("aaaaa")]);
        let error = snapshot
            .check_parent(&id("aaaaa"), &id("aaaaa"))
            .unwrap_err();
        assert_eq!(error.to_string(), "th-aaaaa cannot be its own parent");
    }
}
