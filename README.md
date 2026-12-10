# Threads

A minimal, local, dependency-aware issue tracker for agents.

## Install

```bash
cargo install --path .
```

## Usage

This is minimal 'beads' in 2k lines of rust.

```bash
th init                              # create a .threads/ store here
th create "Fix login bug" -t bug -p 1
th ready                             # open, unblocked work, most urgent first
th update <id> --claim               # assign to yourself and mark in progress
th close <id> -r "what was done"
```

