//! `flex-format`: the AS3/MXML formatter library
//! (extracted from `flex-sdk-cli`'s `asformat` module in
//! FLEX-301; see `docs/workflow/arch-review-cli.md`
//! section 3.7).
//!
//! The formatter handles `.as` (token-stream rewriting over
//! the lossless trivia layer, rendered through the
//! `genco-as3` lowering) and `.mxml` (`genco-xml` lowering,
//! script blocks formatted as AS3 — see
//! `docs/workflow/formatter-linter.md`). It depends on
//! `asc-parser` (lexer/parser gate) and `genco-as3`/
//! `genco-xml` (rendering) only, plus `flex-lint` for the
//! shared token layer ([`flex_lint::trivia`],
//! [`flex_lint::spacing`]) and the linter AST walker's
//! grammar-site reconstruction behind the semicolon modes
//! ([`flex_lint::semicolon_sites`]) — the same reuse the
//! pre-extraction code documented.
//!
//! [`format_run`] is the argv-free runner behind the
//! standalone `asformat` binary (`bin/flex-fmt-cli`) and
//! `flex fmt` (`bin/flex-cli`); those clap adapters own
//! argv spellings, help text and exit-code rendering only.
//! `flex-lsp` consumes [`FormatOptions`]/[`format_source`]
//! directly.

pub mod format;
pub(crate) mod format_config;
pub(crate) mod format_config_apply;
pub(crate) mod format_genco;
pub mod format_mxml;
pub mod format_run;

pub use crate::format::{FormatOptions, Semicolons, format_source, is_formatted};
pub use crate::format_mxml::format_mxml;
pub use flex_lint::error::FormatError;
