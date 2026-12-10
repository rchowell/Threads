//! Integration tests: each module drives the real `th` binary.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test helpers outside #[test] fns should fail loudly on broken setup"
)]

mod close_reopen;
mod comment;
mod concurrency;
mod create;
mod dep;
mod errors;
mod export_import;
mod init;
mod list;
mod ready;
mod sandbox;
mod search;
mod show;
mod update;
mod where_agents;
