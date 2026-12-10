mod json;
mod text;

use crate::error::Result;
use crate::output::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

impl Format {
    pub const fn from_json_flag(json: bool) -> Self {
        if json { Self::Json } else { Self::Text }
    }
}

/// Every result is empty (an empty text listing) or ends with a newline.
pub fn repr(output: &Output, format: Format) -> Result<String> {
    match output {
        Output::Report(report) => match format {
            Format::Text => Ok(text::repr_report(report)),
            Format::Json => json::repr_report(report),
        },
        Output::Exported(issues) => json::repr_jsonl(issues),
        Output::Snippet(snippet) => Ok((*snippet).to_owned()),
    }
}
