# Threads (`th`)

A minimal, local, dependency-aware issue tracker for humans and coding agents,
written in Rust. One SQLite database, no git, no network, no daemons.

## Install

```bash
cargo install --path .
```

## Usage

```bash
th init                              # create a .threads/ store here
th create "Fix login bug" -t bug -p 1
th ready                             # open, unblocked work, most urgent first
th update <id> --claim               # assign to yourself and mark in progress
th close <id> -r "what was done"
```

Add `--json` to any command for machine-readable output. See
[THREADS.md](THREADS.md) for the full specification.
