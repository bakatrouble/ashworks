//! Unit tests for the fdb CLI (command tables, help, REPL).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod commands;
mod extended;
mod halted;
mod help;
mod protocol;
mod repl;
mod session;
mod session_repl;
