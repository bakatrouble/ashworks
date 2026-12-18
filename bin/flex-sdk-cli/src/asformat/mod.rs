//! `asformat-cli`: AS3 formatter (slice 1) and linter (slices 2–6)
//! for FLEX-21.
//!
//! A separate crate, mirroring Royale's split between its compiler
//! and its `formatter`/`linter` modules and `asformat`/`aslint`
//! binaries: this crate depends on `asc-frontend`'s public
//! lexer/parser only and owns formatting and linting policy, so
//! the compiler frontend stays free of it. The formatter handles
//! `.as` (token-stream) and `.mxml` (genco-xml lowering, script
//! blocks verbatim — see `docs/workflow/formatter-linter.md`).
//! The linter is read-only and never changes formatter behaviour.

pub mod cli;
pub mod error;
pub mod format;
pub(crate) mod format_config;
pub(crate) mod format_config_apply;
pub(crate) mod format_genco;
pub mod format_mxml;
pub mod lint;
pub(crate) mod lint_ast;
pub(crate) mod lint_bodies;
pub(crate) mod lint_checks;
pub mod lint_cli;
pub(crate) mod lint_comments;
pub(crate) mod lint_config;
pub(crate) mod lint_config_parse;
pub(crate) mod lint_docs;
pub(crate) mod lint_mxml;
pub(crate) mod lint_naming;
pub(crate) mod lint_opts;
pub(crate) mod lint_rule_ids;
pub(crate) mod lint_scope;
pub(crate) mod lint_scripts;
pub(crate) mod lint_semantic;
pub(crate) mod lint_semis;
pub(crate) mod lint_suppress;
pub(crate) mod lint_tokens;
pub(crate) mod lint_vars;
pub(crate) mod lint_walk;
pub mod par_files;
pub mod spacing;
pub mod trivia;

pub use crate::asformat::error::FormatError;
pub use crate::asformat::format::{FormatOptions, Semicolons, format_source, is_formatted};
pub use crate::asformat::format_mxml::format_mxml;
pub use crate::asformat::lint::{
    Diagnostic, LineCommentPosition, LintOptions, ParseFailure, RuleId, lint_source,
};
pub use crate::asformat::lint_mxml::{lint_mxml_source, lint_mxml_source_named};
