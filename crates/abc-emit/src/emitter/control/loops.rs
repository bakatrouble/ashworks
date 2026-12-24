//! `while`/`do-while`/`for` loops with the reference `LoopBegin`
//! jump/label/test shapes.

use super::super::Result;
use super::super::frame::{Frame, Label};
use crate::emitter::cond::{Polarity, classify};
use ash_abc_core::op::{OP_IFTRUE, OP_PUSHTRUE};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Emit a loop test: fused comparison branching back to `l_body`
    /// (`LoopEnd`), a bare `true` for a missing test, else the value with
    /// `iftrue` back to `l_body`.
    fn gen_loop_test(
        &mut self,
        fr: &mut Frame,
        cond: Option<&A::Expr>,
        l_body: Label,
    ) -> Result<()> {
        match cond {
            None => {
                fr.op0(OP_PUSHTRUE, 1);
                fr.br(OP_IFTRUE, l_body);
            }
            Some(c) => {
                if let Some(cmp) = classify(c, Polarity::Positive) {
                    self.gen_fused_branch(fr, &cmp, l_body)?;
                } else {
                    self.gen_test_value(fr, c)?;
                    fr.br(OP_IFTRUE, l_body);
                }
            }
        }
        Ok(())
    }
    /// `while` loop (`LoopBegin` jump over the body first, test last).
    pub(super) fn gen_while(
        &mut self,
        fr: &mut Frame,
        cond: &A::Expr,
        body: &A::Stmt,
    ) -> Result<()> {
        let l_body = fr.asm.label();
        let l_cond = fr.asm.label();
        let l_end = fr.asm.label();
        fr.jump(l_cond);
        fr.asm.bind_emit(l_body);
        fr.break_stack
            .push((l_end, fr.finally_stack.len(), fr.catch_depth, fr.with_depth));
        fr.continue_stack.push((
            l_cond,
            fr.finally_stack.len(),
            fr.catch_depth,
            fr.with_depth,
        ));
        self.gen_stmt(fr, body)?;
        fr.break_stack.pop();
        fr.continue_stack.pop();
        fr.asm.bind(l_cond);
        self.gen_loop_test(fr, Some(cond), l_body)?;
        fr.asm.bind(l_end);
        Ok(())
    }
    /// `do`/`while` loop (`LoopBegin` jump over the 1-byte body label
    /// first, body, test last branching back to the body label;
    /// `continue` targets the test). Mirrors `DoStatementNode`: the
    /// initial jump lands *after* the `0x09` label (`jump 1`), while
    /// the loop-back test branches land *on* it — so the jump targets
    /// a post-label alias and the test targets the label itself.
    pub(super) fn gen_do_while(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        cond: &A::Expr,
    ) -> Result<()> {
        let l_body = fr.asm.label();
        let l_after = fr.asm.label();
        let l_test = fr.asm.label();
        let l_end = fr.asm.label();
        fr.jump(l_after);
        fr.asm.bind_emit(l_body);
        fr.asm.bind(l_after);
        fr.break_stack
            .push((l_end, fr.finally_stack.len(), fr.catch_depth, fr.with_depth));
        fr.continue_stack.push((
            l_test,
            fr.finally_stack.len(),
            fr.catch_depth,
            fr.with_depth,
        ));
        self.gen_stmt(fr, body)?;
        fr.break_stack.pop();
        fr.continue_stack.pop();
        fr.asm.bind(l_test);
        self.gen_loop_test(fr, Some(cond), l_body)?;
        fr.asm.bind(l_end);
        Ok(())
    }
    /// `for` loop (`LoopBegin` jump over the body, step, then the test).
    pub(super) fn gen_for(
        &mut self,
        fr: &mut Frame,
        init: Option<&A::ForInit>,
        cond: Option<&A::Expr>,
        step: Option<&A::Expr>,
        body: &A::Stmt,
    ) -> Result<()> {
        match init {
            Some(A::ForInit::Var(v)) => {
                self.gen_stmt(fr, &A::Stmt::new(A::StmtKind::Var(v.clone())))?;
            }
            Some(A::ForInit::Expr(e)) => self.gen_expr_stmt(fr, e)?,
            None => {}
        }
        let l_body = fr.asm.label();
        let l_step = fr.asm.label();
        let l_cond = fr.asm.label();
        let l_end = fr.asm.label();
        fr.jump(l_cond);
        fr.asm.bind_emit(l_body);
        fr.break_stack
            .push((l_end, fr.finally_stack.len(), fr.catch_depth, fr.with_depth));
        fr.continue_stack.push((
            l_step,
            fr.finally_stack.len(),
            fr.catch_depth,
            fr.with_depth,
        ));
        self.gen_stmt(fr, body)?;
        fr.break_stack.pop();
        fr.continue_stack.pop();
        fr.asm.bind(l_step);
        if let Some(s) = step {
            self.gen_expr_stmt(fr, s)?;
        }
        fr.asm.bind(l_cond);
        self.gen_loop_test(fr, cond, l_body)?;
        fr.asm.bind(l_end);
        Ok(())
    }
}
