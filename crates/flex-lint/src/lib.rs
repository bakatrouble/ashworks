//! `flex-lint`: the AS3/MXML linter library (extracted from
//! `flex-sdk-cli`'s `asformat` module in FLEX-301; see
//! `docs/workflow/arch-review-cli.md` section 3.7).
//!
//! Read-only syntactic linting over `asc-parser`'s lexer/AST
//! (Royale's `aslint` rule set; no semantic resolution is
//! needed — every rule mirrors a Royale token/node visitor,
//! so this crate depends on `asc-parser` only, never on
//! `asc-semantics`). The shared lossless trivia layer
//! ([`trivia`]), same-line [`spacing`] rules, [`error`] type
//! and per-file parallel runner plumbing ([`par_files`])
//! live here because the linter's AST walker is also the
//! grammar-site reconstruction the formatter reuses for its
//! semicolon modes ([`lint_semis::semicolon_sites`],
//! re-exported as [`semicolon_sites`]); `flex-format`
//! depends on this crate for that reuse, never the reverse.
//!
//! [`lint_run`] is the argv-free runner behind the
//! standalone `aslint` binary (`bin/flex-fmt-cli`) and
//! `flex lint` (`bin/flex-cli`); those clap adapters own
//! argv spellings, help text and exit-code rendering only.

pub mod error;
pub mod lint;
pub(crate) mod lint_ast;
pub(crate) mod lint_bodies;
pub(crate) mod lint_checks;
pub(crate) mod lint_comments;
pub(crate) mod lint_config;
pub(crate) mod lint_config_parse;
pub(crate) mod lint_docs;
pub(crate) mod lint_expr;
pub(crate) mod lint_mxml;
pub(crate) mod lint_naming;
pub(crate) mod lint_opts;
pub(crate) mod lint_rule_ids;
pub mod lint_run;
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
pub mod xml_config;

pub use crate::error::FormatError;
pub use crate::lint::{Diagnostic, LintOptions, ParseFailure, RuleId, lint_source};
pub use crate::lint_mxml::{lint_mxml_source, lint_mxml_source_named};
pub use crate::lint_rule_ids::LineCommentPosition;
pub use crate::lint_semis::semicolon_sites;
