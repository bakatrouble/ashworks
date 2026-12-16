//! `CONFIG::name` define support for the parser (conditional
//! compilation): entry points carrying `-define` values plus the
//! `CONFIG::name { … }` block statement production.

use super::program::BlockKind;
use super::{PResult, ParseError, Parser, Program, depth};
use crate::ast::{ExprKind, Stmt};
use crate::diag::AscCode;
use crate::lexer::{TokenKind, tokenize, tokenize_all};

/// [`super::parse`] with `CONFIG::name` define values (`-define` pairs as
/// `(name, value)`). Routes through the Chumsky grammar (which splices
/// literal define values and `CONFIG::name { … }` blocks from the define
/// set carried in its parser state); `ASC_PARSER=handwritten` selects the
/// handwritten oracle route instead.
pub fn parse_with_defines(src: &str, defines: &[(String, String)]) -> PResult<Program> {
    if let Some(result) = super::chumsky_spike::dispatch_parse_with_defines(src, defines) {
        return result;
    }
    parse_handwritten_with_defines(src, defines)
}

/// Parse with the handwritten parser, bypassing the Chumsky default.
/// Kept as a comparison oracle for tests and debugging.
#[doc(hidden)]
pub fn parse_handwritten(src: &str) -> PResult<Program> {
    parse_handwritten_with_defines(src, &[])
}

/// Handwritten-parser implementation of [`parse_with_defines`] (oracle/debug route).
#[doc(hidden)]
pub fn parse_handwritten_with_defines(src: &str, defines: &[(String, String)]) -> PResult<Program> {
    let tokens = tokenize(src).map_err(|e| ParseError {
        offset: e.offset,
        line: e.line,
        column: e.column,
        message: e.message,
        code: e.code,
    })?;
    let mut p = Parser::new(tokens);
    for (name, value) in defines {
        p.defines.insert(name.clone(), value.clone());
    }
    let prog = p.parse_program()?;
    depth::check_ast_depth(&prog)?;
    Ok(prog)
}

/// Parse an MXML `<Script>` body. The reference copies the body into the
/// generated component class, so top-level members parse against a class
/// block (`public var` / `public function` are legal) instead of the
/// bare-program top level, where `public` needs a package.
pub fn parse_script_body(src: &str) -> PResult<Program> {
    super::chumsky_spike::dispatch_parse_script_body(src)
        .unwrap_or_else(|| parse_handwritten_script_body(src))
}

/// Handwritten-parser implementation of [`parse_script_body`] (oracle/debug route).
pub(crate) fn parse_handwritten_script_body(src: &str) -> PResult<Program> {
    let tokens = tokenize(src).map_err(|e| ParseError {
        offset: e.offset,
        line: e.line,
        column: e.column,
        message: e.message,
        code: e.code,
    })?;
    let mut p = Parser::new(tokens);
    p.push_block(BlockKind::Class);
    let prog = p.parse_program()?;
    depth::check_ast_depth(&prog)?;
    Ok(prog)
}

/// [`parse_script_body`] with statement-level recovery: every
/// syntax/lexical diagnostic in the fragment, mirroring the
/// reference's per-fragment parse (`AbstractSyntaxTreeUtil.parse`,
/// `Parser.parseDirectives` over the fragment with package/class
/// block kinds preloaded, no wrapper closers expected at fragment
/// EOF).
pub fn parse_script_body_all(src: &str) -> Result<Program, Vec<ParseError>> {
    super::chumsky_spike::dispatch_parse_all_script_body(src)
        .unwrap_or_else(|| parse_all_handwritten_script_body(src))
}

/// Handwritten-parser implementation of [`parse_script_body_all`] (oracle/debug route).
pub(crate) fn parse_all_handwritten_script_body(src: &str) -> Result<Program, Vec<ParseError>> {
    parse_all_inner(src, &[], true)
}

/// [`super::parse_all`] with `CONFIG::name` define values. Routes through
/// the Chumsky grammar (see [`parse_with_defines`]); the handwritten
/// parser is reachable via `ASC_PARSER=handwritten` or
/// [`parse_all_handwritten_with_defines`].
pub fn parse_all_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    if let Some(result) = super::chumsky_spike::dispatch_parse_all_with_defines(src, defines) {
        return result;
    }
    parse_all_handwritten_with_defines(src, defines)
}

/// Parse with handwritten recovery, bypassing the Chumsky default.
/// Kept as a comparison oracle for tests and debugging.
#[doc(hidden)]
pub fn parse_all_handwritten(src: &str) -> Result<Program, Vec<ParseError>> {
    parse_all_handwritten_with_defines(src, &[])
}

/// Handwritten-parser implementation of [`parse_all_with_defines`] (oracle/debug route).
#[doc(hidden)]
pub fn parse_all_handwritten_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    parse_all_inner(src, defines, false)
}

fn parse_all_inner(
    src: &str,
    defines: &[(String, String)],
    script_body: bool,
) -> Result<Program, Vec<ParseError>> {
    let (tokens, lex_errors) = tokenize_all(src);
    let lex: Vec<ParseError> = lex_errors
        .into_iter()
        .map(|e| ParseError {
            offset: e.offset,
            line: e.line,
            column: e.column,
            message: e.message,
            code: e.code,
        })
        .collect();
    let mut p = Parser::new(tokens);
    if script_body {
        p.push_block(BlockKind::Class);
    }
    for (name, value) in defines {
        p.defines.insert(name.clone(), value.clone());
    }
    p.recover = true;
    let mut parser_errors: Vec<ParseError> = Vec::new();
    let program: Option<Program> = match p.parse_program() {
        Ok(program) => Some(program),
        Err(error) => {
            parser_errors.push(error);
            None
        }
    };
    parser_errors.extend(std::mem::take(&mut p.errors));
    // Mirror the reference's interleaved scanner/parser: when the token
    // after `private v` needs string recovery (a line-terminator lex error
    // on the same line just after), the attribute diagnostic is swallowed
    // (probes: `private v'ar<newline>` reports only the string error plus
    // missing braces, while `private v'ar';` with no lex error reports the
    // attribute error). Drop that one diagnostic; everything else is kept.
    // The two diagnostics are identified by their ASC codes
    // (`ErrorConstants.java:281`, `:296-297`), never by message text.
    parser_errors.retain(|pe| {
        !(pe.code == AscCode::ExpectDefinitionKeywordAfterAttributes
            && lex.iter().any(|le| {
                le.line == pe.line
                    && le.column > pe.column
                    && le.code == AscCode::LineTerminatorInStringLiteral
            }))
    });
    let mut errors = lex;
    errors.extend(parser_errors);
    errors.sort_by_key(|e| (e.line, e.column));
    if errors.is_empty() {
        // SAFETY: `errors` is empty, so no lex error, no parser error, and
        // no fatal error occurred; the recovered parse therefore succeeded
        // and `program` holds the AST.
        #[allow(
            clippy::expect_used,
            reason = "errors.is_empty() implies parse_program() returned Ok"
        )]
        let program = program.expect("clean parse has a program");
        depth::check_ast_depth(&program).map_err(|e| vec![e])?;
        return Ok(program);
    }
    Err(errors)
}

impl Parser {
    /// `CONFIG::name { … }` at statement start: truthy defines splice the
    /// body block, falsy defines drop it (still parsed), undefined names
    /// error `Access of undefined property {name}.` at the name after the
    /// block is consumed. `None` when the statement is not a config block.
    pub(crate) fn parse_config_block_stmt(&mut self) -> PResult<Option<Stmt>> {
        if !self.pending.is_empty()
            || !matches!(self.peek().kind, TokenKind::Ident(ref n) if n == "CONFIG")
            || !matches!(self.peek2_kind(), TokenKind::ColonColon)
        {
            return Ok(None);
        }
        let save = self.pos;
        self.bump();
        self.bump();
        let TokenKind::Ident(name) = self.peek_kind().clone() else {
            self.pos = save;
            return Ok(None);
        };
        let name_span = self.peek().span;
        self.bump();
        if !matches!(self.peek_kind(), TokenKind::LBrace) {
            self.pos = save;
            return Ok(None);
        }
        let body = self.parse_block_stmts()?;
        match self.defines.get(&name) {
            Some(value) if value.trim() != "false" => Ok(Some(Stmt::Block(body))),
            Some(_) => Ok(Some(Stmt::Empty)),
            None => Err(ParseError {
                offset: name_span.offset,
                line: name_span.line,
                column: name_span.column,
                message: format!("Access of undefined property {name}."),
                code: AscCode::Uncoded,
            }),
        }
    }
}

/// Literal node for a `-define` value text (the reference inlines its
/// generated `config namespace` consts): single-quoted text becomes a
/// string of the inner text verbatim, double-quoted text a string of
/// the unescaped inner text, and unquoted `true`/`false`/`null`/numbers
/// the typed literals (all verified against `-optimize=false` output).
/// `None` for non-literal text (bare identifiers etc.).
pub(crate) fn define_literal(value: &str) -> Option<ExprKind> {
    let t = value.trim();
    if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        return Some(ExprKind::Str(t[1..t.len() - 1].to_string()));
    }
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        return Some(ExprKind::Str(unescape_define_string(&t[1..t.len() - 1])));
    }
    match t {
        "true" => Some(ExprKind::Bool(true)),
        "false" => Some(ExprKind::Bool(false)),
        "null" => Some(ExprKind::Null),
        _ if t.parse::<i64>().is_ok() || t.parse::<u64>().is_ok() || t.parse::<f64>().is_ok() => {
            Some(ExprKind::Number(t.to_string()))
        }
        _ => None,
    }
}

/// Backslash escapes in a double-quoted define value (the common set;
/// unknown escapes keep the escaped character).
fn unescape_define_string(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}
