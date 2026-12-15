//! `asformat-cli`: slice-1 AS3 formatter prototype (FLEX-21).
//!
//! A separate crate, mirroring Royale's split between its compiler
//! and its `formatter` module / `asformat` binary: this crate depends
//! on `asc-frontend`'s public lexer/parser only and owns formatting
//! policy, so the compiler frontend stays free of it. The binary is
//! named `asformat` after Royale's tool; this slice formats `.as`
//! files only (MXML is documented, not formatted — see
//! `docs/workflow/formatter-linter.md` for the evidence and gaps).

pub mod cli;
pub mod error;
pub mod format;
pub mod spacing;
pub mod trivia;

pub use error::FormatError;
pub use format::{FormatOptions, format_source, is_formatted};
