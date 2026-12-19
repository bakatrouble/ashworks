//! `CONFIG::name` define entry points for the parser
//! (conditional compilation): `-define` values are evaluated once
//! in [`define_eval`] and consumed by the Chumsky grammar, which
//! splices folded constants and drops `false`-gated blocks.

use super::{PResult, ParseError, Program};

#[path = "define_eval.rs"]
pub(crate) mod define_eval;
pub use define_eval::{DefineSet, eval_define_values};
pub(crate) use define_eval::{config_arg_include, config_attr_include};

/// [`super::parse`] with `CONFIG::name` define values (`-define`
/// pairs as `(name, value)`; a `NS::name` key names a
/// non-`CONFIG` namespace).
pub fn parse_with_defines(src: &str, defines: &[(String, String)]) -> PResult<Program> {
    super::chumsky::dispatch_parse_with_defines(src, defines)
}

/// Parse an MXML `<Script>` body. The reference copies the body
/// into the generated component class, so top-level members parse
/// against a class block (`public var` / `public function` are
/// legal) instead of the bare-program top level, where `public`
/// needs a package.
pub fn parse_script_body(src: &str) -> PResult<Program> {
    parse_script_body_with_defines(src, &[])
}

/// [`parse_script_body`] with `CONFIG::name` define values (the
/// reference parses script bodies inside the generated class
/// under the same ASC `Context`, config vars included —
/// `Parser.parseConfigValues` runs for the generated unit).
pub fn parse_script_body_with_defines(src: &str, defines: &[(String, String)]) -> PResult<Program> {
    super::chumsky::dispatch_parse_script_body_with_defines(src, defines)
}

/// [`parse_script_body`] with statement-level recovery: every
/// syntax/lexical diagnostic in the fragment, mirroring the
/// reference's per-fragment parse (`AbstractSyntaxTreeUtil.parse`,
/// `Parser.parseDirectives` over the fragment with package/class
/// block kinds preloaded, no wrapper closers expected at fragment
/// EOF).
pub fn parse_script_body_all(src: &str) -> Result<Program, Vec<ParseError>> {
    parse_script_body_all_with_defines(src, &[])
}

/// [`parse_script_body_all`] with `CONFIG::name` define values.
pub fn parse_script_body_all_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    super::chumsky::dispatch_parse_all_script_body_with_defines(src, defines)
}

/// [`super::parse_all`] with `CONFIG::name` define values.
pub fn parse_all_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    super::chumsky::dispatch_parse_all_with_defines(src, defines)
}
