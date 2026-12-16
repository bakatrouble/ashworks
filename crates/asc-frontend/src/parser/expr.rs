//! Parser: expr productions.

use super::{PResult, Parser};
use crate::ast::{AssignOp, BinOp, Expr, ExprKind};
use crate::lexer::TokenKind;

/// A `super`-rooted member chain. The reference grammar treats a
/// compound assignment operator after such a base as a stray token
/// (`matchSemicolon` → "expecting semicolon before plusassign"),
/// not as an assignment — `super.x = …` stays valid.
fn super_rooted(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Super => true,
        ExprKind::Member { base, .. } => super_rooted(base),
        ExprKind::Paren(exprs) => exprs.len() == 1 && super_rooted(&exprs[0]),
        _ => false,
    }
}

impl Parser {
    // ---------- expressions (precedence climbing) ----------

    pub(crate) fn parse_expr(&mut self) -> PResult<Expr> {
        self.enter_depth()?;
        let result = self.parse_assign();
        self.leave_depth();
        result
    }

    pub(crate) fn parse_assign(&mut self) -> PResult<Expr> {
        let lhs = self.parse_conditional()?;
        let op = match self.peek_kind() {
            TokenKind::Assign => Some(AssignOp::Eq),
            TokenKind::PlusAssign => Some(AssignOp::Plus),
            TokenKind::MinusAssign => Some(AssignOp::Minus),
            TokenKind::StarAssign => Some(AssignOp::Star),
            TokenKind::SlashAssign => Some(AssignOp::Slash),
            TokenKind::PercentAssign => Some(AssignOp::Percent),
            TokenKind::AmpAssign => Some(AssignOp::Amp),
            TokenKind::PipeAssign => Some(AssignOp::Pipe),
            TokenKind::CaretAssign => Some(AssignOp::Caret),
            TokenKind::ShlAssign => Some(AssignOp::Shl),
            TokenKind::ShrAssign => Some(AssignOp::Shr),
            TokenKind::ShrUAssign => Some(AssignOp::ShrU),
            _ => None,
        };
        if let Some(op) = op {
            if op != AssignOp::Eq && super_rooted(&lhs) {
                // ASC's grammar only allows `=` on a `super` base; a
                // compound operator there is reported by the
                // terminator match (`kError_Parser_ExpectedSemicolon`,
                // "expecting semicolon before plusassign") at the
                // operator token.
                self.expect_terminator()?;
                return Ok(lhs);
            }
            self.bump();
            let start = lhs.span;
            self.enter_depth()?;
            let rhs = self.parse_assign(); // right-associative
            self.leave_depth();
            let rhs = rhs?;
            return Ok(self.spanned(
                start,
                ExprKind::Assign {
                    op,
                    target: Box::new(lhs),
                    value: Box::new(rhs),
                },
            ));
        }
        Ok(lhs)
    }

    pub(crate) fn parse_conditional(&mut self) -> PResult<Expr> {
        let cond = self.parse_or()?;
        if self.eat(&TokenKind::Question) {
            let start = cond.span;
            let then_branch = self.parse_expr()?;
            self.expect(&TokenKind::Colon)?;
            self.enter_depth()?;
            let else_branch = self.parse_conditional();
            self.leave_depth();
            let else_branch = else_branch?;
            return Ok(self.spanned(
                start,
                ExprKind::Conditional {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                },
            ));
        }
        Ok(cond)
    }

    pub(crate) fn parse_or(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_and()?;
        let mut steps = 0u32;
        while self.eat(&TokenKind::PipePipe) {
            self.chain_step(&mut steps)?;
            let start = lhs.span;
            let rhs = self.parse_and()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op: BinOp::Or,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_and(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_bitor()?;
        let mut steps = 0u32;
        while self.eat(&TokenKind::AmpAmp) {
            self.chain_step(&mut steps)?;
            let start = lhs.span;
            let rhs = self.parse_bitor()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op: BinOp::And,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_bitor(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_bitxor()?;
        let mut steps = 0u32;
        while matches!(self.peek_kind(), TokenKind::Pipe) {
            self.chain_step(&mut steps)?;
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_bitxor()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op: BinOp::BitOr,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_bitxor(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_bitand()?;
        let mut steps = 0u32;
        while matches!(self.peek_kind(), TokenKind::Caret) {
            self.chain_step(&mut steps)?;
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_bitand()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op: BinOp::BitXor,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_bitand(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_equality()?;
        let mut steps = 0u32;
        while matches!(self.peek_kind(), TokenKind::Amp) {
            self.chain_step(&mut steps)?;
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_equality()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op: BinOp::BitAnd,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_equality(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_relational()?;
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let op = match self.peek_kind() {
                TokenKind::EqEq => BinOp::EqEq,
                TokenKind::EqEqEq => BinOp::EqEqEq,
                TokenKind::BangEq => BinOp::BangEq,
                TokenKind::BangEqEq => BinOp::BangEqEq,
                _ => break,
            };
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_relational()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_relational(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_shift()?;
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let op = match self.peek_kind() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::LtEq,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::GtEq,
                TokenKind::KwIn if self.allow_in => BinOp::In,
                _ => break,
            };
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_shift()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        // `as` / `is` / `instanceof` bind like relational operators.
        let mut steps = 0u32;
        while let TokenKind::KwAs | TokenKind::KwIs | TokenKind::KwInstanceof = self.peek_kind() {
            self.chain_step(&mut steps)?;
            let kind = self.bump().kind;
            // Never nullable here: `?` after the type starts a ternary.
            let ty = self.parse_type_expression(false)?;
            let start = lhs.span;
            lhs = match kind {
                TokenKind::KwAs => self.spanned(
                    start,
                    ExprKind::As {
                        value: Box::new(lhs),
                        ty,
                    },
                ),
                TokenKind::KwIs => self.spanned(
                    start,
                    ExprKind::Is {
                        value: Box::new(lhs),
                        ty,
                    },
                ),
                _ => self.spanned(
                    start,
                    ExprKind::InstanceOf {
                        value: Box::new(lhs),
                        ty,
                    },
                ),
            };
        }
        Ok(lhs)
    }

    pub(crate) fn parse_shift(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_additive()?;
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let op = match self.peek_kind() {
                TokenKind::Shl => BinOp::Shl,
                TokenKind::Shr => BinOp::Shr,
                TokenKind::ShrU => BinOp::ShrU,
                _ => break,
            };
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_additive()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_additive(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_multiplicative()?;
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let op = match self.peek_kind() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_multiplicative()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }

    pub(crate) fn parse_multiplicative(&mut self) -> PResult<Expr> {
        let mut lhs = self.parse_unary()?;
        let mut steps = 0u32;
        loop {
            self.chain_step(&mut steps)?;
            let op = match self.peek_kind() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.bump();
            let start = lhs.span;
            let rhs = self.parse_unary()?;
            lhs = self.spanned(
                start,
                ExprKind::Binary {
                    op,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
            );
        }
        Ok(lhs)
    }
}
