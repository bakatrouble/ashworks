// SPDX-License-Identifier: LGPL-3.0-or-later
//! Composed raw-text fallbacks for the remaining IR constructs
//! with no AS2 AST node (non-plain member displays, unknown
//! compound operators, empty array slots, compound `var`
//! stores, and the other shapes the token printer rendered
//! as flat text). Each builder reproduces the old token
//! printer's text for its construct over lowered children.
//! Declared-in-expression forms, parenthesized object keys,
//! combined getter/setter functions, strict-mode directives,
//! comma expressions and temp declarations lower
//! structurally and no longer reach this module.

use super::Lower;
use super::flow::ast_expr_source;
use super::{Body, ExprRef, Stmt};
use crate::graph::ir::Dialect;
use crate::graph::ir::lower::indent_lines;
use crate::graph::ir::shape::{Prec, WrapSide};

impl Lower<'_> {
    /// Lowered-source text of an IR expression (no trailing `;`).
    pub(super) fn src(&self, expr: &ExprRef) -> String {
        super::expr_source(self.ctx(), expr)
    }

    /// Source of a lowered child wrapped per `prec`/`side`.
    pub(super) fn wrapped_src(&self, child: &ExprRef, prec: Prec, side: WrapSide) -> String {
        ast_expr_source(&self.wrapped(child, prec, side))
    }

    /// Source of a lowered member/call base.
    pub(super) fn base_src(&self, base: &ExprRef) -> String {
        ast_expr_source(&self.base(base))
    }

    /// Source of a `try_expr` funnel application.
    pub(super) fn try_src(&self, expr: &ExprRef) -> String {
        ast_expr_source(&self.try_expr(expr, "", false))
    }

    /// Braced body text (`{\n indented lines \n}`) for a
    /// statement list, matching the token layout.
    pub(super) fn braced_block_string(&self, stmts: &[Stmt]) -> String {
        let body = Body {
            stmts: stmts.to_vec(),
            dialect: Dialect::As2,
            temp_declarations: std::collections::HashSet::new(),
        };
        let text = super::body_source(self.ctx(), &body);
        let indented = indent_lines(&format!("\n{text}"), 1);
        format!("{{{indented}\n}}")
    }
}
