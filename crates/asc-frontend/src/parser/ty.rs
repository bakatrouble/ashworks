//! Parser: ty productions.

use super::{PResult, ParseError, Parser};
use crate::ast::{Expr, TypeExpression};
use crate::diag::AscCode;
use crate::lexer::{Span, Token, TokenKind};

impl Parser {
    pub(crate) fn parse_args(&mut self) -> PResult<Vec<Expr>> {
        let mut args = Vec::new();
        // Like Java `parseArguments`: only an empty `()` skips argument
        // parsing; at `}`/EOF the reference still reports the missing
        // expression (`expecting identifier ...`) before the `)` error.
        while !matches!(self.peek_kind(), TokenKind::RParen) {
            match self.parse_expr() {
                Ok(arg) => args.push(arg),
                // Recovery keeps the first error and lets the caller report
                // the missing `)` (mirrors the Java cascade); anything
                // already consumed stays consumed.
                Err(error) if self.recover => {
                    self.errors.push(error);
                    break;
                }
                Err(error) => return Err(error),
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(args)
    }

    // ---------- names / types ----------

    pub(crate) fn expect_ident(&mut self) -> PResult<String> {
        if matches!(self.peek_kind(), TokenKind::Ident(_)) {
            // `match` on the bumped token keeps the borrow checker happy.
            match self.bump().kind {
                TokenKind::Ident(s) => return Ok(s),
                _ => unreachable!(),
            }
        }
        // Java `parseIdentifierString`: anything else is
        // `kError_Parser_ExpectedToken` for the `identifier` class.
        let error = self.err(format!(
            "Syntax error: expecting identifier before {}.",
            self.peek_kind().reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        // Recovery mirrors Java `match(IDENTIFIER_TOKEN)`: record, skip to
        // an identifier (adopting its text), and continue.
        self.errors.push(error);
        match self.skip_to_match(&TokenKind::Ident(String::new())) {
            Some(Token {
                kind: TokenKind::Ident(s),
                ..
            }) => Ok(s),
            _ => Ok(String::new()),
        }
    }

    pub(crate) fn parse_dotted_name_allow_star(&mut self) -> PResult<(String, Option<Span>)> {
        let mut out = String::new();
        let mut last_dot = None;
        if self.eat(&TokenKind::Star) {
            return Ok(("*".to_string(), None));
        }
        out.push_str(&self.expect_ident()?);
        while self.at(&TokenKind::Dot) {
            last_dot = Some(self.span());
            self.bump();
            if self.eat(&TokenKind::Star) {
                out.push_str(".*");
                break;
            }
            out.push('.');
            out.push_str(&self.expect_ident()?);
        }
        Ok((out, last_dot))
    }

    /// A type in type position. Mirrors `TypeExpressionNode`:
    /// `SimpleTypeIdentifier ("." "<" TypeExpressionList ">")?` plus `*`
    /// and `void`, with an optional trailing `?` in annotation positions
    /// (`as`/`is`/`instanceof` pass `allow_nullable: false` so `?` still
    /// starts a ternary). `C.<T>` and dotted `a.b.<T>` apply forms share
    /// one path (Java's `DOTLESSTHAN_TOKEN`).
    pub(crate) fn parse_type_expression(
        &mut self,
        allow_nullable: bool,
    ) -> PResult<TypeExpression> {
        self.enter_depth()?;
        let result = self.parse_type_expression_inner(allow_nullable);
        self.leave_depth();
        result
    }

    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "one loop mirroring parseTypeExpression with the qualified-tail outcomes"
    )]
    fn parse_type_expression_inner(&mut self, allow_nullable: bool) -> PResult<TypeExpression> {
        let start = self.span();
        if self.eat(&TokenKind::Star) {
            return Ok(TypeExpression {
                base: "*".to_string(),
                args: Vec::new(),
                nullable: false,
                span: self.span_thru(start),
            });
        }
        // `void` is a valid return type.
        if matches!(self.peek_kind(), TokenKind::KwVoid) {
            self.bump();
            return Ok(TypeExpression {
                base: "void".to_string(),
                args: Vec::new(),
                nullable: false,
                span: self.span_thru(start),
            });
        }
        let mut base = self.expect_ident()?;
        let first_name = base.clone();
        let mut last_seg = base.clone();
        let mut args = Vec::new();
        // Cast-position (`as`/`is`/`instanceof`) qualified-tail
        // tracking for the Access outcomes below.
        let mut q_ns: Option<String> = None;
        let mut q_name: Option<(String, Span)> = None;
        let mut q_star: Option<Span> = None;
        let mut q_bracket = false;
        let mut q_applied = false;
        // Qualified type tail (`ns::name[.more]`, `a.b::c`): the
        // reference resolves the type semantically and reports
        // `Type was not found or was not a compile-time constant: %s.`
        // (`kError_UnknownType`, `ErrorConstants.java:263`) at the
        // last name token — the argument is the trailing dotted
        // segment after `::`, empty for a bare `ns::name`. Cast
        // positions (`as`/`is`/`instanceof`, `allow_nullable:
        // false`) take the Access outcomes below; defined consts
        // defer to the semantics coercion check.
        let mut qualified: Option<(Span, String)> = None;
        loop {
            // `.<T, …>` apply-type: `.` directly followed by `<`.
            if matches!(self.peek_kind(), TokenKind::Dot)
                && matches!(self.peek2_kind(), TokenKind::Lt)
            {
                self.bump();
                self.bump();
                if qualified.is_some() {
                    q_applied = true;
                }
                args = self.parse_type_args(allow_nullable)?;
                break;
            }
            if matches!(self.peek_kind(), TokenKind::ColonColon) {
                q_ns = Some(last_seg.clone());
                self.bump();
                base.push_str("::");
                if self.eat(&TokenKind::Star) {
                    base.push('*');
                    q_star = Some(self.toks[self.pos - 1].span);
                    qualified = Some((self.toks[self.pos - 1].span, String::new()));
                } else if self.eat(&TokenKind::LBracket) {
                    let _ = self.parse_type_expression(true)?;
                    let close = self.expect(&TokenKind::RBracket)?;
                    base.push_str("[]");
                    q_bracket = true;
                    qualified = Some((close.span, String::new()));
                } else {
                    let at = self.span();
                    let name = self.expect_ident()?;
                    base.push_str(&name);
                    last_seg.clone_from(&name);
                    q_name = Some((name, at));
                    qualified = Some((at, String::new()));
                }
                continue;
            }
            if matches!(self.peek_kind(), TokenKind::Dot) {
                self.bump();
                let at = self.span();
                let name = self.expect_ident()?;
                base.push('.');
                base.push_str(&name);
                if qualified.is_some() && q_name.is_none() {
                    last_seg.clone_from(&name);
                }
                if qualified.is_some() {
                    qualified = Some((at, name));
                }
                continue;
            }
            break;
        }
        if allow_nullable && let Some((at, tail)) = &qualified {
            let error = ParseError {
                offset: at.offset,
                line: at.line,
                column: at.column,
                message: format!("Type was not found or was not a compile-time constant: {tail}."),
                code: AscCode::Uncoded,
            };
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
        }
        // Cast positions: the reference evaluates the qualified
        // tail as an expression (`ConfigurationEvaluator` folds
        // config refs, `ConstantEvaluator.java:1782-1787` coerces
        // the folded value to `Class` under static semantics).
        // Access-class outcomes are parser-phase here (defined
        // consts defer to the semantics coercion check, which is
        // strict-gated); type-argument tails are exempt
        // (`as Vector.<CONFIG::N>` accepts, probes).
        if !allow_nullable && qualified.is_some() && !q_applied && self.type_arg_depth == 0 {
            let outcome = self.cast_tail_error(
                &first_name,
                start,
                q_ns.as_deref(),
                q_name.as_ref(),
                q_star,
                q_bracket,
            );
            if let Some(error) = outcome {
                if !self.recover {
                    return Err(error);
                }
                self.errors.push(error);
            }
        }
        let nullable = allow_nullable && self.eat(&TokenKind::Question);
        Ok(TypeExpression {
            base,
            args,
            nullable,
            span: self.span_thru(start),
        })
    }

    /// Access-class outcome for a qualified cast type tail:
    /// bracket tails report the qualifier, star tails `*`,
    /// config namespaces report the name when it is not a
    /// registered define (undefined/invalid/malformed —
    /// `ConfigurationEvaluator` fold, `Parser.java:953-958`),
    /// other namespaces report the first qualifier segment
    /// (the qualifier evaluates as a load). Defined consts and
    /// reference-like defines defer (semantics coercion /
    /// entry diagnostic respectively).
    fn cast_tail_error(
        &self,
        first_name: &str,
        first_span: Span,
        ns: Option<&str>,
        q_name: Option<&(String, Span)>,
        star: Option<Span>,
        bracket: bool,
    ) -> Option<ParseError> {
        if bracket {
            return Some(Self::config_access_error(first_name, first_span));
        }
        if let Some(at) = star {
            return Some(Self::config_access_error("*", at));
        }
        let (named, name_span) = q_name?;
        let ns_name = ns?;
        if self.defines.is_config_ns(ns_name) {
            let key = (ns_name.to_string(), named.clone());
            if self.defines.consts.contains_key(&key) || self.defines.splices.contains_key(&key) {
                None
            } else {
                Some(Self::config_access_error(named, *name_span))
            }
        } else {
            Some(Self::config_access_error(first_name, first_span))
        }
    }

    /// `T, … >` after `.<` was consumed. `allow_nullable` (the
    /// annotation/cast mode) propagates into the arguments.
    pub(crate) fn parse_type_args(&mut self, allow_nullable: bool) -> PResult<Vec<TypeExpression>> {
        let mut args = Vec::new();
        self.type_arg_depth += 1;
        let result = self.parse_type_args_inner(allow_nullable, &mut args);
        self.type_arg_depth -= 1;
        result?;
        Ok(args)
    }

    fn parse_type_args_inner(
        &mut self,
        allow_nullable: bool,
        args: &mut Vec<TypeExpression>,
    ) -> PResult<()> {
        loop {
            args.push(self.parse_type_expression(allow_nullable)?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_gt_close()?;
        Ok(())
    }
}
