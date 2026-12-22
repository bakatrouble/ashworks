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
mod ws_asyncapi;
mod ws_client;
mod ws_frame;
mod ws_player;
mod ws_session;
mod ws_types;
