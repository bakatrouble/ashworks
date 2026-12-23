// SPDX-License-Identifier: LGPL-3.0-or-later
//! Lowering of the closed IR to the `asc-parser` AST: the
//! decompiler's `Rc` IR (evaluation/structuring state) becomes
//! spanless, unnumbered asc trees that `ash-print` (as3 module) prints.
//!
//! The converter mirrors the token printer's decisions
//! (precedence wrapping via `Paren` nodes, Boolean coercion,
//! coerce display, declared-type shortening) by reusing the
//! `ir::tokens` helpers and `ir::shape`, so AST-printed output
//! matches the token-printed output. Constructs with no asc
//! shape yet fall back to raw text rendered by the existing
//! token printer; later slices replace the fallbacks with
//! structural lowering and the corpus gate counts what remains.

mod assign;
mod assign_decl;
mod call;
mod decl;
mod expr;
mod flow;
pub(crate) mod names;
mod ops;
mod stmt;
mod trait_decl;
mod values;

use ash_ast::as3::ast::{self as ast, TypeRef};

use crate::graph::item_tokens::ItemTokens;

use super::names::PrintCtx;
use super::shape::{self, Prec, WrapSide};

use super::{Body, ExprKind, ExprRef, Lit, Stmt, TypeExpr};

mod supports;

pub use names::type_ref;
pub use supports::supports;

/// IR-to-AST converter over a naming context (the same context
/// the token printer resolves register names against).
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
        ast::Expr::spanless(ast::ExprKind::Paren(vec![expr]))
    }

    /// Whether the printer parenthesizes `child` at
    /// `parent_prec` on `side`. Comma expressions never add a
    /// second pair: their own `Paren` lowering is the group
    /// the token printer's wrap produces around the bare
    /// comma list.
    fn wrap_needed(child: &ExprRef, parent_prec: Prec, side: WrapSide) -> bool {
        shape::wraps(child, parent_prec, side) && !matches!(child.kind, ExprKind::Comma(_))
    }

    /// Wrap `lowered` in `Paren` when the IR child wraps at
    /// `parent_prec` on `side` (the token printer's rule).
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
    fn wrapped(&self, child: &ExprRef, parent_prec: Prec, side: WrapSide) -> ast::Expr {
        let lowered = self.expr(child);
        Self::wrap_lowered(child, lowered, parent_prec, side)
    }

    /// Lowered member/call/index base: parenthesized when not
    /// primary (integer literals included, `1.x` is not `(1).x`).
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
    /// fully-qualified names, as a structured type reference
    /// (raw form when the text does not reparse identically).
    fn declared_type_ref(&self, ty: &TypeExpr) -> TypeRef {
        let text = names::declared_type_name(&self.ctx.fully_qualified_names, ty);
        type_ref(&text)
    }

    /// `:ty` suffix for declared-form fallback texts.
    fn declared_ty_suffix(&self, ty: &TypeExpr) -> String {
        format!(
            ":{}",
            names::declared_type_name(&self.ctx.fully_qualified_names, ty)
        )
    }

    /// Rendered text of a lowered AS3 expression (fallback
    /// payload composition from structural sub-nodes).
    fn render_expr(expr: &ast::Expr) -> String {
        ItemTokens::as3_expr(expr.clone()).render_as3()
    }

    /// Printed type text of an IR expression used in type
    /// position (`as`/`is` operands, apply-type parameters):
    /// structural name chains when possible, token-printer
    /// text rendered through the structured/raw type guard
    /// otherwise.
    fn expr_type_ref(&self, expr: &ExprRef) -> TypeRef {
        if let Some(text) = self.chain_name(expr) {
            return type_ref(&text);
        }
        type_ref(&Self::render_expr(&self.expr(expr)))
    }

    /// Dotted/qualified name-chain text of an IR expression,
    /// when it is a plain name chain.
    fn chain_name(&self, expr: &ExprRef) -> Option<String> {
        match &expr.kind {
            ExprKind::Lit(Lit::Null) => Some("*".to_string()),
            ExprKind::Local { reg, computed, .. } => match computed {
                Some(inner) => self.chain_name(inner),
                None => Some(self.ctx.reg_name(*reg)),
            },
            ExprKind::This { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Slot { display, .. }
            | ExprKind::FunctionRef { display, .. }
            | ExprKind::Exception { display, .. } => Some(display.to_string()),
            ExprKind::NameExpr { text, .. } => Some(text.to_string()),
            ExprKind::Member {
                base,
                display,
                dot: true,
                ..
            } => match base {
                Some(base) => Some(format!("{}.{}", self.chain_name(base)?, display)),
                None => Some(display.to_string()),
            },
            ExprKind::ApplyType { object, params } => {
                let args: Option<Vec<String>> = params.iter().map(|p| self.chain_name(p)).collect();
                Some(format!(
                    "{}.<{}>",
                    self.chain_name(object)?,
                    args?.join(", ")
                ))
            }
            ExprKind::Paren(inner)
            | ExprKind::Coerce { value: inner, .. }
            | ExprKind::Convert { value: inner, .. } => self.chain_name(inner),
            _ => None,
        }
    }

    /// Top-level statement list to a program (see
    /// [`lower_program`]).
    pub(crate) fn program(&self, stmts: &[Stmt]) -> ast::Program {
        let mut packages: Vec<ast::Package> = Vec::new();
        let mut statements: Vec<ast::Stmt> = Vec::new();
        let mut run: Vec<Stmt> = Vec::new();
        for stmt in stmts {
            match stmt {
                Stmt::As3Package { .. } => {
                    statements.extend(self.stmts(&run));
                    run.clear();
                    packages.push(self.as3_package_stmt(stmt));
                }
                Stmt::Package { .. } => {
                    statements.extend(self.stmts(&run));
                    run.clear();
                    packages.push(self.package_stmt(stmt));
                }
                _ => run.push(stmt.clone()),
            }
        }
        statements.extend(self.stmts(&run));
        ast::Program::new(packages, statements)
    }
}

/// Print a lowered program (one trailing newline stripped,
/// matching the token renderer's endpoint shape).
fn render_program(program: &ast::Program) -> String {
    let text = ash_print::as3::print_program(program, &ash_print::as3::PrintOptions::default());
    text.strip_suffix('\n').unwrap_or(&text).to_string()
}

/// Print lowered statements as a synthetic script program
/// (transition print path: the statement list is the program).
fn print_stmts(stmts: Vec<ast::Stmt>) -> String {
    render_program(&ast::Program::new(Vec::new(), stmts))
}

/// Prefix every line after the first with `levels` of indent
/// (the old pre-indented writer shape of
/// indented body text).
#[must_use]
pub fn indent_lines(text: &str, levels: usize) -> String {
    let base = "    ".repeat(levels);
    let mut out = String::with_capacity(text.len());
    for (index, part) in text.split_inclusive('\n').enumerate() {
        if index > 0 && !part.starts_with('\n') {
            out.push_str(&base);
        }
        out.push_str(part);
    }
    out
}

/// Lower an IR expression to a spanless asc expression.
#[must_use]
pub fn lower_expr(ctx: &PrintCtx, expr: &ExprRef) -> ast::Expr {
    Lower::new(ctx).expr(expr)
}

/// Lower one IR statement to a spanless asc statement.
#[must_use]
pub fn lower_stmt(ctx: &PrintCtx, stmt: &Stmt) -> ast::Stmt {
    Lower::new(ctx).stmt(stmt)
}

/// Lower an IR statement list (empty-rendering statements
/// filtered and `goto` bodies spliced, as listed in `stmt`).
#[must_use]
pub fn lower_stmts(ctx: &PrintCtx, stmts: &[Stmt]) -> Vec<ast::Stmt> {
    Lower::new(ctx).stmts(stmts)
}

/// Lower a converted body (its temp-declaration marks merged
/// into the context, as the token printer does).
#[must_use]
pub fn lower_body_to_stmts(ctx: &PrintCtx, body: &Body) -> Vec<ast::Stmt> {
    let mut merged = ctx.clone();
    merged
        .temp_declarations
        .extend(body.temp_declarations.iter().copied());
    Lower::new(&merged).stmts(&body.stmts)
}

/// AST-printed source of an IR expression (no trailing `;`).
#[must_use]
pub fn expr_source(ctx: &PrintCtx, expr: &ExprRef) -> String {
    let text = print_stmts(vec![ast::Stmt::new(ast::StmtKind::Expr(lower_expr(
        ctx, expr,
    )))]);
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
    print_stmts(lower_body_to_stmts(ctx, body))
}

/// AST-printed source of a converted method body with every
/// line after the first prefixed by `levels` of indent.
#[must_use]
pub fn body_source_indented(ctx: &PrintCtx, body: &Body, levels: usize) -> String {
    indent_lines(&body_source(ctx, body), levels)
}

/// Lower a top-level statement list to a program: package
/// groupings become `Package` nodes (in encounter order),
/// everything else script statements. The printer emits
/// packages before script statements.
#[must_use]
pub fn lower_program(ctx: &PrintCtx, stmts: &[Stmt]) -> ast::Program {
    Lower::new(ctx).program(stmts)
}

/// AST-printed source of a top-level statement list.
#[must_use]
pub fn program_source(ctx: &PrintCtx, stmts: &[Stmt]) -> String {
    render_program(&lower_program(ctx, stmts))
}
