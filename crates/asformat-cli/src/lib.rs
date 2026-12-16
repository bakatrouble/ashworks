//! `asformat-cli`: AS3 formatter (slice 1) and linter (slices 2–4)
//! for FLEX-21.
//!
//! A separate crate, mirroring Royale's split between its compiler
//! and its `formatter`/`linter` modules and `asformat`/`aslint`
//! binaries: this crate depends on `asc-frontend`'s public
//! lexer/parser only and owns formatting and linting policy, so
//! the compiler frontend stays free of it. Both tools handle `.as`
//! files only (MXML is documented, not handled — see
//! `docs/workflow/formatter-linter.md` for the evidence and gaps).
//! The linter is read-only and never changes formatter behaviour.

pub mod cli;
pub mod error;
pub mod format;
pub(crate) mod format_genco;
pub mod lint;
pub(crate) mod lint_ast;
pub(crate) mod lint_bodies;
pub(crate) mod lint_checks;
pub mod lint_cli;
pub(crate) mod lint_comments;
pub(crate) mod lint_config;
pub(crate) mod lint_docs;
pub(crate) mod lint_naming;
pub(crate) mod lint_scope;
pub(crate) mod lint_suppress;
pub(crate) mod lint_tokens;
pub(crate) mod lint_vars;
pub(crate) mod lint_walk;
pub mod spacing;
pub mod trivia;

pub use error::FormatError;
pub use format::{FormatOptions, format_source, format_source_legacy, is_formatted};
pub use lint::{Diagnostic, LintOptions, ParseFailure, RuleId, lint_source};
