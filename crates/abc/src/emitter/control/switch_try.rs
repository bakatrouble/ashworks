//! `for-in`/`for-each`, `switch` (chained `strictequals`) and
//! `try`/`catch`/`finally` codegen.

use super::super::frame::{Frame, Label};
use super::super::{PendingExc, Result};
use crate::op::{
    OP_COERCE, OP_COERCE_A, OP_HASNEXT2, OP_IFFALSE, OP_IFSTRICTNE, OP_IFTRUE, OP_KILL,
    OP_NEXTNAME, OP_NEXTVALUE, OP_POP, OP_PUSHBYTE, OP_PUSHFALSE, OP_PUSHSHORT, OP_PUSHUNDEFINED,
    OP_THROW,
};
use asc_frontend::ast as A;

impl super::super::Emitter<'_> {
    /// `for-in` / `for-each` loop, mirroring the reference `forInStatement`
    /// lowering: the `var` binding is a hoisted function slot (its default
    /// already ran at method entry, it is only assigned here); temps are
    /// index first, object second; init is `idx = 0` then
    /// `obj = coerce_a(target)`; the loop is `LoopBegin` shaped (jump to
    /// the `hasnext2` test, body label with the real `0x09`, the
    /// `nextvalue`/`nextname` store first, user body, test last branching
    /// back, `kill`s after).
    pub(super) fn gen_for_in(
        &mut self,
        fr: &mut Frame,
        each: bool,
        binding: &A::ForInBinding,
        target: &A::Expr,
        body: &A::Stmt,
    ) -> Result<()> {
        // Binding slots (hoisted defaults already emitted): declare here
        // reuses the hoisted registers in source order.
        if let A::ForInBinding::Var(v) = binding {
            for b in &v.bindings {
                let _ = fr.declare(&b.name);
                if let Some(ty) = &b.ty {
                    if !ty.is_star() {
                        fr.local_types.insert(b.name.clone(), ty.clone());
                    }
                }
            }
        }
        // Temps: index first, object second (reference slot order).
        let idx = fr.tmp();
        let obj = fr.tmp();
        fr.asm.u8(OP_PUSHBYTE);
        fr.asm.u8(0);
        fr.sd(1);
        fr.setlocal(idx);
        self.gen_value(fr, target)?;
        fr.op0(OP_COERCE_A, 0);
        fr.setlocal(obj);

        let l_body = fr.asm.label();
        let l_test = fr.asm.label();
        let l_end = fr.asm.label();
        fr.jump(l_test);
        fr.asm.bind_emit(l_body);
        // Iteration store first (`incr` in the reference desugar).
        fr.getlocal(obj);
        fr.getlocal(idx);
        fr.op0(if each { OP_NEXTVALUE } else { OP_NEXTNAME }, -1);
        match binding {
            A::ForInBinding::Var(v) => {
                let mut first = true;
                for b in &v.bindings {
                    let r = fr.declare(&b.name);
                    if first {
                        if let Some(ty) = &b.ty {
                            self.convert_to_type(fr, ty);
                        }
                        fr.setlocal(r);
                        first = false;
                    } else {
                        // Extra bindings (`var a, b in o`) stay undefined.
                        fr.op0(OP_POP, -1);
                        fr.op0(OP_PUSHUNDEFINED, 1);
                        fr.setlocal(r);
                    }
                }
                if first {
                    fr.op0(OP_POP, -1);
                }
            }
            A::ForInBinding::Expr(e) => self.gen_store_void(fr, e)?,
        }
        fr.break_stack.push(l_end);
        fr.continue_stack.push(l_test);
        self.gen_stmt(fr, body)?;
        fr.break_stack.pop();
        fr.continue_stack.pop();
        fr.asm.bind(l_test);
        fr.op2(OP_HASNEXT2, obj, idx, 1);
        fr.br(OP_IFTRUE, l_body);
        fr.asm.bind(l_end);
        // Temps die after the loop (reference `kill obj` then `kill idx`).
        fr.asm.u8(OP_KILL);
        fr.asm.u30(obj);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(idx);
        Ok(())
    }

    /// `switch`, mirroring the reference `SwitchStatementNode` lowering
    /// (`CodeGenerator.evaluate`): a leading jump past the bodies
    /// (`SwitchBegin`), the case bodies in source order each behind a
    /// `label`, an implicit `default` label and a last-chance `break` when
    /// no default exists, then the dispatch chain. The chain stores the
    /// governing value in a temp, tests each case as
    /// `caseExpr; getlocal tmp; ifstrictne next; pushshort i; jump end`
    /// (the default tests `pushfalse; iffalse`), pushes the default index,
    /// kills the temp and dispatches with one `lookupswitch` whose
    /// displacements are relative to the opcode. Breaks land after it.
    pub(super) fn gen_switch(
        &mut self,
        fr: &mut Frame,
        scrutinee: &A::Expr,
        cases: &[A::Case],
    ) -> Result<()> {
        let l_dispatch = fr.asm.label();
        let l_end = fr.asm.label();
        let l_chain_end = fr.asm.label();

        // An implicit default (no `default:` written) is the final test.
        let explicit_default = cases.iter().position(|c| c.value.is_none());
        let implicit = explicit_default.is_none();
        let default_at = explicit_default.unwrap_or(cases.len());
        let total = cases.len() + usize::from(implicit);

        // SwitchBegin: jump past the bodies to the dispatch chain.
        fr.jump(l_dispatch);

        // Case bodies in source order. Consecutive labels (`case a: case b:`)
        // share one `label` op.
        let mut case_labels: Vec<Label> = Vec::with_capacity(total);
        fr.break_stack.push(l_end);
        for case in cases {
            let l = fr.asm.label();
            case_labels.push(l);
            fr.asm.bind_emit(l);
            self.gen_stmts(fr, &case.body)?;
        }
        if implicit {
            let l = fr.asm.label();
            case_labels.push(l);
            fr.asm.bind_emit(l);
        }
        // Last-chance break (the reference emits it even after a `break`).
        fr.jump(l_end);
        fr.break_stack.pop();

        // Dispatch chain (`PatchSwitchBegin` target): the index test per case,
        // in source order, leaves the matching case index on the stack.
        fr.asm.bind(l_dispatch);
        self.gen_value(fr, scrutinee)?;
        let tmp = fr.tmp();
        fr.setlocal(tmp);
        // Every case test starts from the same stack depth: its `jump` to
        // the chain end leaves the index behind, but the next test does not.
        let base_depth = fr.cur_depth;
        for i in 0..total {
            let next = fr.asm.label();
            if let Some(v) = cases.get(i).and_then(|c| c.value.as_ref()) {
                self.gen_value(fr, v)?;
                fr.getlocal(tmp);
                fr.asm.branch(OP_IFSTRICTNE, next);
                fr.sd(-2);
            } else {
                fr.op0(OP_PUSHFALSE, 1);
                fr.br(OP_IFFALSE, next);
            }
            fr.op1(OP_PUSHSHORT, i as u32, 1);
            fr.jump(l_chain_end);
            fr.cur_depth = base_depth;
            fr.asm.bind(next);
        }
        fr.op1(OP_PUSHSHORT, default_at as u32, 1);
        fr.asm.bind(l_chain_end);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(tmp);
        fr.free_tmp(tmp);

        // SwitchTable: the index selects a case body; no match goes to default.
        fr.asm.lookupswitch(case_labels[default_at], &case_labels);
        fr.sd(-1);
        fr.asm.bind(l_end);
        Ok(())
    }

    pub(super) fn gen_try(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
        finally: Option<&A::Stmt>,
    ) -> Result<()> {
        let l_try = fr.asm.label();
        let l_try_end = fr.asm.label();
        let l_end = fr.asm.label();
        let mut handler_labels: Vec<Label> = Vec::new();
        for _ in catches {
            handler_labels.push(fr.asm.label());
        }
        let has_finally = finally.is_some();
        let l_finally_handler = if has_finally {
            Some(fr.asm.label())
        } else {
            None
        };
        let l_finally_run = if has_finally { fr.asm.label() } else { l_end };

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        fr.asm.bind(l_try_end);
        fr.jump(l_finally_run);

        // Catch handlers: the VM pushes the exception; store to the param.
        for (catch, hl) in catches.iter().zip(handler_labels.iter()) {
            fr.asm.bind(*hl);
            // The handler starts with exactly the exception on the stack.
            fr.cur_depth = 1;
            let r = fr.declare(&catch.param.name);
            fr.setlocal(r);
            if let Some(t) = &catch.param.ty {
                let mn = self.type_to_mn(t);
                if mn != 0 {
                    fr.getlocal(r);
                    fr.op1(OP_COERCE, mn, 0);
                    fr.setlocal(r);
                }
            }
            self.gen_stmt(fr, &catch.body)?;
            // Normal fallthrough runs `finally` (or ends).
            fr.jump(l_finally_run);
            let ty = catch.param.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
            let var_mn = self.qname_public(&catch.param.name);
            fr.exceptions.push(PendingExc {
                from: l_try,
                to: l_try_end,
                target: *hl,
                type_idx: ty,
                var_idx: var_mn,
            });
        }

        if let Some(hf) = l_finally_handler {
            // Catch-all: run `finally`, then rethrow the saved exception.
            fr.asm.bind(hf);
            fr.cur_depth = 1;
            let tmp = fr.tmp();
            fr.setlocal(tmp);
            if let Some(f) = finally {
                self.gen_stmt(fr, f)?;
            }
            fr.getlocal(tmp);
            fr.op0(OP_THROW, -1);
            fr.exceptions.push(PendingExc {
                from: l_try,
                to: l_try_end,
                target: hf,
                type_idx: 0,
                var_idx: 0,
            });
            fr.asm.bind(l_finally_run);
            if let Some(f) = finally {
                self.gen_stmt(fr, f)?;
            }
        }
        fr.asm.bind(l_end);
        Ok(())
    }
}
