use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Open,
    InProgress,
    Closed,
}

impl Status {
    pub const ALL: [Self; 3] = [Self::Open, Self::InProgress, Self::Closed];
    pub const NOT_CLOSED: [Self; 2] = [Self::Open, Self::InProgress];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::InProgress => "in_progress",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueType {
    Task,
    Bug,
    Feature,
    Epic,
    Chore,
}

impl IssueType {
    pub const ALL: [Self; 5] = [
        Self::Task,
        Self::Bug,
        Self::Feature,
        Self::Epic,
        Self::Chore,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Bug => "bug",
            Self::Feature => "feature",
            Self::Epic => "epic",
            Self::Chore => "chore",
        }
    }
}

/// `FromStr` and `Display` for a closed vocabulary with `ALL` and `as_str`.
macro_rules! vocabulary {
    ($ty:ty, $noun:literal) => {
        impl FromStr for $ty {
            type Err = Error;

            fn from_str(text: &str) -> Result<Self> {
                Self::ALL
                    .into_iter()
                    .find(|value| value.as_str() == text)
                    .ok_or_else(|| Error::invalid(format!("unknown {} \"{text}\"", $noun)))
            }
        }

        impl fmt::Display for $ty {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.pad(self.as_str())
            }
        }
    };
}

vocabulary!(Status, "status");
vocabulary!(IssueType, "type");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Priority(u8);

impl Priority {
    pub const DEFAULT: Self = Self(2);
    const MAX: u8 = 4;
}

impl TryFrom<u8> for Priority {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(invalid_priority(value))
        }
    }
}

impl From<Priority> for u8 {
    fn from(priority: Priority) -> Self {
        priority.0
    }
}

impl FromStr for Priority {
    type Err = Error;

    /// Accepts `2`, `P2`, or `p2`.
    fn from_str(text: &str) -> Result<Self> {
        match text.strip_prefix(['P', 'p']).unwrap_or(text).as_bytes() {
            [digit] if digit.is_ascii_digit() => {
                Self::try_from(digit - b'0').map_err(|_out_of_range| invalid_priority(text))
            }
            _ => Err(invalid_priority(text)),
        }
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

fn invalid_priority(input: impl fmt::Display) -> Error {
    Error::invalid(format!(
        "invalid priority \"{input}\" (expected 0-4 or P0-P4)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_round_trips_through_text() {
        for status in Status::ALL {
            assert_eq!(status.as_str().parse::<Status>().unwrap(), status);
        }
    }

    #[test]
    fn status_rejects_unknown_with_exact_message() {
        let error = "blocked".parse::<Status>().unwrap_err();
        assert_eq!(error.to_string(), "unknown status \"blocked\"");
    }

    #[test]
    fn issue_type_round_trips_through_text() {
        for issue_type in IssueType::ALL {
            assert_eq!(
                issue_type.as_str().parse::<IssueType>().unwrap(),
                issue_type
            );
        }
    }

    #[test]
    fn issue_type_rejects_unknown_with_exact_message() {
        let error = "story".parse::<IssueType>().unwrap_err();
        assert_eq!(error.to_string(), "unknown type \"story\"");
    }

    #[test]
    fn display_pads_to_requested_width() {
        assert_eq!(format!("[{:<11}]", Status::Open), "[open       ]");
        assert_eq!(format!("[{:<7}]", IssueType::Bug), "[bug    ]");
        assert_eq!(format!("[{:<11}]", Status::InProgress), "[in_progress]");
    }

    #[test]
    fn priority_accepts_digits_and_p_prefix() {
        for (index, digit) in ["0", "1", "2", "3", "4"].into_iter().enumerate() {
            let expected = Priority::try_from(u8::try_from(index).unwrap()).unwrap();
            assert_eq!(digit.parse::<Priority>().unwrap(), expected);
            assert_eq!(format!("P{digit}").parse::<Priority>().unwrap(), expected);
            assert_eq!(format!("p{digit}").parse::<Priority>().unwrap(), expected);
        }
    }

    #[test]
    fn priority_rejects_out_of_range_and_malformed() {
        for text in ["5", "P5", "-1", "+2", "22", "P", "", "high"] {
            assert!(
                text.parse::<Priority>().is_err(),
                "{text} should be rejected"
            );
        }
    }

    #[test]
    fn priority_error_names_the_input() {
        let error = "P7".parse::<Priority>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid priority \"P7\" (expected 0-4 or P0-P4)"
        );
    }

    #[test]
    fn priority_displays_bare_number() {
        assert_eq!(Priority::DEFAULT.to_string(), "2");
    }

    #[test]
    fn priority_serde_uses_integer_and_validates_range() {
        assert_eq!(serde_json::to_string(&Priority::DEFAULT).unwrap(), "2");
        assert_eq!(serde_json::from_str::<Priority>("4").unwrap(), Priority(4));
        assert!(serde_json::from_str::<Priority>("5").is_err());
    }

    #[test]
    fn status_serde_uses_snake_case_text() {
        assert_eq!(
            serde_json::to_string(&Status::InProgress).unwrap(),
            "\"in_progress\""
        );
        let error = serde_json::from_str::<Status>("\"blocked\"").unwrap_err();
        assert!(error.to_string().starts_with("unknown status \"blocked\""));
    }
}
