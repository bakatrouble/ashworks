//! Default-route dispatch: every entry point runs the Chumsky
//! grammar unconditionally (the sole parser since FLEX-237).

use super::driver::{on_worker, parse_unit_inner, setup};
use crate::ast::Program;
use crate::diag::AscCode;
use crate::parser::ParseError;
use std::sync::Arc;

/// Defensive diagnostic for a Chumsky parse that produced neither
/// output nor errors (should not happen; loud rather than silent).
fn no_output_error() -> ParseError {
    ParseError {
        offset: 0,
        line: 1,
        column: 1,
        message: "Syntax error: expecting identifier before end of program.".to_string(),
        code: AscCode::Uncoded,
    }
}

/// Shared unit dispatch. `fail_fast` mirrors `parse` (tokenize
/// without recovery, so a failed XML scan does not leak stray
/// tokens); otherwise lex errors are collected like `parse_all`.
/// `seed_class` loads the `Class` block context used for MXML
/// `<Script>` bodies. `defines` are the `CONFIG::name` values for
/// splicing.
fn dispatch_unit(
    src: &str,
    fail_fast: bool,
    seed_class: bool,
    defines: &[(String, String)],
) -> (Option<Program>, Vec<ParseError>) {
    let (ctx, lex) = if fail_fast {
        let tokens = match crate::lexer::tokenize(src) {
            Ok(tokens) => tokens,
            Err(error) => {
                return (
                    None,
                    vec![ParseError {
                        offset: error.offset,
                        line: error.line,
                        column: error.column,
                        message: error.message,
                        code: error.code,
                    }],
                );
            }
        };
        (Arc::from(tokens.into_boxed_slice()), Vec::new())
    } else {
        setup(src)
    };
    let defines = defines.to_vec();
    on_worker(move || parse_unit_inner(ctx, lex, seed_class, &defines))
}

/// `parser::parse` dispatch target: the first (position-sorted)
/// diagnostic stands in for the fail-fast error.
pub(crate) fn dispatch_parse(src: &str) -> Result<Program, ParseError> {
    dispatch_parse_with_defines(src, &[])
}

/// `parser::parse_with_defines` dispatch target.
pub(crate) fn dispatch_parse_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, ParseError> {
    let (prog, errors) = dispatch_unit(src, true, false, defines);
    if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(no_output_error()),
        }
    } else {
        Err(errors.into_iter().next().unwrap_or_else(no_output_error))
    }
}

/// `parser::parse_all` dispatch target.
pub(crate) fn dispatch_parse_all(src: &str) -> Result<Program, Vec<ParseError>> {
    dispatch_parse_all_with_defines(src, &[])
}

/// `parser::parse_all_with_defines` dispatch target.
pub(crate) fn dispatch_parse_all_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    let (prog, errors) = dispatch_unit(src, false, false, defines);
    if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(vec![no_output_error()]),
        }
    } else {
        Err(errors)
    }
}

/// Script-body variants: the reference copies MXML `<Script>`
/// bodies into the generated component class, so top-level
/// members are parsed with `Class` block context.
/// `parser::parse_script_body_with_defines` dispatch target.
pub(crate) fn dispatch_parse_script_body_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, ParseError> {
    let (prog, errors) = dispatch_unit(src, true, true, defines);
    if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(no_output_error()),
        }
    } else {
        Err(errors.into_iter().next().unwrap_or_else(no_output_error))
    }
}

pub(crate) fn dispatch_parse_all_script_body_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    let (prog, errors) = dispatch_unit(src, false, true, defines);
    if errors.is_empty() {
        match prog {
            Some(prog) => Ok(prog),
            None => Err(vec![no_output_error()]),
        }
    } else {
        Err(errors)
    }
}
