//! Unit tests for `flex-mxml` (public API only; see `src/` for the code).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod document_checks;
mod r#gen;
mod grammar_errors;
mod grammar_scan;
mod parse;
mod private_subtree;
mod probe_adapt;
mod probe_longtail;
mod probe_scanner;
mod probe_sweep;
mod probe_swfmodel;
mod prolog_kind;
mod skin;
mod trivia_audit;
