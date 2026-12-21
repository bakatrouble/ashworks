// SPDX-License-Identifier: LGPL-3.0-or-later
//! Lowering of the closed IR to the `ash_ast::as2` AST: the
//! decompiler's `Rc` IR becomes spanless, unnumbered AS2 trees
//! that `ash_print::as2` prints.
//!
//! The converter mirrors the AS2 token printer's decisions
//! (precedence wrapping via `Parenthesis` nodes, Boolean
//! coercion, declared-type shortening) by reusing the
//! `ir::shape` helpers and the shared `ir::tokens` decision
//! functions, exactly as the AS3 lowering (`ir::lower`) does
//! for the asc AST, so AST-printed output matches the
//! token-printed output. Constructs with no AS2 shape fall
//! back to raw text rendered by the existing token printer;
//! later slices replace the fallbacks with structural
//! lowering and the corpus gate counts what remains.
//!
//! All `ash_ast::as2` / `ash_print::as2` imports are
//! confined to this module tree.

mod assign;
mod call;
mod decl;
mod expr;
mod flow;
mod names;
mod ops;
mod stmt;
mod values;

use ash_ast::as2::ast::{self as ast};
use ash_ast::as2::span::{Span, Spanned};
use genco_lang_as3::As3;

use super::names::PrintCtx;
use super::shape::{self, Prec, WrapSide};
use super::tokens::{self, Printer};
use super::{Body, ExprKind, ExprRef, Lit, Stmt, TypeExpr};

/// IR-to-AS2-AST converter over a naming context (the same
/// context the AS2 token printer resolves names against).
pub struct Lower<'a> {
    ctx: &'a PrintCtx,
}

impl<'a> Lower<'a> {
    /// A converter resolving names against `ctx`.
    #[must_use]
    pub fn new(ctx: &'a PrintCtx) -> Self {
        Self { ctx }
    }

    /// The naming context.
    #[must_use]
    pub fn ctx(&self) -> &PrintCtx {
        self.ctx
    }

    /// `(lowered)` grouping node (the token printer's group).
    fn paren(expr: ast::Expr) -> ast::Expr {
        Spanned::new(Span::default(), ast::ExprKind::Parenthesis(Box::new(expr)))
    }

    /// Whether the printer parenthesizes `child` at
    /// `parent_prec` on `side`. Comma expressions never add a
    /// second pair (their raw-text form carries the group).
    #[expect(dead_code, reason = "used by the constructs slice")]
    fn wrap_needed(child: &ExprRef, parent_prec: Prec, side: WrapSide) -> bool {
        shape::wraps(child, parent_prec, side) && !matches!(child.kind, ExprKind::Comma(_))
    }

    /// Wrap `lowered` in `Parenthesis` when the IR child wraps
    /// at `parent_prec` on `side` (the token printer's rule).
    #[expect(dead_code, reason = "used by the constructs slice")]
    fn wrap_lowered(
        child: &ExprRef,
        lowered: ast::Expr,
        parent_prec: Prec,
        side: WrapSide,
    ) -> ast::Expr {
        if Self::wrap_needed(child, parent_prec, side) {
            Self::paren(lowered)
        } else {
            lowered
        }
    }

    /// Lowered child, parenthesized when the printer wraps it.
    #[expect(dead_code, reason = "used by the constructs slice")]
    fn wrapped(&self, child: &ExprRef, parent_prec: Prec, side: WrapSide) -> ast::Expr {
        let lowered = self.expr(child);
        Self::wrap_lowered(child, lowered, parent_prec, side)
    }

    /// Lowered member/call/index base: parenthesized when not
    /// primary (integer literals included, `1.x` is not `(1).x`).
    #[expect(dead_code, reason = "used by the constructs slice")]
    fn base(&self, base: &ExprRef) -> ast::Expr {
        let lowered = self.expr(base);
        if (Self::wrap_needed(base, Prec::Primary, WrapSide::Operand)
            || matches!(base.kind, ExprKind::Lit(Lit::Int(..))))
            && !matches!(base.kind, ExprKind::Comma(_))
        {
            Self::paren(lowered)
        } else {
            lowered
        }
    }

    /// Declared-type text shortened against the context's
    /// fully-qualified names (shared token-printer decision).
    #[expect(dead_code, reason = "used by the constructs slice")]
    fn declared_type_text(&self, ty: &TypeExpr) -> String {
        Printer::<As3>::new(self.ctx).declared_type_text(ty)
    }

    /// Rendered text of an IR expression through the existing
    /// AS2 token printer (raw-text fallback rendering).
    fn expr_text(&self, expr: &ExprRef) -> String {
        tokens::as2_tokens_to_string(&tokens::as2_expr_tokens(self.ctx, expr))
    }

    /// Rendered text of an IR statement through the existing
    /// AS2 token printer (raw-text fallback rendering).
    fn stmt_text(&self, stmt: &Stmt) -> String {
        let body = Body {
            stmts: vec![stmt.clone()],
            dialect: super::Dialect::As2,
            temp_declarations: std::collections::HashSet::new(),
        };
        tokens::as2_tokens_to_string(&tokens::as2_body_tokens(self.ctx, &body))
    }

    /// Raw-text expression holding the token-printer rendering.
    fn raw_expr(&self, expr: &ExprRef) -> ast::Expr {
        ast::Expr::raw_text(self.expr_text(expr))
    }

    /// Raw-text statement holding the token-printer rendering.
    fn raw_stmt(&self, stmt: &Stmt) -> ast::Statement {
        ast::Statement::raw_text(self.stmt_text(stmt))
    }
}

/// Print a lowered document (one trailing newline stripped,
/// matching the token renderer's endpoint shape).
fn print_document_text(document: &ast::Document) -> String {
    let text = ash_print::as2::print_document(document, &ash_print::as2::PrintOptions::default());
    text.strip_suffix('\n').unwrap_or(&text).to_string()
}

/// Print lowered statements as a synthetic script document
/// (transition print path: the statement list is the document).
fn print_stmts(stmts: Vec<ast::Statement>) -> String {
    print_document_text(&ast::Document { statements: stmts })
}

/// Lower an IR expression to a spanless AS2 expression.
#[must_use]
pub fn lower_expr(ctx: &PrintCtx, expr: &ExprRef) -> ast::Expr {
    Lower::new(ctx).expr(expr)
}

/// Lower one IR statement to a spanless AS2 statement.
#[must_use]
pub fn lower_stmt(ctx: &PrintCtx, stmt: &Stmt) -> ast::Statement {
    Lower::new(ctx).stmt(stmt)
}

/// Lower an IR statement list (empty-rendering statements
/// filtered and `goto` bodies spliced, as listed in `stmt`).
#[must_use]
pub fn lower_stmts(ctx: &PrintCtx, stmts: &[Stmt]) -> Vec<ast::Statement> {
    Lower::new(ctx).stmts(stmts)
}

/// Lower a converted body (its temp-declaration marks merged
/// into the context, as the token printer does).
#[must_use]
pub fn lower_body(ctx: &PrintCtx, body: &Body) -> Vec<ast::Statement> {
    let mut merged = ctx.clone();
    merged
        .temp_declarations
        .extend(body.temp_declarations.iter().copied());
    Lower::new(&merged).stmts(&body.stmts)
}

/// AST-printed source of an IR expression (no trailing `;`).
#[must_use]
pub fn expr_source(ctx: &PrintCtx, expr: &ExprRef) -> String {
    let text = print_stmts(vec![Spanned::expr_stmt(lower_expr(ctx, expr))]);
    text.strip_suffix(';').unwrap_or(&text).to_string()
}

/// AST-printed source of one IR statement.
#[must_use]
pub fn stmt_source(ctx: &PrintCtx, stmt: &Stmt) -> String {
    print_stmts(vec![lower_stmt(ctx, stmt)])
}

/// AST-printed source of a converted method body.
#[must_use]
pub fn body_source(ctx: &PrintCtx, body: &Body) -> String {
    print_stmts(lower_body(ctx, body))
}

/// AST-printed source of a converted method body with every
/// line after the first prefixed by `levels` of indent.
#[must_use]
pub fn body_source_indented(ctx: &PrintCtx, body: &Body, levels: usize) -> String {
    crate::ir::lower::indent_lines(&body_source(ctx, body), levels)
}
