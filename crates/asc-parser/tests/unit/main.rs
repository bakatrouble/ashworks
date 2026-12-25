//! Unit tests for `asc-parser` (public API only; moved out of `src/` per the
//! layout rules; split from `asc-parser`/`asc-semantics`).
//!
//! Each topic file covers one source module through the public API only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod cfgaps;
mod cfgaps2;
mod chumsky_default;
mod chumsky_defines;
mod chumsky_grammar;
mod chumsky_grammar_recovery;
mod chumsky_members;
mod e4x_recovery;
mod for_recovery;
mod gt_close_recovery;
mod interface_recovery;
mod lexer;
mod lexer_logos;
mod lexer_typed;
mod limits;
mod parser_errors;
mod parser_fixtures;
mod parser_members;
mod parser_metadata;
mod parser_recovery;
mod parser_recovery_sites;
mod parser_typing;
mod probe_input_buffer;
mod probe_nodes;
mod recovery_cascades;
mod synthetic_forms;
mod trivia_audit;
mod user_namespace_attrs;
mod visit_numbering;
mod xml_scan_error;
