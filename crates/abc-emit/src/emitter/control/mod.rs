//! Control-flow codegen: dispatch, `if` and loop/branch helpers.
//!
//! Loops (`loops`) and `for-in`/`switch`/`try` (`switch_try`)
//! live in the child modules.

mod loops;
mod switch_try;
mod try_stmt;

use super::frame::Frame;
use super::{Result, err};
use crate::emitter::cond::{Polarity, classify};
use abc_core::op::{OP_CONVERT_B, OP_IFFALSE};
use asc_parser::ast as A;

impl super::Emitter<'_> {
    /// Control-flow statements: loops, `switch` and `try`.
    pub(super) fn gen_control_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) -> Result<()> {
        match &stmt.kind {
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.gen_if(fr, cond, then_branch, else_branch.as_deref()),
            A::StmtKind::While { cond, body } => self.gen_while(fr, cond, body),
            A::StmtKind::DoWhile { body, cond } => self.gen_do_while(fr, body, cond),
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => self.gen_for(fr, init.as_ref(), cond.as_ref(), step.as_ref(), body),
            A::StmtKind::ForIn {
                each,
                binding,
                target,
                body,
            } => self.gen_for_in(fr, *each, binding, target, body),
            A::StmtKind::Switch { scrutinee, cases } => self.gen_switch(fr, scrutinee, cases),
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => self.gen_try(fr, body, catches, finally.as_deref()),
            _ => Err(err("not a control statement")),
        }
    }

    /// Whether a statement cannot fall through to the next instruction
    /// (`return`/`throw`/`break`/`continue`, or a block/if ending in
    /// those). A diverging `then` needs no epilogue jump (the reference
    /// never emits the dead `jump 0`).
    fn stmt_diverges(s: &A::Stmt) -> bool {
        match &s.kind {
            A::StmtKind::Return { .. }
            | A::StmtKind::Throw(_)
            | A::StmtKind::Break { .. }
            | A::StmtKind::Continue { .. } => true,
            A::StmtKind::Block(ss) => ss.last().is_some_and(Self::stmt_diverges),
            A::StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                else_branch.as_ref().is_some_and(|e| Self::stmt_diverges(e))
                    && Self::stmt_diverges(then_branch)
            }
            _ => false,
        }
    }

    /// `if`/`else` branch. A top-level comparison fuses into one
    /// negated conditional branch (`CodeGenerator.If`); anything else
    /// evaluates the value and branches `iffalse`.
    /// A non-fused test value: the reference coerces it with `convertb`
    /// before the branch, except where the expression already yields a
    /// Boolean (`!`, logical and comparison results, `in`/`is`
    /// results, and statically `Boolean`-typed operands).
    pub(in crate::emitter) fn gen_test_value(
        &mut self,
        fr: &mut Frame,
        cond: &A::Expr,
    ) -> Result<()> {
        // Branch-test context: nested logical operands convert to
        // their unified type (see `gen_binary`).
        let saved_test = fr.nested_logical.replace(super::frame::LogicalTy::Root);
        let r = self.gen_value(fr, cond);
        fr.nested_logical = saved_test;
        r?;
        let statically_bool = matches!(
            self.expr_static_type(fr, cond),
            Some(ref t) if t.base == "Boolean" && t.args.is_empty()
        );
        if !yields_boolean(cond) && !statically_bool {
            fr.op0(OP_CONVERT_B, 0);
        }
        Ok(())
    }

    fn gen_if(
        &mut self,
        fr: &mut Frame,
        cond: &A::Expr,
        then_branch: &A::Stmt,
        else_branch: Option<&A::Stmt>,
    ) -> Result<()> {
        let l_else = fr.asm.label();
        let l_end = fr.asm.label();
        if let Some(cmp) = classify(cond, Polarity::Negated) {
            self.gen_fused_branch(fr, &cmp, l_else)?;
        } else {
            self.gen_test_value(fr, cond)?;
            fr.br(OP_IFFALSE, l_else);
        }
        self.gen_stmt(fr, then_branch)?;
        // The reference jumps past the else arm only when there is one
        // (`CodeGenerator.IfStatementNode`), and never from a diverging then.
        if let Some(e) = else_branch {
            if !Self::stmt_diverges(then_branch) {
                fr.jump(l_end);
            }
            fr.asm.bind(l_else);
            self.gen_stmt(fr, e)?;
        } else {
            fr.asm.bind(l_else);
        }
        fr.asm.bind(l_end);
        Ok(())
    }
}

/// Whether a value-position expression already yields a Boolean (so a
/// test on it needs no `convertb`): `!x`, `&&`/`||` and comparisons.
fn yields_boolean(e: &A::Expr) -> bool {
    match &e.kind {
        A::ExprKind::Paren(items) if items.len() == 1 => yields_boolean(&items[0]),
        A::ExprKind::Unary {
            op: A::UnOp::Not, ..
        } => true,
        A::ExprKind::Binary { op, .. } => matches!(
            op,
            A::BinOp::And
                | A::BinOp::Or
                | A::BinOp::Lt
                | A::BinOp::LtEq
                | A::BinOp::Gt
                | A::BinOp::GtEq
                | A::BinOp::EqEq
                | A::BinOp::BangEq
                | A::BinOp::EqEqEq
                | A::BinOp::BangEqEq
        ),
        _ => false,
    }
}
