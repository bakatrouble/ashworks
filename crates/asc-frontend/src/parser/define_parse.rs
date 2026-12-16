//! `CONFIG::name` define support for the parser (conditional
//! compilation): entry points carrying `-define` values plus the
//! `CONFIG::name { … }` block statement production.

use super::program::BlockKind;
use super::{PResult, ParseError, Parser, Program, depth};
use crate::ast::Stmt;
use crate::diag::AscCode;
use crate::lexer::{TokenKind, tokenize, tokenize_all};

#[path = "define_eval.rs"]
pub(crate) mod define_eval;
pub(crate) use define_eval::{
    DefineSet, config_arg_include, config_attr_include, eval_define_values,
};

/// [`super::parse`] with `CONFIG::name` define values (`-define` pairs as
/// `(name, value)`; a `NS::name` key names a non-`CONFIG` namespace).
/// Routes through the Chumsky grammar;
/// `ASC_PARSER=handwritten` selects the handwritten oracle route instead.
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
    hand_parse(src, defines, false)
}

fn hand_parse(src: &str, defines: &[(String, String)], script_body: bool) -> PResult<Program> {
    let tokens = tokenize(src).map_err(|e| ParseError {
        offset: e.offset,
        line: e.line,
        column: e.column,
        message: e.message,
        code: e.code,
    })?;
    let set = eval_define_values(defines);
    if let Some(first) = set.entry_errors.first() {
        return Err(first.clone());
    }
    let mut p = Parser::new(tokens);
    p.defines = set;
    if script_body {
        p.push_block(BlockKind::Class);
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
    parse_script_body_with_defines(src, &[])
}

/// [`parse_script_body`] with `CONFIG::name` define values (the
/// reference parses script bodies inside the generated class under
/// the same ASC `Context`, config vars included —
/// `Parser.parseConfigValues` runs for the generated unit).
pub fn parse_script_body_with_defines(src: &str, defines: &[(String, String)]) -> PResult<Program> {
    if let Some(result) =
        super::chumsky_spike::dispatch_parse_script_body_with_defines(src, defines)
    {
        return result;
    }
    hand_parse(src, defines, true)
}

/// Handwritten-parser implementation of [`parse_script_body_with_defines`]
/// (oracle/debug route).
#[doc(hidden)]
pub fn parse_handwritten_script_body_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> PResult<Program> {
    hand_parse(src, defines, true)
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
    if let Some(result) =
        super::chumsky_spike::dispatch_parse_all_script_body_with_defines(src, defines)
    {
        return result;
    }
    parse_all_inner(src, defines, true)
}

/// Handwritten-parser implementation of [`parse_script_body_all_with_defines`]
/// (oracle/debug route).
#[doc(hidden)]
pub fn parse_all_handwritten_script_body_with_defines(
    src: &str,
    defines: &[(String, String)],
) -> Result<Program, Vec<ParseError>> {
    parse_all_inner(src, defines, true)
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
    let set = eval_define_values(defines);
    let entry_errors = set.entry_errors.clone();
    let mut p = Parser::new(tokens);
    if script_body {
        p.push_block(BlockKind::Class);
    }
    p.defines = set;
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
    parser_errors.extend(entry_errors);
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
    /// Lookahead at `pos`: `(ns, name, name_span)` when the next
    /// tokens are `Ident(ns) :: Ident(name)` with `ns` a config
    /// namespace. Does not consume.
    pub(crate) fn peek_config_ref(&self) -> Option<(String, String, crate::lexer::Span)> {
        if !self.pending.is_empty()
            || !matches!(self.peek_kind(), TokenKind::Ident(ns) if self.defines.is_config_ns(ns))
            || !matches!(self.peek2_kind(), TokenKind::ColonColon)
        {
            return None;
        }
        let TokenKind::Ident(ns) = self.peek_kind().clone() else {
            return None;
        };
        let name_tok = self.toks.get(self.pos + 2)?;
        let TokenKind::Ident(name) = &name_tok.kind else {
            return None;
        };
        Some((ns, name.clone(), name_tok.span))
    }

    /// Consume a peeked config reference (`peek_config_ref`).
    pub(crate) fn bump_config_ref(&mut self) {
        self.bump();
        self.bump();
        self.bump();
    }

    /// Undefined-config-name diagnostic at the name span.
    pub(crate) fn config_access_error(name: &str, span: crate::lexer::Span) -> ParseError {
        ParseError {
            offset: span.offset,
            line: span.line,
            column: span.column,
            message: format!("Access of undefined property {name}."),
            code: AscCode::Uncoded,
        }
    }

    /// `NS::name { … }` at statement start (any config namespace):
    /// a folded boolean attribute gates the body (`compileDefinition`,
    /// `ConfigurationEvaluator.java:1198-1215` — only `false` drops);
    /// the body is always parsed. `None` when not a config block.
    pub(crate) fn parse_config_block_stmt(&mut self) -> PResult<Option<Stmt>> {
        let Some((ns, name, name_span)) = self.peek_config_ref() else {
            return Ok(None);
        };
        let save = self.pos;
        self.bump_config_ref();
        if !matches!(self.peek_kind(), TokenKind::LBrace) {
            self.pos = save;
            return Ok(None);
        }
        let body = self.parse_block_stmts()?;
        match config_attr_include(&self.defines, &ns, &name) {
            Some(true) => Ok(Some(Stmt::Block(body))),
            Some(false) => Ok(Some(Stmt::Empty)),
            None => Err(Self::config_access_error(&name, name_span)),
        }
    }

    /// `NS::name <definition>` directive attribute at statement
    /// start (`Parser.java:4359-4373`): the following declaration
    /// compiles only when the folded value is not boolean `false`.
    /// The declaration is always parsed. Detection requires a
    /// definition starter (or attribute keyword/metadata) after
    /// the name; anything else stays an expression statement.
    pub(crate) fn parse_config_directive_stmt(&mut self) -> PResult<Option<Stmt>> {
        let Some((ns, name, name_span)) = self.peek_config_ref() else {
            return Ok(None);
        };
        let after = self.toks.get(self.pos + 3).map(|t| &t.kind);
        let is_directive = matches!(
            after,
            Some(
                TokenKind::KwVar
                    | TokenKind::KwConst
                    | TokenKind::KwFunction
                    | TokenKind::KwClass
                    | TokenKind::KwInterface
                    | TokenKind::KwNamespace
                    | TokenKind::KwImport
                    | TokenKind::KwUse
                    | TokenKind::KwInclude
                    | TokenKind::KwPublic
                    | TokenKind::KwPrivate
                    | TokenKind::KwProtected
                    | TokenKind::KwInternal
                    | TokenKind::KwStatic
                    | TokenKind::KwFinal
                    | TokenKind::KwOverride
                    | TokenKind::KwDynamic
                    | TokenKind::KwNative
                    | TokenKind::Star
                    | TokenKind::LBracket
            )
        );
        if !is_directive {
            return Ok(None);
        }
        self.bump_config_ref();
        let include = if let Some(v) = config_attr_include(&self.defines, &ns, &name) {
            v
        } else {
            let error = Self::config_access_error(&name, name_span);
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
            true
        };
        let stmt = self.parse_stmt_or_decl()?;
        Ok(Some(if include { stmt } else { Stmt::Empty }))
    }

    /// Config-attribute prefix at an object-field / array-element
    /// start (`Parser.java:1799-1806`, `:2021-2028`): when the next
    /// tokens are `ns::name` and an element/field starter follows,
    /// consumes the prefix and returns the inclusion verdict
    /// (`evalArrayOrObjectArgList`'s `toBoolean` gate,
    /// `ConfigurationEvaluator.java:191-225`). The reference loop
    /// starts at index 1 (`i > 0`), so the first item's attribute
    /// never gates — `index == 0` always includes. `None` when no
    /// prefix is present. Undefined names report `Access` at the
    /// name (fail-fast returns it; recovery records and includes).
    pub(crate) fn config_arg_prefix(
        &mut self,
        index: usize,
        starter: impl Fn(&TokenKind) -> bool,
    ) -> PResult<Option<bool>> {
        let Some((ns, name, name_span)) = self.peek_config_ref() else {
            return Ok(None);
        };
        let Some(next) = self.toks.get(self.pos + 3) else {
            return Ok(None);
        };
        if !starter(&next.kind) {
            return Ok(None);
        }
        self.bump_config_ref();
        if index == 0 {
            // Still diagnose an undefined name at the first item
            // (the reference folds the leading list node).
            if config_arg_include(&self.defines, &ns, &name).is_none()
                && !self
                    .defines
                    .splices
                    .contains_key(&(ns.clone(), name.clone()))
            {
                let error = Self::config_access_error(&name, name_span);
                if !self.recover {
                    return Err(error);
                }
                self.errors.push(error);
            }
            return Ok(Some(true));
        }
        let include = if let Some(v) = config_arg_include(&self.defines, &ns, &name) {
            v
        } else {
            let error = Self::config_access_error(&name, name_span);
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
            true
        };
        Ok(Some(include))
    }
}
