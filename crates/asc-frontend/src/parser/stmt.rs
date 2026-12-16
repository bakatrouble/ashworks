//! Parser: stmt productions.

use super::{PResult, Parser};
use crate::ast::{Case, Catch, ForInBinding, ForInit, Param, Stmt, VarBinding, VarDef};
use crate::lexer::{Span, TokenKind};

/// Position just past a `break`/`continue` keyword: the reference ASC
/// caret for `Target of break statement was not found.` sits after the
/// keyword (`break;` → col 6).
fn keyword_end(start: Span, keyword: &str) -> Span {
    Span {
        offset: start.offset + keyword.len(),
        len: 0,
        line: start.line,
        column: start.column + u32::try_from(keyword.len()).unwrap_or(0),
    }
}

impl Parser {
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per statement keyword, mirroring Parser.parseStatement"
    )]
    pub(crate) fn parse_stmt(&mut self) -> PResult<Stmt> {
        // `CONFIG::name { … }` conditional block: spliced only when the
        // `-define` value is truthy; excluded bodies still parse (syntax
        // errors surface) but contribute no statements.
        if let Some(stmt) = self.parse_config_block_stmt()? {
            return Ok(stmt);
        }
        match self.peek_kind() {
            TokenKind::LBrace => Ok(Stmt::Block(self.parse_block_stmts()?)),
            TokenKind::Semi => {
                self.bump();
                Ok(Stmt::Empty)
            }
            TokenKind::KwIf => self.parse_if(),
            TokenKind::KwWhile => self.parse_while(),
            TokenKind::KwDo => self.parse_do(),
            TokenKind::KwFor => self.parse_for(),
            TokenKind::KwSwitch => self.parse_switch(),
            TokenKind::KwTry => self.parse_try(),
            TokenKind::KwReturn => {
                let start = self.peek().span;
                self.bump();
                let v = if matches!(
                    self.peek_kind(),
                    TokenKind::Semi | TokenKind::RBrace | TokenKind::Eof
                ) || self.peek().newline_before
                {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect_terminator()?;
                Ok(Stmt::Return {
                    expr: v,
                    span: keyword_end(start, "return"),
                })
            }
            TokenKind::KwBreak => {
                let start = self.peek().span;
                self.bump();
                let label = self.try_label_after_jump()?;
                self.expect_terminator()?;
                Ok(Stmt::Break {
                    label,
                    span: keyword_end(start, "break"),
                })
            }
            TokenKind::KwContinue => {
                let start = self.peek().span;
                self.bump();
                let label = self.try_label_after_jump()?;
                self.expect_terminator()?;
                Ok(Stmt::Continue {
                    label,
                    span: keyword_end(start, "continue"),
                })
            }
            TokenKind::KwThrow => {
                self.bump();
                let v = self.parse_expr()?;
                self.expect_terminator()?;
                Ok(Stmt::Throw(v))
            }
            TokenKind::KwWith => {
                self.bump();
                self.expect(&TokenKind::LParen)?;
                let target = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                let body = Box::new(self.parse_stmt_or_decl()?);
                Ok(Stmt::With { target, body })
            }
            TokenKind::KwUse => {
                self.bump();
                if self.eat(&TokenKind::KwNamespace) {
                    let span = self.span();
                    let ns = self.parse_dotted_name_allow_star()?.0;
                    self.expect_terminator()?;
                    Ok(Stmt::UseNamespace { name: ns, span })
                } else {
                    // Non-namespace `use` is a pragma list under
                    // `es4_numerics` (mirrors `parseUseDirective` falling
                    // through to `parsePragmaItemList`); the spike accepts it
                    // unconditionally.
                    let mut items = vec![self.parse_pragma_item()?];
                    while self.eat(&TokenKind::Comma) {
                        items.push(self.parse_pragma_item()?);
                    }
                    self.expect_terminator()?;
                    Ok(Stmt::UsePragma(items))
                }
            }
            TokenKind::KwSuper if matches!(self.peek2_kind(), TokenKind::LParen) => {
                self.parse_super_stmt()
            }
            _ => {
                // Labeled statement `name: stmt`, else expression statement.
                if matches!(self.peek_kind(), TokenKind::Ident(_))
                    && matches!(self.peek2_kind(), TokenKind::Colon)
                {
                    let label = self.expect_ident()?;
                    self.bump(); // `:`
                    let body = Box::new(self.parse_stmt_or_decl()?);
                    return Ok(Stmt::Labeled { label, body });
                }
                let err_mark = self.errors.len();
                let e = self.parse_expr()?;
                if let Some(stmt) = self.try_label_stmt(&e, err_mark)? {
                    return Ok(stmt);
                }
                self.finish_expr_stmt(e)
            }
        }
    }

    pub(crate) fn try_label_after_jump(&mut self) -> PResult<Option<String>> {
        if matches!(self.peek_kind(), TokenKind::Ident(_)) && !self.peek().newline_before {
            Ok(Some(self.expect_ident()?))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn parse_super_stmt(&mut self) -> PResult<Stmt> {
        let span = self.span();
        self.expect(&TokenKind::KwSuper)?;
        self.expect(&TokenKind::LParen)?;
        let args = self.parse_args()?;
        self.expect(&TokenKind::RParen)?;
        self.expect_terminator()?;
        Ok(Stmt::SuperCall { args, span })
    }

    pub(crate) fn parse_if(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwIf)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        let then_branch = Box::new(self.parse_stmt_or_decl()?);
        let else_branch = if self.eat(&TokenKind::KwElse) {
            Some(Box::new(self.parse_stmt_or_decl()?))
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then_branch,
            else_branch,
        })
    }

    pub(crate) fn parse_while(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwWhile)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt_or_decl()?);
        Ok(Stmt::While { cond, body })
    }

    pub(crate) fn parse_do(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwDo)?;
        let body = Box::new(self.parse_stmt_or_decl()?);
        self.expect(&TokenKind::KwWhile)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        self.expect_terminator()?;
        Ok(Stmt::DoWhile { body, cond })
    }

    pub(crate) fn parse_for(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwFor)?;
        let each = self.eat(&TokenKind::KwEach);
        // The reference reports a fixed `kError_Parser_ExpectedLeftParen`
        // here ("expecting left parenthesis before the identifier"), not
        // the generic expected-token shape.
        if !self.eat(&TokenKind::LParen) {
            return Err(self.err("Syntax error: expecting left parenthesis before the identifier."));
        }
        // Try `for (x in obj)` / `for each (x in obj)`: parse a binding-ish
        // prefix, then check for `in`. The attempt is speculative (rewound
        // below), so recovery recording is suspended: a failed `for(;;)`
        // header must not leave errors behind.
        let checkpoint = (self.pos, self.pending.len(), self.errors.len());
        let saved_recover = self.recover;
        self.recover = false;
        let binding = self.parse_for_in_binding();
        self.recover = saved_recover;
        if let Ok(binding) = binding {
            if matches!(self.peek_kind(), TokenKind::KwIn) {
                self.bump();
                let target = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                let body = Box::new(self.parse_stmt_or_decl()?);
                return Ok(Stmt::ForIn {
                    each,
                    binding,
                    target,
                    body,
                });
            }
            // Not a for-in: rewind and parse classic headers.
            self.pos = checkpoint.0;
            self.pending.truncate(checkpoint.1);
            self.errors.truncate(checkpoint.2);
            if each {
                return Err(self.err("`each` is only valid in `for each..in`"));
            }
        } else {
            self.pos = checkpoint.0;
            self.pending.truncate(checkpoint.1);
            self.errors.truncate(checkpoint.2);
        }
        let init = if matches!(self.peek_kind(), TokenKind::Semi) {
            None
        } else if matches!(self.peek_kind(), TokenKind::KwVar | TokenKind::KwConst) {
            let attrs = Vec::new();
            match self.parse_var(attrs, Vec::new())? {
                Stmt::Var(v) => Some(ForInit::Var(v)),
                _ => unreachable!(),
            }
        } else {
            let e = self.parse_expr()?;
            Some(ForInit::Expr(e))
        };
        // Java `parseForStatement` runs `match(SEMICOLON)` after the init
        // in all forms (`Parser.java:3871`); `parse_var` leaves the
        // separator to this match (its `{`-retract keeps the condition's
        // object literal single-open).
        self.expect(&TokenKind::Semi)?;
        let cond = if matches!(self.peek_kind(), TokenKind::Semi) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::Semi)?;
        let step = if matches!(self.peek_kind(), TokenKind::RParen) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt_or_decl()?);
        Ok(Stmt::For {
            init,
            cond,
            step,
            body,
        })
    }

    pub(crate) fn parse_for_in_binding(&mut self) -> PResult<ForInBinding> {
        if matches!(self.peek_kind(), TokenKind::KwVar | TokenKind::KwConst) {
            let is_const = matches!(self.peek_kind(), TokenKind::KwConst);
            let start = self.span();
            self.bump();
            let span = self.span();
            let name = self.expect_ident()?;
            let ty = if self.eat(&TokenKind::Colon) {
                Some(self.parse_type_expression(true)?)
            } else {
                None
            };
            Ok(ForInBinding::Var(VarDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
                is_const,
                bindings: vec![VarBinding {
                    name,
                    span,
                    ty,
                    init: None,
                }],
                span: start,
            }))
        } else {
            // `in` ends the target here (mirrors `noIn_mode`).
            let saved = self.allow_in;
            self.allow_in = false;
            let e = self.parse_expr();
            self.allow_in = saved;
            Ok(ForInBinding::Expr(e?))
        }
    }

    pub(crate) fn parse_switch(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwSwitch)?;
        self.expect(&TokenKind::LParen)?;
        let scrutinee = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        self.expect(&TokenKind::LBrace)?;
        let mut cases = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            if self.eat(&TokenKind::KwCase) {
                let value = Some(self.parse_expr()?);
                self.expect(&TokenKind::Colon)?;
                let mut body = Vec::new();
                while !matches!(
                    self.peek_kind(),
                    TokenKind::KwCase | TokenKind::KwDefault | TokenKind::RBrace | TokenKind::Eof
                ) {
                    let parsed = self.parse_stmt_or_decl();
                    if let Some(stmt) = self.recover(parsed)? {
                        body.push(stmt);
                    }
                }
                cases.push(Case { value, body });
            } else if self.eat(&TokenKind::KwDefault) {
                self.expect(&TokenKind::Colon)?;
                let mut body = Vec::new();
                while !matches!(
                    self.peek_kind(),
                    TokenKind::KwCase | TokenKind::KwDefault | TokenKind::RBrace | TokenKind::Eof
                ) {
                    let parsed = self.parse_stmt_or_decl();
                    if let Some(stmt) = self.recover(parsed)? {
                        body.push(stmt);
                    }
                }
                cases.push(Case { value: None, body });
            } else {
                self.bad_case_head()?;
                cases.push(Case {
                    value: None,
                    body: Vec::new(),
                });
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::Switch { scrutinee, cases })
    }

    pub(crate) fn parse_try(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwTry)?;
        let body = Box::new(Stmt::Block(self.parse_block_stmts()?));
        let mut catches = Vec::new();
        while self.eat(&TokenKind::KwCatch) {
            self.expect(&TokenKind::LParen)?;
            let span = self.span();
            let name = self.expect_ident()?;
            let ty = if self.eat(&TokenKind::Colon) {
                Some(self.parse_type_expression(true)?)
            } else {
                None
            };
            self.expect(&TokenKind::RParen)?;
            let cbody = Box::new(Stmt::Block(self.parse_block_stmts()?));
            catches.push(Catch {
                param: Param {
                    name,
                    span,
                    ty,
                    default: None,
                    rest: false,
                },
                body: cbody,
            });
        }
        let finally = if self.eat(&TokenKind::KwFinally) {
            Some(Box::new(Stmt::Block(self.parse_block_stmts()?)))
        } else {
            None
        };
        if catches.is_empty() && finally.is_none() {
            // Java `kError_Parser_ExpectingCatchOrFinally` (+ recovery
            // cascade in `parse_all` mode, see `recover_try_cascade`).
            let first = self.err("Syntax error: expecting a catch or a finally clause.");
            return self.recover_try_cascade(first, body);
        }
        Ok(Stmt::Try {
            body,
            catches,
            finally,
        })
    }
}
