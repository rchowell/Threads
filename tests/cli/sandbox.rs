//! A temporary directory plus helpers that run the real `th` binary inside it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

const STORE_DIR: &str = "store";

pub struct Sandbox {
    dir: TempDir,
}

pub struct Run {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

impl Sandbox {
    /// A sandbox whose store, `<tempdir>/store`, is initialized and named by `THREADS_DIR`.
    pub fn new() -> Self {
        let sandbox = Self::uninitialized();
        sandbox.run(&["init"]).success();
        sandbox
    }

    pub fn uninitialized() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn store_dir(&self) -> PathBuf {
        self.path().join(STORE_DIR)
    }

    /// `th` in the sandbox root with `THREADS_DIR` set to the store and a fixed actor.
    pub fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_th"));
        command
            .current_dir(self.path())
            .env("THREADS_DIR", self.store_dir())
            .env("THREADS_ACTOR", "tester");
        command
    }

    pub fn run(&self, args: &[&str]) -> Run {
        Run::capture(self.command().args(args))
    }

    pub fn run_with_stdin(&self, args: &[&str], stdin: &str) -> Run {
        let mut child = self
            .command()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        Run::from_output(child.wait_with_output().unwrap())
    }

    /// Runs `th create`, asserts success, and returns the new id.
    pub fn create(&self, title: &str, flags: &[&str]) -> String {
        let run = self.run(&[&["create", title], flags].concat()).success();
        run.stdout.trim_end().to_owned()
    }

    /// Runs with `--json`, asserts success, and parses stdout.
    pub fn json(&self, args: &[&str]) -> serde_json::Value {
        let run = self.run(&[&["--json"], args].concat()).success();
        serde_json::from_str(&run.stdout).unwrap()
    }

    /// The Issue object for `id`.
    pub fn issue(&self, id: &str) -> serde_json::Value {
        self.json(&["show", id])[0].clone()
    }

    /// The ids of a JSON listing (`list`, `ready`, `search`), in output order.
    pub fn ids(&self, args: &[&str]) -> Vec<String> {
        let listing = self.json(args);
        let issues = listing.as_array().unwrap();
        issues
            .iter()
            .map(|issue| issue["id"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl Run {
    pub fn capture(command: &mut Command) -> Self {
        Self::from_output(command.output().unwrap())
    }

    pub fn from_output(output: Output) -> Self {
        Self {
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
            code: output.status.code().unwrap(),
        }
    }

    pub fn success(self) -> Self {
        assert_eq!(self.code, 0, "stderr: {}", self.stderr);
        assert_eq!(self.stderr, "");
        self
    }

    /// Asserts the exit code, an empty stdout, and `error: {message}` as the first
    /// stderr line.
    pub fn failure(self, code: i32, message: &str) -> Self {
        assert_eq!(self.code, code, "stderr: {}", self.stderr);
        assert_eq!(self.stdout, "");
        assert_eq!(
            self.stderr.lines().next(),
            Some(&*format!("error: {message}"))
        );
        self
    }
}

/// Both sides canonicalized: macOS temp paths run through the `/var` symlink.
pub fn assert_same_path(actual: impl AsRef<Path>, expected: impl AsRef<Path>) {
    assert_eq!(
        actual.as_ref().canonicalize().unwrap(),
        expected.as_ref().canonicalize().unwrap()
    );
}
