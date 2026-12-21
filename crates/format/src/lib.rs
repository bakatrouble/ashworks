//! `flex-format`: the AS3/MXML formatter library
//! (extracted from `ashworks-compat`'s `asformat` module).
//!
//! The formatter handles `.as` (token-stream rewriting over
//! the lossless trivia layer, rendered through the plain
//! writer in [`format_render`]) and `.mxml` (tree lowering
//! onto the shared XML printer, script blocks formatted as
//! AS3 — see [`format_mxml`]). It depends on `asc-parser`
//! (lexer/parser gate) and the shared XML printer
//! (`ash-print`/`ash-doc-ir`) for MXML rendering, plus
//! `flex-lint` for the shared token layer
//! ([`ash_lint::trivia`], [`ash_lint::spacing`]) and the
//! linter AST walker's grammar-site reconstruction behind
//! the semicolon modes ([`ash_lint::semicolon_sites`]) —
//! the same reuse the pre-extraction code documented.
//!
//! [`format_run`] is the argv-free runner behind the
//! `ashworks fmt` subcommand (the former standalone
//! `asformat` binary); its clap adapter owns argv
//! spellings, help text and exit-code rendering only.
//! `flex-lsp` consumes [`FormatOptions`]/[`format_source`]
//! directly.

pub mod format;
pub(crate) mod format_config;
pub(crate) mod format_config_apply;
pub mod format_mxml;
pub(crate) mod format_render;
pub mod format_run;

pub use crate::format::{FormatOptions, Semicolons, format_source, is_formatted};
pub use crate::format_mxml::format_mxml;
