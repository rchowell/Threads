use std::fmt;
use std::str::FromStr;

use crate::error::{Error, Result};

const MAX_TITLE_CHARS: usize = 500;

/// Stored trimmed; one line of 1..=500 characters (§3.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Title(String);

impl Title {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Title {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(Error::invalid("title must not be empty"));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(Error::invalid(
                "title must be a single line without control characters",
            ));
        }
        if trimmed.chars().count() > MAX_TITLE_CHARS {
            return Err(Error::invalid(format!(
                "title must be at most {MAX_TITLE_CHARS} characters"
            )));
        }
        Ok(Self(trimmed.to_owned()))
    }
}

impl fmt::Display for Title {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

/// Trimmed; blank means unassigned (§3.1).
pub fn parse_assignee(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Non-empty, no whitespace, no commas (§3.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Label(String);

impl Label {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Label {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        if text.is_empty() {
            return Err(Error::invalid("label must not be empty"));
        }
        if text.chars().any(|c| c.is_whitespace() || c == ',') {
            return Err(Error::invalid(format!(
                "invalid label \"{text}\": labels cannot contain whitespace or commas"
            )));
        }
        Ok(Self(text.to_owned()))
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_is_trimmed() {
        assert_eq!(
            "  Fix login \n".parse::<Title>().unwrap().as_str(),
            "Fix login"
        );
    }

    #[test]
    fn title_rejects_blank() {
        for text in ["", "   ", "\n\t"] {
            let error = text.parse::<Title>().unwrap_err();
            assert_eq!(error.to_string(), "title must not be empty");
        }
    }

    #[test]
    fn title_length_counts_chars_not_bytes() {
        assert!("é".repeat(500).parse::<Title>().is_ok());
        let error = "é".repeat(501).parse::<Title>().unwrap_err();
        assert_eq!(error.to_string(), "title must be at most 500 characters");
    }

    #[test]
    fn title_length_ignores_surrounding_whitespace() {
        assert!(format!("  {}  ", "a".repeat(500)).parse::<Title>().is_ok());
    }

    #[test]
    fn title_rejects_control_characters() {
        for text in ["line1\nline2", "a\rb", "a\tb", "a\u{1b}b", "a\u{7f}b"] {
            let error = text.parse::<Title>().unwrap_err();
            assert_eq!(
                error.to_string(),
                "title must be a single line without control characters",
                "{text:?}"
            );
        }
    }

    #[test]
    fn parse_assignee_trims_and_treats_blank_as_unassigned() {
        assert_eq!(parse_assignee("  alice "), Some("alice".into()));
        for text in ["", "   ", "\t\n"] {
            assert_eq!(parse_assignee(text), None, "{text:?}");
        }
    }

    #[test]
    fn label_accepts_plain_word() {
        assert_eq!(
            "needs-review".parse::<Label>().unwrap().as_str(),
            "needs-review"
        );
    }

    #[test]
    fn label_rejects_empty() {
        let error = "".parse::<Label>().unwrap_err();
        assert_eq!(error.to_string(), "label must not be empty");
    }

    #[test]
    fn label_rejects_whitespace_and_commas() {
        for text in ["a b", "a\tb", "a,b", " a"] {
            let error = text.parse::<Label>().unwrap_err();
            assert!(error.to_string().starts_with("invalid label"), "{text}");
        }
    }

    #[test]
    fn title_deserialize_validates() {
        assert!(serde_json::from_str::<Title>("\"  \"").is_err());
        let title: Title = serde_json::from_str("\" ok \"").unwrap();
        assert_eq!(serde_json::to_string(&title).unwrap(), "\"ok\"");
    }
}
