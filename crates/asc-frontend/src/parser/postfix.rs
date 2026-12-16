//! Parser: postfix productions.

use super::{PResult, ParseError, Parser};
use crate::ast::{Expr, ExprKind, Selector, SelectorKind, UnOp};
use crate::diag::AscCode;
use crate::lexer::{Span, TokenKind};

impl Parser {
    /// Wraps `base` in a member access with `kind` spanning from `dot`.
    fn member_at(&self, base: Expr, kind: SelectorKind, dot: Span) -> Expr {
        let s = base.span;
        let sel = Selector {
            kind,
            span: self.span_thru(dot),
        };
        self.spanned(
            s,
            ExprKind::Member {
                base: Box::new(base),
                selector: sel,
            },
        )
    }

    /// One guarded prefix-operand level (`enter_depth` around the
    /// recursive call so prefix chains cannot overflow the stack).
    fn guarded_unary(&mut self) -> PResult<Expr> {
        self.enter_depth()?;
        let result = self.parse_unary();
        self.leave_depth();
        result
    }

    pub(crate) fn parse_unary(&mut self) -> PResult<Expr> {
        let start = self.span();
        match self.peek_kind() {
            TokenKind::Minus => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: UnOp::Neg,
                        operand,
                    },
                ))
            }
            TokenKind::Plus => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: UnOp::Plus,
                        operand,
                    },
                ))
            }
            TokenKind::Bang => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: UnOp::Not,
                        operand,
                    },
                ))
            }
            TokenKind::Tilde => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: UnOp::BitNot,
                        operand,
                    },
                ))
            }
            TokenKind::KwTypeof => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: UnOp::Typeof,
                        operand,
                    },
                ))
            }
            TokenKind::PlusPlus | TokenKind::MinusMinus => {
                let is_inc = matches!(self.peek_kind(), TokenKind::PlusPlus);
                self.bump();
                // Prefix `++`/`--` applies to a reference: the operand is
                // parsed as a unary expression, so an identifier-ish operand
                // is expected here (`macromedia/asc/parser/Parser.java:2790`,
                // `parseUnaryExpression`).
                if !matches!(
                    self.peek_kind(),
                    TokenKind::Ident(_) | TokenKind::KwThis | TokenKind::KwSuper
                ) {
                    return Err(self.err(format!(
                        "Syntax error: expecting identifier before {}.",
                        self.peek_kind().reference_found()
                    )));
                }
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(
                    start,
                    ExprKind::Unary {
                        op: if is_inc { UnOp::PreInc } else { UnOp::PreDec },
                        operand,
                    },
                ))
            }
            TokenKind::KwDelete => {
                self.bump();
                let operand = Box::new(self.guarded_unary()?);
                Ok(self.spanned(start, ExprKind::Delete(operand)))
            }
            TokenKind::KwVoid => {
                self.bump();
                // Bare `void` is `void 0` (mirrors `parseUnaryExpression`).
                let operand = if matches!(
                    self.peek_kind(),
                    TokenKind::Comma | TokenKind::Semi | TokenKind::RParen
                ) {
                    Box::new(self.spanned(start, ExprKind::Number("0".to_string())))
                } else {
                    Box::new(self.guarded_unary()?)
                };
                Ok(self.spanned(start, ExprKind::Void(operand)))
            }
            _ => self.parse_postfix(),
        }
    }

    pub(crate) fn parse_postfix(&mut self) -> PResult<Expr> {
        let e = self.parse_new_or_primary()?;
        self.finish_postfix(e)
    }

    /// Full postfix chains (mirrors `parseFullPostfixExpressionPrime`):
    /// property operators, calls, and postfix `++`/`--`.
    pub(crate) fn finish_postfix(&mut self, mut e: Expr) -> PResult<Expr> {
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let (next, advanced) = self.postfix_step(e, true)?;
            e = next;
            if !advanced {
                return Ok(e);
            }
        }
    }

    /// `new`-operand chains (mirrors `parseFullNewSubexpressionPrime`):
    /// property operators only — a following `(…)` belongs to `new`.
    pub(crate) fn finish_new_prime(&mut self, mut e: Expr) -> PResult<Expr> {
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let (next, advanced) = self.postfix_step(e, false)?;
            e = next;
            if !advanced {
                return Ok(e);
            }
        }
    }

    /// One postfix step: returns the (possibly rebuilt) expression plus
    /// whether a postfix operator was consumed (`false` = no postfix
    /// operator follows). `full` selects the call/postfix-`++` tail
    /// (`parseFullPostfix…`) over the `new`-operand tail
    /// (`parseFullNewSubexpressionPrime`).
    /// `.` member forms (mirrors `parsePropertyOperator` feeding a whole
    /// `parseQualifiedIdentifier`, not the base).
    fn postfix_dot(&mut self, mut e: Expr) -> PResult<(Expr, bool)> {
        let ds = self.span();
        self.bump();
        match self.peek_kind().clone() {
            TokenKind::LParen => {
                // `.(…)` filter (mirrors `filterOperator`).
                self.bump();
                let mut conds = Vec::new();
                if !matches!(self.peek_kind(), TokenKind::RParen) {
                    loop {
                        conds.push(self.parse_expr()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RParen)?;
                e = self.member_at(e, SelectorKind::Filter(conds), ds);
                Ok((e, true))
            }
            TokenKind::Lt => {
                // `.<T, …>` apply-type (mirrors
                // `parseTemplatizedTypeExpression`).
                self.bump();
                let args = self.parse_type_args()?;
                e = self.member_at(e, SelectorKind::ApplyType(args), ds);
                Ok((e, true))
            }
            TokenKind::At => {
                // `.@…` attribute selector (the `@` belongs to the
                // qualified tail, as in `parseSimpleQualifiedIdentifier`).
                self.bump();
                let q = self.parse_at_qualified()?;
                e = self.member_at(e, SelectorKind::Qualified(q), ds);
                Ok((e, true))
            }
            _ => {
                // `.name` or `.ns::name` — the qualifier is standalone
                // (mirrors `parsePropertyOperator` feeding a whole
                // `parseQualifiedIdentifier`, not the base).
                let kind =
                    if self.is_name_start() && matches!(self.peek2_kind(), TokenKind::ColonColon) {
                        let qname = self.parse_member_name()?;
                        let qs = self.span_thru(ds);
                        self.expect(&TokenKind::ColonColon)?;
                        let qe = Expr::new(ExprKind::Ident(qname), qs);
                        SelectorKind::Qualified(self.parse_qualified_tail(Some(qe), false)?)
                    } else {
                        SelectorKind::Name(self.parse_member_name()?)
                    };
                e = self.member_at(e, kind, ds);
                Ok((e, true))
            }
        }
    }

    /// `..sel` descendants (mirrors the `DOUBLEDOT_TOKEN` branch).
    fn postfix_dotdot(&mut self, mut e: Expr) -> PResult<(Expr, bool)> {
        // `..sel` descendants (mirrors the `DOUBLEDOT_TOKEN` branch).
        let ds = self.span();
        self.bump();
        let inner = if self.eat(&TokenKind::At) {
            SelectorKind::Qualified(self.parse_at_qualified()?)
        } else if self.is_name_start() && matches!(self.peek2_kind(), TokenKind::ColonColon) {
            let qname = self.parse_member_name()?;
            let qs = self.span_thru(ds);
            self.expect(&TokenKind::ColonColon)?;
            let qe = Expr::new(ExprKind::Ident(qname), qs);
            SelectorKind::Qualified(self.parse_qualified_tail(Some(qe), false)?)
        } else {
            SelectorKind::Name(self.parse_member_name()?)
        };
        e = self.member_at(e, SelectorKind::Descendants(Box::new(inner)), ds);
        Ok((e, true))
    }

    pub(crate) fn postfix_step(&mut self, mut e: Expr, full: bool) -> PResult<(Expr, bool)> {
        // Postfix `++` / `--` (ASI-guarded, full postfix only).
        if full {
            match self.peek_kind() {
                TokenKind::PlusPlus if !self.peek().newline_before => {
                    self.bump();
                    let s = e.span;
                    e = self.spanned(
                        s,
                        ExprKind::Unary {
                            op: UnOp::PostInc,
                            operand: Box::new(e),
                        },
                    );
                    return Ok((e, true));
                }
                TokenKind::MinusMinus if !self.peek().newline_before => {
                    self.bump();
                    let s = e.span;
                    e = self.spanned(
                        s,
                        ExprKind::Unary {
                            op: UnOp::PostDec,
                            operand: Box::new(e),
                        },
                    );
                    return Ok((e, true));
                }
                _ => {}
            }
        }
        match self.peek_kind().clone() {
            TokenKind::Dot => self.postfix_dot(e),
            TokenKind::DotDot => self.postfix_dotdot(e),
            TokenKind::ColonColon => {
                self.bump();
                // `CONFIG::name`: the reference substitutes the define's
                // literal value (its generated `config namespace` consts
                // are compile-time constants, inlined by the optimizer).
                // With no `-define` it reports
                // `Access of undefined property {name}.` at the name.
                if matches!(&e.kind, ExprKind::Ident(n) if n == "CONFIG")
                    && let TokenKind::Ident(name) = self.peek_kind().clone()
                {
                    let at = self.peek().span;
                    let Some(value) = self.defines.get(&name).cloned() else {
                        return Err(ParseError {
                            offset: at.offset,
                            line: at.line,
                            column: at.column,
                            message: format!("Access of undefined property {name}."),
                            code: AscCode::Uncoded,
                        });
                    };
                    let s = e.span;
                    if let Some(lit) = define_literal(&value) {
                        self.bump();
                        e = self.spanned(s, lit);
                        return Ok((e, true));
                    }
                    // Non-literal define text: keep the qualified form
                    // (the reference rejects it at the config const, a
                    // diagnostic handled before emission).
                    let q = self.parse_qualified_tail(Some(e), false)?;
                    e = self.spanned(s, ExprKind::Qualified(q));
                    return Ok((e, true));
                }
                let s = e.span;
                let q = self.parse_qualified_tail(Some(e), false)?;
                e = self.spanned(s, ExprKind::Qualified(q));
                Ok((e, true))
            }
            TokenKind::LBracket => {
                let bs = self.span();
                self.bump();
                let idx = self.parse_expr()?;
                self.expect(&TokenKind::RBracket)?;
                e = self.member_at(e, SelectorKind::Computed(Box::new(idx)), bs);
                Ok((e, true))
            }
            TokenKind::LParen if full => {
                self.bump();
                let args = self.parse_args()?;
                self.expect(&TokenKind::RParen)?;
                let s = e.span;
                e = self.spanned(
                    s,
                    ExprKind::Call {
                        callee: Box::new(e),
                        args,
                    },
                );
                Ok((e, true))
            }
            _ => Ok((e, false)),
        }
    }
}

/// Literal node for a `-define` value text (the reference inlines its
/// generated `config namespace` consts): single-quoted text becomes a
/// string of the inner text verbatim, double-quoted text a string of
/// the unescaped inner text, and unquoted `true`/`false`/`null`/numbers
/// the typed literals (all verified against `-optimize=false` output).
/// `None` for non-literal text (bare identifiers etc.).
fn define_literal(value: &str) -> Option<ExprKind> {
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
