//! Parser: decl productions.

use super::{FunctionHead, PResult, Parser};
use crate::ast::{
    Attrs, ClassDef, FunctionDef, FunctionSig, InterfaceDef, InterfaceMember, MetaData, Param,
    Stmt, VarBinding, VarDef,
};
use crate::lexer::{Span, TokenKind};

impl Parser {
    pub(crate) fn parse_class(&mut self, attrs: Attrs, metadata: Vec<MetaData>) -> PResult<Stmt> {
        let start = self.span();
        self.expect(&TokenKind::KwClass)?;
        let name_span = self.span();
        let name = self.expect_ident()?;
        let mut base = None;
        let mut interfaces = Vec::new();
        if self.eat(&TokenKind::KwExtends) {
            base = Some(self.parse_type_expression(true)?);
        }
        if self.eat(&TokenKind::KwImplements) {
            loop {
                interfaces.push(self.parse_type_expression(true)?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::LBrace)?;
        self.push_block(super::program::BlockKind::Class);
        let mut members = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            let parsed = self.parse_stmt_or_decl();
            if let Some(member) = self.recover(parsed)? {
                members.push(member);
            }
        }
        self.pop_block();
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::Class(ClassDef {
            attrs,
            metadata,
            name,
            name_span: Some(name_span),
            base,
            interfaces,
            members,
            span: start,
        }))
    }

    pub(crate) fn parse_interface(
        &mut self,
        attrs: Attrs,
        metadata: Vec<MetaData>,
    ) -> PResult<Stmt> {
        let start = self.span();
        self.expect(&TokenKind::KwInterface)?;
        let name_span = self.span();
        let name = self.expect_ident()?;
        let mut bases = Vec::new();
        if self.eat(&TokenKind::KwExtends) {
            loop {
                bases.push(self.parse_type_expression(true)?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::LBrace)?;
        self.push_block(super::program::BlockKind::Interface);
        let mut members = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            // Instance-initializer block: the Java body is a general
            // `parseBlock`, so initializers are accepted, not just sigs.
            if matches!(self.peek_kind(), TokenKind::LBrace) {
                members.push(InterfaceMember::Init(self.parse_block_stmts()?));
                continue;
            }
            let (mut fattrs, fmetadata) = self.parse_attrs()?;
            self.parse_qualifier_attrs(&mut fattrs);
            self.expect(&TokenKind::KwFunction)?;
            let (mname, mname_span, sig, accessor) = self.parse_function_head()?;
            // Keep accessor flags in attrs (mirrors FunctionDef fields);
            // the emitter keys getter/setter traits and debug off these.
            if accessor.0 {
                fattrs.push("get".to_string());
            } else if accessor.1 {
                fattrs.push("set".to_string());
            }
            members.push(InterfaceMember::Method {
                attrs: fattrs,
                metadata: fmetadata,
                name: mname,
                name_span: mname_span,
                sig: Box::new(sig),
            });
            self.expect_terminator()?;
        }
        self.pop_block();
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::Interface(InterfaceDef {
            attrs,
            metadata,
            name,
            name_span: Some(name_span),
            bases,
            members,
            span: start,
        }))
    }

    pub(crate) fn parse_function_decl(
        &mut self,
        attrs: Attrs,
        metadata: Vec<MetaData>,
    ) -> PResult<Stmt> {
        let start = self.span();
        self.expect(&TokenKind::KwFunction)?;
        // Declarations need a name (anonymous functions are expressions
        // only): `public function( …` reports the `(` like the reference.
        if !matches!(
            self.peek_kind(),
            TokenKind::Ident(_) | TokenKind::KwGet | TokenKind::KwSet
        ) {
            let error = self.err(format!(
                "Syntax error: expecting identifier before {}.",
                self.peek_kind().reference_found()
            ));
            if !self.recover {
                return Err(error);
            }
            // Recovery mirrors Java `match(IDENTIFIER_TOKEN)`: record, skip
            // to the adopted name, and parse the head (the `(`-skip is what
            // produces the follow-on leftparen/identifier/rightparen trio).
            self.errors.push(error);
            self.skip_to_match(&TokenKind::Ident(String::new()));
        }
        let (name, name_span, sig, accessor) = self.parse_function_head()?;
        let (getter, setter) = accessor;
        let (body, close_span) = if matches!(self.peek_kind(), TokenKind::LBrace) {
            self.push_block(super::program::BlockKind::Function);
            let parsed = self.parse_block_closed();
            self.pop_block();
            let (stmts, close) = parsed?;
            (Some(stmts), Some(close))
        } else if matches!(self.peek_kind(), TokenKind::Semi) {
            self.bump();
            (None, None)
        } else if self.peek().newline_before || matches!(self.peek_kind(), TokenKind::Eof) {
            // Body-less form; at EOF the reference stays silent here
            // (only the enclosing unclosed blocks report rightbrace).
            (None, None)
        } else {
            let error = self.err("Syntax error: missing left brace ({) before the function body.");
            if !self.recover {
                return Err(error);
            }
            // Recovery: record, skip to the statement terminator, and
            // continue with a body-less declaration so following members
            // still parse (the member loop resync would otherwise
            // re-parse the skipped `var …` and invent a second error).
            self.errors.push(error);
            self.skip_to_match(&TokenKind::Semi);
            (None, None)
        };
        Ok(Stmt::Function(FunctionDef {
            attrs,
            metadata,
            name,
            name_span,
            sig,
            body,
            close_span,
            is_getter: getter,
            is_setter: setter,
            span: start,
        }))
    }

    /// After `function`: optional `get`/`set`, optional name, params, return type.
    pub(crate) fn parse_function_head(&mut self) -> PResult<FunctionHead> {
        let mut getter = false;
        let mut setter = false;
        // `get`/`set` accessor only when followed by an identifier + `(`.
        if matches!(self.peek_kind(), TokenKind::KwGet | TokenKind::KwSet)
            && matches!(self.peek2_kind(), TokenKind::Ident(_))
        {
            let kw = self.bump();
            getter = matches!(kw.kind, TokenKind::KwGet);
            setter = !getter;
        }
        let (name, name_span) = match self.peek_kind() {
            TokenKind::Ident(_) => {
                let span = self.span();
                (Some(self.expect_ident()?), Some(span))
            }
            TokenKind::KwGet | TokenKind::KwSet => {
                let t = self.bump();
                (
                    Some(t.kind.keyword_text().unwrap_or("get").to_string()),
                    Some(t.span),
                )
            }
            _ => (None, None),
        };
        self.expect(&TokenKind::LParen)?;
        let mut params = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
            params.push(self.parse_param()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let close_span = self.span();
        self.expect(&TokenKind::RParen)?;
        let return_type = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type_expression(true)?)
        } else {
            None
        };
        // Lint return-type warning position: signature mark (the
        // token after `)`) minus two columns
        // (`LintEvaluator.java:2026`).
        let no_return_span = if return_type.is_none() {
            let after = self.span();
            if after.line == close_span.line && after.column >= 2 {
                Some(Span {
                    offset: after.offset.saturating_sub(2),
                    len: 0,
                    line: after.line,
                    column: after.column - 2,
                })
            } else {
                Some(close_span)
            }
        } else {
            None
        };
        Ok((
            name,
            name_span,
            FunctionSig {
                params,
                return_type,
                no_return_span,
            },
            (getter, setter),
        ))
    }

    pub(crate) fn parse_param(&mut self) -> PResult<Param> {
        let rest = self.eat(&TokenKind::DotDotDot);
        let span = self.span();
        let name = self.expect_ident()?;
        let ty = if self.eat(&TokenKind::Colon) {
            // A reserved word in type position is never a valid type
            // (Java `kError_Parser_keywordInsteadOfTypeExpr`). `void` is
            // left accepted.
            let found = self.peek_kind().clone();
            if !matches!(found, TokenKind::KwVoid) && found.keyword_text().is_some() {
                let error = self.err(format!(
                    "Syntax error: {} is not a valid type.",
                    found.reference_name()
                ));
                if !self.recover {
                    return Err(error);
                }
                // Recovery mirrors Java: record, consume the keyword, and
                // continue without a type annotation (the missing `)` is
                // reported by the parameter-list close).
                self.errors.push(error);
                self.bump();
                None
            } else {
                Some(self.parse_type_expression(true)?)
            }
        } else {
            None
        };
        let default = if self.eat(&TokenKind::Assign) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        Ok(Param {
            name,
            span,
            ty,
            default,
            rest,
        })
    }

    pub(crate) fn parse_var(&mut self, attrs: Attrs, metadata: Vec<MetaData>) -> PResult<Stmt> {
        let start = self.span();
        let is_const = matches!(self.peek_kind(), TokenKind::KwConst);
        self.bump();
        let mut bindings = Vec::new();
        loop {
            let span = self.span();
            let name = self.expect_ident()?;
            let ty = if self.eat(&TokenKind::Colon) {
                Some(self.parse_type_expression(true)?)
            } else {
                None
            };
            let init = if self.eat(&TokenKind::Assign) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            bindings.push(VarBinding {
                name,
                span,
                ty,
                init,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        // No terminator here: Java `parseVariableDefinition` leaves the
        // semicolon to the caller (directive `matchSemicolon`, or the
        // for-header `match(SEMICOLON)` in `parse_for`).
        Ok(Stmt::Var(VarDef {
            attrs,
            metadata,
            is_const,
            bindings,
            span: start,
        }))
    }

    // ---------- namespace / pragma directives ----------

    /// `namespace N [= v]` / `config namespace N` (mirrors
    /// `Parser.parseNamespaceDefinition`; the `namespace` keyword itself is
    /// consumed by the caller).
    pub(crate) fn parse_namespace_def(
        &mut self,
        attrs: Attrs,
        metadata: Vec<MetaData>,
        is_config: bool,
    ) -> PResult<Stmt> {
        let start = self.span();
        let name_span = self.span();
        let name = self.expect_ident()?;
        if is_config && matches!(self.peek_kind(), TokenKind::Assign) {
            return Err(self.err("`config namespace` takes no value"));
        }
        // Java parses a general assignment under non-`es4_nullability`; the
        // spike accepts the full expression (covers `= "uri"` and `= a.b`).
        let value = if self.eat(&TokenKind::Assign) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect_terminator()?;
        Ok(Stmt::NamespaceDef {
            attrs,
            metadata,
            name,
            name_span: Some(name_span),
            value,
            is_config,
            span: start,
        })
    }

    // ---------- statements ----------

    pub(crate) fn parse_block_stmts(&mut self) -> PResult<Vec<Stmt>> {
        Ok(self.parse_block_closed()?.0)
    }

    /// Block plus the span of its closing `}` (in recovery, the token the
    /// close-expect stopped at). Function bodies record it so `Function
    /// does not return a value.` points at the `}`, like the reference.
    pub(crate) fn parse_block_closed(&mut self) -> PResult<(Vec<Stmt>, Span)> {
        self.enter_depth()?;
        let result = self.parse_block_closed_inner();
        self.leave_depth();
        result
    }

    fn parse_block_closed_inner(&mut self) -> PResult<(Vec<Stmt>, Span)> {
        self.expect(&TokenKind::LBrace)?;
        let mut out = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            let parsed = self.parse_stmt_or_decl();
            if let Some(stmt) = self.recover(parsed)? {
                out.push(stmt);
            }
        }
        let close = self.expect(&TokenKind::RBrace)?;
        Ok((out, close.span))
    }
}
