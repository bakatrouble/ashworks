//! Unit tests for `asc-frontend` (moved out of `src/` per the layout rules).
//!
//! Each topic file covers one source module through the public API only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod api;
#[cfg(feature = "chumsky-spike")]
mod chumsky_members;
#[cfg(feature = "chumsky-spike")]
mod chumsky_spike;
mod lexer;
mod limits;
mod parser_errors;
mod parser_fixtures;
mod parser_members;
mod parser_recovery;
mod parser_typing;
mod recovery_cascades;
mod semantics_calls;
mod semantics_checks;
mod semantics_deps;
mod semantics_resolve;
mod semantics_undef;
mod semantics_validate;
mod type_lattice;
mod typed;
