//! Jump/scope statements: `return`/`break`/`continue`/`throw`,
//! labels, explicit `super()` calls, `with` and
//! `default xml namespace`.

use super::super::frame::Frame;
use super::super::{EmitError, Result};
use ash_abc_core::op::{
    OP_COERCE_A, OP_CONSTRUCTSUPER, OP_DUP, OP_DXNSLATE, OP_KILL, OP_POPSCOPE, OP_PUSHWITH,
    OP_RETURNVALUE, OP_RETURNVOID, OP_THROW,
};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Jump/scope statements: returns, breaks, throws, labels, `super()`
    /// calls, `with` scopes and `default xml namespace`.
    pub(super) fn gen_jump_stmt(&mut self, fr: &mut Frame, stmt: &A::Stmt) -> Result<()> {
        match &stmt.kind {
            A::StmtKind::Return { expr: v, .. } => self.gen_return(fr, v.as_ref()),
            A::StmtKind::Break { label, span } => Self::gen_break(fr, label.as_deref(), *span),
            A::StmtKind::Continue { label, span } => {
                Self::gen_continue(fr, label.as_deref(), *span)
            }
            A::StmtKind::Throw(e) => self.gen_throw(fr, e),
            A::StmtKind::Labeled { label, body } => self.gen_labeled(fr, label, body),
            A::StmtKind::SuperCall { args, .. } => self.gen_supercall(fr, args),
            A::StmtKind::With { target, body } => self.gen_with(fr, target, body),
            A::StmtKind::DefaultXmlNamespace(e) => self.gen_default_xml_ns(fr, e),
            _ => Err(EmitError::NotJumpStatement),
        }
    }

    /// Whether `e` is a conditional under single-element
    /// parenthesizations (the shapes the reference checker sees
    /// through when pushing a coercion into the branches).
    fn is_conditional_top(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Conditional { .. } => true,
            A::ExprKind::Paren(items) if items.len() == 1 => Self::is_conditional_top(&items[0]),
            _ => false,
        }
    }

    /// `return` (value or void). Inside a `try/finally` (or its
    /// handlers) the reference spills the value to a temp and
    /// dispatches through every crossed finally before returning
    /// (probe-verified shapes in `control::try_stmt`); exits from a
    /// catch handler pop its scope and kill its temp first.
    fn gen_return(&mut self, fr: &mut Frame, v: Option<&A::Expr>) -> Result<()> {
        if fr.finally_stack.is_empty() {
            match v {
                Some(e) => {
                    // Java `ReturnStatementNode.evaluate` coerces the
                    // return expression to the declared return type
                    // (`ConstantEvaluator.java:2562`); for a conditional
                    // that coercion is pushed into each branch
                    // (`Context.java:682-700`), so a top-level ternary
                    // takes the return type as its expected type.
                    let expected = match &fr.return_ty {
                        Some(t) if !t.is_star() && !t.is_void() && Self::is_conditional_top(e) => {
                            Some(t.clone())
                        }
                        _ => None,
                    };
                    match expected {
                        Some(ty) => self.gen_value_expected(fr, e, Some(ty))?,
                        None => self.gen_value(fr, e)?,
                    }
                    fr.op0(OP_RETURNVALUE, -1);
                }
                None => fr.op0(OP_RETURNVOID, 0),
            }
            return Ok(());
        }
        if let Some(e) = v {
            self.gen_value(fr, e)?;
            if let Some(t) = fr.catch_temps.last().copied() {
                fr.op0(OP_POPSCOPE, 0);
                fr.pop_scope_extra(1);
                fr.op1(OP_KILL, t, 0);
            }
            fr.op0(OP_COERCE_A, 0);
            let temp = fr.tmp();
            fr.setlocal(temp);
            Self::gen_finally_chain(fr, 0);
            fr.getlocal(temp);
            fr.op1(OP_KILL, temp, 0);
            fr.free_tmp(temp);
            fr.op0(OP_RETURNVALUE, -1);
        } else {
            if let Some(t) = fr.catch_temps.last().copied() {
                fr.op0(OP_POPSCOPE, 0);
                fr.pop_scope_extra(1);
                fr.op1(OP_KILL, t, 0);
            }
            Self::gen_finally_chain(fr, 0);
            fr.op0(OP_RETURNVOID, 0);
        }
        Ok(())
    }

    /// `break` (labeled or innermost loop).
    fn gen_break(fr: &mut Frame, l: Option<&str>, span: ash_asc_parser::lexer::Span) -> Result<()> {
        let (t, depth, catch_depth, with_depth) = match l {
            Some(name) => fr
                .labeled
                .iter()
                .find(|(n, _, _, _, _, _)| n.as_str() == name)
                .map(|(_, b, _, d, cd, wd)| (*b, *d, *cd, *wd))
                .ok_or_else(|| EmitError::BreakUnknownLabel {
                    name: name.to_string(),
                    span,
                })?,
            None => *fr
                .break_stack
                .last()
                .ok_or(EmitError::BreakOutsideLoop { span })?,
        };
        Self::gen_jump_through_finallys(fr, t, depth, catch_depth, with_depth);
        Ok(())
    }

    /// `continue` (labeled or innermost loop).
    fn gen_continue(
        fr: &mut Frame,
        l: Option<&str>,
        span: ash_asc_parser::lexer::Span,
    ) -> Result<()> {
        let (t, depth, catch_depth, with_depth) = match l {
            Some(name) => {
                let (_, _, cdepth, _, _, _) = fr
                    .labeled
                    .iter()
                    .find(|(n, _, _, _, _, _)| n.as_str() == name)
                    .ok_or_else(|| EmitError::ContinueUnknownLabel {
                        name: name.to_string(),
                        span,
                    })?;
                // `continue L` targets the first loop entered after
                // the label (L must label an iteration statement).
                *fr.continue_stack
                    .get(*cdepth)
                    .ok_or_else(|| EmitError::ContinueNonLoopLabel {
                        name: name.to_string(),
                        span,
                    })?
            }
            None => *fr
                .continue_stack
                .last()
                .ok_or(EmitError::ContinueOutsideLoop { span })?,
        };
        Self::gen_jump_through_finallys(fr, t, depth, catch_depth, with_depth);
        Ok(())
    }

    /// `break`/`continue` jump, dispatching through every finally
    /// between the site and the target loop when any is crossed
    /// (reference shape: catch handlers kill their temp around the
    /// scope pop first). Plain jump when nothing is crossed.
    ///
    /// Crossed catch-handler and `with` scopes are torn down first
    /// (reference `CodeGenerator` scope exits: `kill temp; popscope;
    /// kill temp` per crossed scope, innermost out) even when no
    /// finally is crossed: the handler/`with` pushes are live at the
    /// jump, so without the pops the target join sees a deeper scope
    /// stack than its other predecessors (VerifyError #1031).
    fn gen_jump_through_finallys(
        fr: &mut Frame,
        target: super::super::frame::Label,
        finally_depth: usize,
        catch_depth: u32,
        with_depth: u32,
    ) {
        let crossed_catch = fr.catch_depth.saturating_sub(catch_depth);
        for i in 0..crossed_catch {
            let idx = fr.catch_temps.len().saturating_sub(i as usize + 1);
            if let Some(&t) = fr.catch_temps.get(idx) {
                fr.op1(OP_KILL, t, 0);
                fr.op0(OP_POPSCOPE, 0);
                fr.pop_scope_extra(1);
                fr.op1(OP_KILL, t, 0);
            }
        }
        let crossed_with = fr.with_depth.saturating_sub(with_depth);
        for i in 0..crossed_with {
            let idx = fr.with_temps.len().saturating_sub(i as usize + 1);
            if let Some(&t) = fr.with_temps.get(idx) {
                fr.op1(OP_KILL, t, 0);
                fr.op0(OP_POPSCOPE, 0);
                fr.pop_scope_extra(1);
                fr.op1(OP_KILL, t, 0);
            }
        }
        if fr.finally_stack.len() > finally_depth {
            Self::gen_finally_chain(fr, finally_depth);
        }
        fr.jump(target);
    }

    /// `throw`.
    fn gen_throw(&mut self, fr: &mut Frame, e: &A::Expr) -> Result<()> {
        self.gen_value(fr, e)?;
        fr.op0(OP_THROW, -1);
        Ok(())
    }

    /// Labeled statement: bind the end label around the body.
    fn gen_labeled(&mut self, fr: &mut Frame, label: &str, body: &A::Stmt) -> Result<()> {
        let l_end = fr.asm.label();
        fr.labeled.push((
            label.to_string(),
            l_end,
            fr.continue_stack.len(),
            fr.finally_stack.len(),
            fr.catch_depth,
            fr.with_depth,
        ));
        self.gen_stmt(fr, body)?;
        fr.labeled.pop();
        fr.asm.bind(l_end);
        Ok(())
    }

    /// Explicit `super(...)` constructor call.
    fn gen_supercall(&mut self, fr: &mut Frame, args: &[A::Expr]) -> Result<()> {
        fr.getlocal(0);
        for a in args {
            self.gen_value(fr, a)?;
        }
        let n = args.len() as u32;
        fr.op1(OP_CONSTRUCTSUPER, n, -(n as i32) - 1);
        Ok(())
    }

    /// `with` scope: the object is dup'd into a temp register (the
    /// reference saves it for exception-handler restoration), pushed as
    /// a `with` scope, and killed after the body pops the scope.
    fn gen_with(&mut self, fr: &mut Frame, target: &A::Expr, body: &A::Stmt) -> Result<()> {
        self.gen_value(fr, target)?;
        fr.op0(OP_DUP, 1);
        let obj = fr.tmp();
        fr.setlocal(obj);
        fr.op0(OP_PUSHWITH, -1);
        fr.push_scope_extra(1);
        fr.with_depth += 1;
        fr.with_temps.push(obj);
        let r = self.gen_stmt(fr, body);
        fr.with_temps.pop();
        fr.with_depth -= 1;
        r?;
        fr.op0(OP_POPSCOPE, 0);
        fr.pop_scope_extra(1);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(obj);
        fr.free_tmp(obj);
        Ok(())
    }

    /// `default xml namespace`.
    pub(in crate::emitter) fn gen_default_xml_ns(
        &mut self,
        fr: &mut Frame,
        e: &A::Expr,
    ) -> Result<()> {
        self.gen_value(fr, e)?;
        fr.op0(OP_DXNSLATE, -1);
        Ok(())
    }
}
