//! `asc-frontend`: facade re-exporting `asc-parser` (lexer, ast,
//! parser, diag) and `asc-semantics` (semantics, typed,
//! type_lattice) at their original public paths (split in
//! FLEX-287). New code should depend on `asc-parser` and/or
//! `asc-semantics` directly; this crate exists so downstream
//! `asc_frontend::...` paths keep working unchanged.

pub use asc_parser::{AscCode, Symbol, ast, diag, lexer, parser, visit};
pub use asc_semantics::{semantics, type_lattice, typed};
