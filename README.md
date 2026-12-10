# Threads

A minimal, local, dependency-aware issue tracker for agents.

## Install

```bash
brew install rchowell/tap/threads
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

## Release

1. Bump `version` in `Cargo.toml`, run `cargo check` so `Cargo.lock` picks it up, then commit
   and push to `main`.
2. Tag the commit and push the tag:

   ```bash
   git tag v0.2.0 && git push origin v0.2.0
   ```

The [release workflow](.github/workflows/release.yml) tests and builds `th` on each platform,
publishes a GitHub release with checksums, and updates the formula in
[rchowell/homebrew-tap](https://github.com/rchowell/homebrew-tap).

## License

[Apache-2.0](LICENSE)
