use std::fmt;
use std::io;
use std::str::FromStr;

use crate::error::{Error, Result};

const SUFFIX_LEN: usize = 5;
/// Base-36 digits are `0-9a-z`, exactly the id alphabet (§3.4).
const BASE: u8 = 36;
/// Largest multiple of 36 that fits in a byte; bytes at or above it are rejected
/// so every character is equally likely.
const UNBIASED_LIMIT: u8 = BASE * 7;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssueId(String);

impl IssueId {
    pub const PREFIX: &'static str = "th-";

    /// User input (§3.4): lowercased, prefix optional. Malformed input is `NotFound`.
    pub fn from_input(input: &str) -> Result<Self> {
        let lowered = input.to_lowercase();
        let canonical = if lowered.starts_with(Self::PREFIX) {
            lowered
        } else {
            format!("{}{lowered}", Self::PREFIX)
        };
        if is_canonical(&canonical) {
            Ok(Self(canonical))
        } else {
            Err(Error::NotFound(canonical))
        }
    }

    /// OS-random id; the caller handles collisions.
    pub fn random() -> Result<Self> {
        let mut suffix = String::with_capacity(SUFFIX_LEN);
        while suffix.len() < SUFFIX_LEN {
            let missing = SUFFIX_LEN - suffix.len();
            suffix.extend(random_chars()?.take(missing));
        }
        Ok(Self(format!("{}{suffix}", Self::PREFIX)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn random_chars() -> Result<impl Iterator<Item = char>> {
    let mut buffer = [0u8; 16];
    getrandom::fill(&mut buffer).map_err(|error| Error::Io(io::Error::other(error)))?;
    Ok(buffer
        .into_iter()
        .filter(|byte| *byte < UNBIASED_LIMIT)
        .filter_map(|byte| char::from_digit(u32::from(byte % BASE), u32::from(BASE))))
}

fn is_canonical(text: &str) -> bool {
    text.strip_prefix(IssueId::PREFIX).is_some_and(|suffix| {
        suffix.len() == SUFFIX_LEN
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
    })
}

impl FromStr for IssueId {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        if is_canonical(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(Error::invalid(format!("invalid issue id \"{text}\"")))
        }
    }
}

impl fmt::Display for IssueId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_canonical_id() {
        let id: IssueId = "th-a3f9k".parse().unwrap();
        assert_eq!(id.as_str(), "th-a3f9k");
    }

    #[test]
    fn parse_rejects_malformed_ids() {
        for text in [
            "th-A3F9K",
            "th-a3f9",
            "th-a3f9k0",
            "th-a3f_k",
            "a3f9k",
            "bd-a3f9k",
            "",
        ] {
            assert!(
                text.parse::<IssueId>().is_err(),
                "{text} should be rejected"
            );
        }
    }

    #[test]
    fn parse_error_names_the_input() {
        let error = "nope".parse::<IssueId>().unwrap_err();
        assert_eq!(error.to_string(), "invalid issue id \"nope\"");
    }

    #[test]
    fn from_input_lowercases_and_adds_prefix() {
        for input in ["th-a3f9k", "TH-A3F9K", "a3f9k", "A3F9K"] {
            assert_eq!(IssueId::from_input(input).unwrap().as_str(), "th-a3f9k");
        }
    }

    #[test]
    fn from_input_reports_malformed_input_as_not_found() {
        let error = IssueId::from_input("TH-!!").unwrap_err();
        assert_eq!(error.to_string(), "issue not found: th-!!");
        let error = IssueId::from_input("abc").unwrap_err();
        assert_eq!(error.to_string(), "issue not found: th-abc");
    }

    #[test]
    fn random_yields_canonical_ids() {
        for _ in 0..200 {
            let id = IssueId::random().unwrap();
            assert!(is_canonical(id.as_str()), "{id} is not canonical");
        }
    }

    #[test]
    fn display_respects_width() {
        let id: IssueId = "th-a3f9k".parse().unwrap();
        assert_eq!(format!("[{id:<10}]"), "[th-a3f9k  ]");
    }

    #[test]
    fn serde_round_trips_as_string() {
        let id: IssueId = "th-a3f9k".parse().unwrap();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"th-a3f9k\"");
        assert_eq!(serde_json::from_str::<IssueId>(&json).unwrap(), id);
    }
}
