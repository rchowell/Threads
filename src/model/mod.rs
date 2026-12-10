mod fields;
mod filter;
mod graph;
mod id;
mod issue;
mod lifecycle;
mod patch;
mod snapshot;
mod text;
mod timestamp;

#[cfg(test)]
pub mod fixture;

pub use fields::{IssueType, Priority, Status};
pub use filter::IssueFilter;
pub use id::IssueId;
pub use issue::{Comment, Issue, NewIssue};
pub use patch::IssuePatch;
pub use snapshot::{IssueDetail, IssueRef, Snapshot};
pub use text::{Label, Title, parse_assignee};
pub use timestamp::Timestamp;

/// Serializes through `Display` and deserializes through `FromStr`, so serde errors
/// carry the domain message (e.g. `unknown status "blocked"`).
macro_rules! serde_via_str {
    ($($ty:ty),+ $(,)?) => {$(
        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }
        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }
    )+};
}

serde_via_str!(IssueId, Status, IssueType, Title, Label, Timestamp);
