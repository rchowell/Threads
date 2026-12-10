mod cli;
mod commands;
mod context;
mod error;
mod model;
mod output;
mod repr;
mod store;

use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;

use crate::context::Context;
use crate::error::Result;
use crate::repr::Format;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            #[expect(
                clippy::print_stderr,
                reason = "the one place errors reach the user (§4)"
            )]
            {
                eprintln!("error: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run(cli: cli::Cli) -> Result<()> {
    let context = Context::from_process()?;
    let output = commands::dispatch(cli.command, &context)?;
    let text = repr::repr(&output, Format::from_json_flag(cli.json))?;
    write_stdout(&text)
}

/// A closed stdout pipe (`th export | head -1`) counts as success (PLAN §11.22).
fn write_stdout(text: &str) -> Result<()> {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}
