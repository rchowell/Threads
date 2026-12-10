use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, SubsecRound, Utc};

use crate::error::{Error, Result};

const MICROS_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6fZ";
const SECONDS_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";
const MICROS_DIGITS: u16 = 6;

/// UTC with microsecond precision (§3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(DateTime<Utc>);

impl Timestamp {
    pub fn now() -> Self {
        Self(Utc::now().trunc_subsecs(MICROS_DIGITS))
    }

    /// Second precision, as shown by `th show` (§6.3).
    pub fn format_seconds(self) -> String {
        self.0.format(SECONDS_FORMAT).to_string()
    }
}

impl FromStr for Timestamp {
    type Err = Error;

    /// Any RFC 3339 value, normalized to UTC microseconds.
    fn from_str(text: &str) -> Result<Self> {
        DateTime::parse_from_rfc3339(text)
            .map(|parsed| Self(parsed.with_timezone(&Utc).trunc_subsecs(MICROS_DIGITS)))
            .map_err(|_unparsable| Error::invalid(format!("invalid timestamp \"{text}\"")))
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0.format(MICROS_FORMAT).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_has_exactly_six_fractional_digits() {
        let text = Timestamp::now().to_string();
        let fraction = text.split_once('.').unwrap().1;
        assert_eq!(fraction.len(), "123456Z".len());
        assert!(fraction.ends_with('Z'));
    }

    #[test]
    fn display_and_parse_round_trip() {
        let text = "2026-12-08T17:14:58.641076Z";
        assert_eq!(text.parse::<Timestamp>().unwrap().to_string(), text);
    }

    #[test]
    fn parse_normalizes_offset_to_utc() {
        let timestamp: Timestamp = "2026-12-08T19:14:58+02:00".parse().unwrap();
        assert_eq!(timestamp.to_string(), "2026-12-08T17:14:58.000000Z");
    }

    #[test]
    fn parse_truncates_to_microseconds() {
        let timestamp: Timestamp = "2026-12-08T17:14:58.123456789Z".parse().unwrap();
        assert_eq!(timestamp.to_string(), "2026-12-08T17:14:58.123456Z");
    }

    #[test]
    fn parse_rejects_non_rfc3339() {
        let error = "2026-12-08".parse::<Timestamp>().unwrap_err();
        assert_eq!(error.to_string(), "invalid timestamp \"2026-12-08\"");
    }

    #[test]
    fn format_seconds_drops_fraction() {
        let timestamp: Timestamp = "2026-12-08T17:14:58.641076Z".parse().unwrap();
        assert_eq!(timestamp.format_seconds(), "2026-12-08T17:14:58Z");
    }

    #[test]
    fn ordering_is_chronological() {
        let earlier: Timestamp = "2026-12-08T17:14:58.000001Z".parse().unwrap();
        let later: Timestamp = "2026-12-08T17:14:58.000002Z".parse().unwrap();
        assert!(earlier < later);
    }
}
