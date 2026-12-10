//! Shared conversions from CLI strings to domain values (PLAN §6.1).

use std::collections::HashSet;

use crate::error::Result;
use crate::model::{IssueId, Label, Status};

pub fn parse_id(input: &str) -> Result<IssueId> {
    IssueId::from_input(input)
}

pub fn parse_ids(inputs: &[String]) -> Result<Vec<IssueId>> {
    inputs.iter().map(|input| parse_id(input)).collect()
}

/// Drops repeated ids, keeping first-seen order (PLAN §11.5).
pub fn parse_unique_ids(inputs: &[String]) -> Result<Vec<IssueId>> {
    let mut ids = parse_ids(inputs)?;
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    Ok(ids)
}

pub fn parse_labels(inputs: &[String]) -> Result<Vec<Label>> {
    inputs.iter().map(|input| input.parse()).collect()
}

/// `""` clears the field (`update --parent ""`).
pub fn parse_optional_id(input: &str) -> Result<Option<IssueId>> {
    if input.is_empty() {
        return Ok(None);
    }
    parse_id(input).map(Some)
}

/// `--all` shows every status; otherwise closed issues are hidden (§5.4, §5.6).
pub fn visible_statuses(all: bool) -> Vec<Status> {
    if all {
        Vec::new()
    } else {
        Status::NOT_CLOSED.to_vec()
    }
}

/// Filter values ignore surrounding whitespace (`list -a " bob "`).
pub fn trimmed(value: &str) -> String {
    value.trim().to_owned()
}

/// `""` means absent (`-a ""`, `-r ""`; PLAN §11.8).
pub fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixture::{id, label};

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn parse_ids_normalizes_and_keeps_duplicates() {
        let ids = parse_ids(&strings(&["AAAAA", "th-bbbbb", "aaaaa"])).unwrap();
        assert_eq!(ids, [id("aaaaa"), id("bbbbb"), id("aaaaa")]);
    }

    #[test]
    fn parse_ids_rejects_malformed_input_as_not_found() {
        let error = parse_ids(&strings(&["aaaaa", "th-!!"])).unwrap_err();
        assert_eq!(error.to_string(), "issue not found: th-!!");
    }

    #[test]
    fn parse_unique_ids_keeps_first_seen_order() {
        let ids = parse_unique_ids(&strings(&["bbbbb", "aaaaa", "BBBBB"])).unwrap();
        assert_eq!(ids, [id("bbbbb"), id("aaaaa")]);
    }

    #[test]
    fn parse_labels_validates_each_label() {
        assert_eq!(
            parse_labels(&strings(&["a", "b"])).unwrap(),
            [label("a"), label("b")]
        );
        assert!(parse_labels(&strings(&["a", "b c"])).is_err());
    }

    #[test]
    fn parse_optional_id_treats_empty_as_none() {
        assert_eq!(parse_optional_id("").unwrap(), None);
        assert_eq!(parse_optional_id("aaaaa").unwrap(), Some(id("aaaaa")));
    }

    #[test]
    fn visible_statuses_hides_closed_unless_all() {
        assert_eq!(visible_statuses(false), Status::NOT_CLOSED);
        assert_eq!(visible_statuses(true), []);
    }

    #[test]
    fn trimmed_strips_surrounding_whitespace() {
        assert_eq!(trimmed("  bob\t"), "bob");
    }

    #[test]
    fn non_empty_maps_empty_to_none() {
        assert_eq!(non_empty(String::new()), None);
        assert_eq!(non_empty("alice".into()), Some("alice".into()));
    }
}
