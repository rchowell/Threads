use std::env;
use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{self, PathBuf};

use crate::error::Result;

pub const STDIN_MARKER: &str = "-";
const UNKNOWN_ACTOR: &str = "unknown";

#[derive(Debug)]
pub struct Context {
    pub cwd: PathBuf,
    pub threads_dir: Option<PathBuf>,
    pub actor: String,
}

impl Context {
    /// Empty variables count as unset (§2.2, PLAN §11.21).
    pub fn from_process() -> Result<Self> {
        Ok(Self {
            cwd: env::current_dir()?,
            threads_dir: env_value("THREADS_DIR").map(path::absolute).transpose()?,
            actor: resolve_actor(),
        })
    }
}

/// `-` reads all of stdin minus one trailing newline; anything else is returned as is
/// (PLAN §11.7).
pub fn read_text(value: &str) -> Result<String> {
    if value != STDIN_MARKER {
        return Ok(value.to_owned());
    }
    let mut text = read_stdin()?;
    if text.ends_with('\n') {
        text.pop();
    }
    Ok(text)
}

pub fn read_stdin() -> Result<String> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

/// §3.7: `THREADS_ACTOR`, then `USER`, then `unknown`.
fn resolve_actor() -> String {
    env_value("THREADS_ACTOR")
        .or_else(|| env_value("USER"))
        .map_or_else(
            || UNKNOWN_ACTOR.to_owned(),
            |actor| actor.to_string_lossy().into_owned(),
        )
}

fn env_value(name: &str) -> Option<OsString> {
    env::var_os(name).filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_text_returns_other_values_verbatim() {
        assert_eq!(read_text(" text\n").unwrap(), " text\n");
        assert_eq!(read_text("--").unwrap(), "--");
    }
}
