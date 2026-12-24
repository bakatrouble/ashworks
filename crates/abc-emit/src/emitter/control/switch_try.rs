//! `for-in`/`for-each`, `switch` (chained `strictequals`) and
//! `try`/`catch`/`finally` codegen.

use super::super::Result;
use super::super::frame::{Frame, Label};
use ash_abc_core::op::{
    OP_COERCE_A, OP_GETSCOPEOBJECT, OP_HASNEXT2, OP_IFFALSE, OP_IFSTRICTNE, OP_IFTRUE, OP_KILL,
    OP_LOOKUPSWITCH, OP_NEXTNAME, OP_NEXTVALUE, OP_POP, OP_PUSHBYTE, OP_PUSHFALSE, OP_PUSHSHORT,
    OP_PUSHUNDEFINED, OP_SETSLOT,
};
use ash_asc_parser::ast as A;

impl super::super::Emitter<'_> {
    /// Iteration store (`nextvalue`/`nextname` result already on the
    /// stack, activation object pushed under it for slot bindings).
    fn gen_for_in_store(&mut self, fr: &mut Frame, binding: &A::ForInBinding) -> Result<()> {
        match binding {
            A::ForInBinding::Var(v) => {
                let mut first = true;
                for b in &v.bindings {
                    if first {
                        // Untyped iteration vars coerce `*` (the
                        // reference stores `coerce_a` after
                        // `nextvalue`/`nextname`), typed ones coerce
                        // to their type.
                        match &b.ty {
                            Some(ty) => self.convert_to_type(fr, ty),
                            None => fr.op0(OP_COERCE_A, 0),
                        }
                        if let Some(slot) = fr.act_slot_map.get(&b.name).copied() {
                            fr.op1(OP_SETSLOT, slot, -2);
                        } else {
                            let r = fr.declare(&b.name);
                            fr.setlocal(r);
                        }
                        first = false;
                    } else {
                        // Extra bindings (`var a, b in o`) stay undefined.
                        fr.op0(OP_POP, -1);
                        if let Some(&slot) = fr.act_slot_map.get(&b.name) {
                            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
                            fr.op0(OP_PUSHUNDEFINED, 1);
                            fr.op1(OP_SETSLOT, slot, -2);
                        } else {
                            let r = fr.declare(&b.name);
                            fr.op0(OP_PUSHUNDEFINED, 1);
                            fr.setlocal(r);
                        }
                    }
                }
                if first {
                    fr.op0(OP_POP, -1);
                }
            }
            A::ForInBinding::Expr(e) => {
                // `for each (domains in …)` into an already-declared
                // local coerces the iterated value: to its type, or
                // `*` when untyped/`*` (star types are not recorded
                // in `local_types`). Activation-slot targets store
                // straight to the slot (scope pushed by the caller).
                // Typed/untyped local conversion (fact-first via
                // `convert_local`); activation-slot
                // targets store straight to the slot (scope pushed
                // by the caller).
                self.convert_local(fr, e);
                if let A::ExprKind::Ident(name) = &e.kind
                    && let Some(&slot) = fr.act_slot_map.get(name)
                {
                    fr.op1(OP_SETSLOT, slot, -2);
                    return Ok(());
                }
                self.gen_store_void(fr, e)?;
            }
        }
        Ok(())
    }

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
        // reuses the hoisted registers in source order (activation-slot
        // bindings were pre-assigned and take no register).
        if let A::ForInBinding::Var(v) = binding {
            for b in &v.bindings {
                if !fr.act_slot_map.contains_key(&b.name) {
                    let _ = fr.declare(&b.name);
                }
                if let Some(ty) = &b.ty
                    && !ty.is_star()
                {
                    fr.local_types.insert(b.name, ty.clone());
                }
            }
        }
        // Temps: index first, object second (reference slot order).
        let idx = fr.tmp();
        let obj = fr.tmp();
        fr.dbg_before_op(OP_PUSHBYTE);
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
        // Iteration store first (`incr` in the reference desugar). Slot
        // bindings push the activation object under the iteration value.
        let first_slot = match binding {
            A::ForInBinding::Var(v) => v
                .bindings
                .first()
                .and_then(|b| fr.act_slot_map.get(&b.name).copied()),
            A::ForInBinding::Expr(e) => match &e.kind {
                A::ExprKind::Ident(name) => fr.act_slot_map.get(name).copied(),
                _ => None,
            },
        };
        if first_slot.is_some() {
            fr.op1(OP_GETSCOPEOBJECT, fr.act_depth, 1);
        }
        fr.getlocal(obj);
        fr.getlocal(idx);
        fr.op0(if each { OP_NEXTVALUE } else { OP_NEXTNAME }, -1);
        self.gen_for_in_store(fr, binding)?;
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
        // Back-edge position: the desugared `HasNextNode` carries the
        // for statement's position (`CodeGenerator.evaluate(HasNextNode)`
        // :4185, `HasNext` flushes at `ActionBlockEmitter.java:6106`).
        let for_line = match binding {
            A::ForInBinding::Var(v) => v.bindings.first().map_or(v.span.line, |b| b.span.line),
            A::ForInBinding::Expr(e) => e.span.line,
        };
        self.dbg_set_line(fr, for_line);
        fr.op2(OP_HASNEXT2, obj, idx, 1);
        fr.br(OP_IFTRUE, l_body);
        fr.asm.bind(l_end);
        // Temps die after the loop (reference `kill obj` then `kill idx`).
        fr.asm.u8(OP_KILL);
        fr.asm.u30(obj);
        fr.asm.u8(OP_KILL);
        fr.asm.u30(idx);
        fr.free_tmp(obj);
        fr.free_tmp(idx);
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
        fr.break_stack
            .push((l_end, fr.finally_stack.len(), fr.catch_depth, fr.with_depth));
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
                fr.dbg_before_op(OP_IFSTRICTNE);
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
        fr.dbg_before_op(OP_LOOKUPSWITCH);
        fr.asm.lookupswitch(case_labels[default_at], &case_labels);
        fr.sd(-1);
        fr.asm.bind(l_end);
        Ok(())
    }
}
