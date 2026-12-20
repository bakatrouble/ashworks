//! `try` / `catch` / `finally` in the reference shape (`ASC`
//! `CodeGenerator.evaluate(TryStatementNode)`, verified against
//! `-optimize=false` probe SWFs):
//!
//! - Each catch handler re-enters the method scope (`getlocal0; pushscope;
//!   getlocal<activation>; pushscope`), opens a catch scope object
//!   (`newcatch i`) and stores the exception into its slot 1
//!   (`dup; pushscope; swap; setslot 1`), runs the body with the catch
//!   scope live, then `popscope` + `kill` of the scope temp.
//! - With a `finally`, an outer exception block wraps the inner one: after
//!   the user handlers, normal completion pushes marker `255` and the
//!   synthetic default catch (`catch { throw; }`) saves the exception,
//!   calls the finally (marker `0` + jump), and the finally body runs
//!   once, followed by the `lookupswitch` dispatch (case 0 rethrows).
//! - `try`/`finally` with no catch gets a synthetic catch-all clause
//!   (`throw;`) forced into the catch list by the reference parser.
//! - Without a `finally` there is no catch-all machinery at all: plain
//!   typed handlers and a jump over them on normal completion.
//!
//! Exception-table indices (`newcatch i`) count from the entries already
//! pushed by nested statements (`base`).

use super::super::frame::{FinallyCtx, Frame};
use super::super::{PendingExc, Result};
use abc_core::op::{
    OP_COERCE_A, OP_DUP, OP_KILL, OP_LOOKUPSWITCH, OP_NEWCATCH, OP_POP, OP_POPSCOPE, OP_PUSHBYTE,
    OP_PUSHSCOPE, OP_SETSLOT, OP_SWAP, OP_THROW,
};
use asc_parser::ast as A;

/// Marker pushed by normal completion.
const MARKER_NORMAL: u8 = 255;

/// Stack depth at a handler entry: the try body's end depth plus the
/// exception the handler receives (`stack(1); // ex received on stack:`,
/// `ActionBlockEmitter.java:4178` in `Catch`, relative to the tracked
/// depth at the jump over the preceding clause).
fn handler_entry(fr: &mut Frame, entry_depth: i32) {
    fr.cur_depth = entry_depth;
}

/// `pushscope`, counted toward `max_scope` (the reference keeps the scope
/// depth running along the code, handlers included).
fn scope_push(fr: &mut Frame) {
    fr.op0(OP_PUSHSCOPE, -1);
    fr.push_scope_extra(1);
}

/// `popscope`, mirrored in the scope estimate.
fn scope_pop(fr: &mut Frame) {
    fr.op0(OP_POPSCOPE, 0);
    fr.pop_scope_extra(1);
}

/// Handler prologue shared by catch clauses and the default catch: the
/// exception is on the stack; leaves the catch object on the stack with
/// a copy saved in `temp`.
fn open_catch_scope(fr: &mut Frame, activation: Option<u32>, index: u32, temp: u32) {
    if fr.has_prologue {
        fr.getlocal(0);
        scope_push(fr);
    }
    if let Some(act) = activation {
        fr.getlocal(act);
        scope_push(fr);
    }
    fr.op1(OP_NEWCATCH, index, 1);
    fr.op0(OP_DUP, 1);
    fr.setlocal(temp);
}

fn push_marker(fr: &mut Frame, marker: u8) {
    fr.dbg_before_op(OP_PUSHBYTE);
    fr.asm.u8(OP_PUSHBYTE);
    fr.asm.u8(marker);
    fr.sd(1);
}

fn exc_index(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

enum ClauseBody<'a> {
    Stmt(&'a A::Stmt),
    /// Synthetic `throw;` (bare rethrow of the on-stack exception).
    Throw,
}

impl super::super::Emitter<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "single-loop try emission keeps handler/default/finally shapes in one place"
    )]
    pub(super) fn gen_try(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
        finally: Option<&A::Stmt>,
    ) -> Result<()> {
        let has_finally = finally.is_some();
        let synthetic = has_finally && catches.is_empty();
        let l_try = fr.asm.label();
        let l_try_end = fr.asm.label();
        let activation = fr.activation;
        // Abrupt exits in the body/handlers spill through this
        // finally: its body label must exist before they emit their
        // jumps to it (bound later, at the finally body itself).
        let l_finally_body = has_finally.then(|| fr.asm.label());
        if let Some(body_label) = l_finally_body {
            fr.finally_stack.push(FinallyCtx {
                body_label,
                cases: Vec::new(),
                in_finally: false,
            });
        }

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        // The reference tracker restores the try body's end depth at
        // the join (a nested `finally`'s phantom survives an outer
        // catch-only), and the `finally` shape leaves one extra slot
        // (the marker the `lookupswitch` pop never accounts for) per
        // `finally`, accumulating across nested/sibling `finally`s.
        let body_end_depth = fr.cur_depth;
        fr.asm.bind(l_try_end);

        // The first catch clause's line flushes before the jump over
        // the handlers (reference `setPosition` at the catch node).
        if let Some(catch) = catches.first() {
            self.dbg_set_line(fr, catch.param.span.line);
            self.dbg_flush(fr);
        }
        let base = exc_index(fr.exceptions.len());
        let mut entries: Vec<PendingExc> = Vec::new();
        let l_after = fr.asm.label();
        let clauses: Vec<(Option<&A::Param>, ClauseBody<'_>)> = if synthetic {
            vec![(None, ClauseBody::Throw)]
        } else {
            catches
                .iter()
                .map(|c| (Some(&c.param), ClauseBody::Stmt(&c.body)))
                .collect()
        };
        let clause_count = clauses.len();
        for (i, (param, body_kind)) in clauses.into_iter().enumerate() {
            let hl = fr.asm.label();
            fr.jump(l_after);
            fr.asm.bind(hl);
            handler_entry(fr, body_end_depth + 1);
            let temp = fr.tmp();
            open_catch_scope(fr, activation, base + exc_index(i), temp);
            if let Some(p) = param {
                fr.op0(OP_DUP, 1);
                scope_push(fr);
                fr.op0(OP_SWAP, 0);
                fr.op1(OP_SETSLOT, 1, -2);
                fr.catch_params.push(p.name);
            } else {
                scope_push(fr);
            }
            // Catch-parameter typeref (FLEX-342): the reference
            // evaluates the catch parameter like any parameter and
            // records its typeref on the slot (`FlowAnalyzer.java`
            // `CatchClauseNode.evaluate` `:2088` ->
            // `ParameterNode.evaluate` `:4176` `slot.setTypeRef`),
            // so typed catch receivers resolve statically. Seed it
            // into `local_types` for the handler body (an untyped
            // catch still shadows a same-name local's type); the
            // saved entry is restored afterwards.
            let saved_catch_ty = param.map(|p| {
                let saved = fr.local_types.remove(&p.name);
                if let Some(ty) = &p.ty
                    && !ty.is_star()
                {
                    fr.local_types.insert(p.name, ty.clone());
                }
                (p.name, saved)
            });
            match body_kind {
                ClauseBody::Stmt(stmt) => {
                    // Abrupt exits out of the handler tear this scope
                    // down first (see `gen_return`/`gen_break`).
                    fr.catch_temps.push(temp);
                    fr.catch_depth += 1;
                    let r = self.gen_stmt(fr, stmt);
                    fr.catch_depth -= 1;
                    fr.catch_temps.pop();
                    if let Some((name, saved)) = saved_catch_ty {
                        match saved {
                            Some(ty) => {
                                fr.local_types.insert(name, ty);
                            }
                            None => {
                                fr.local_types.remove(&name);
                            }
                        }
                    }
                    r?;
                }
                ClauseBody::Throw => {
                    fr.op0(OP_THROW, -1);
                }
            }
            if param.is_some() {
                fr.catch_params.pop();
            }
            scope_pop(fr);
            fr.op1(OP_KILL, temp, 0);
            fr.free_tmp(temp);
            let (type_idx, var_idx) = match param {
                Some(p) => {
                    let t = p.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
                    let v = self.qname_public(&p.name);
                    (t, v)
                }
                None => (0, 0),
            };
            entries.push(PendingExc {
                from: l_try,
                to: l_try_end,
                target: hl,
                type_idx,
                var_idx,
            });
        }
        fr.asm.bind(l_after);
        fr.cur_depth = body_end_depth;
        fr.exceptions.extend(entries);

        let Some(fin) = finally else {
            return Ok(());
        };
        // Normal completion marker, then the default catch (rethrow
        // through the finally) and the finally body once.
        push_marker(fr, MARKER_NORMAL);
        let l_default_end = fr.asm.label();
        fr.asm.bind(l_default_end);
        let l_finally_body = l_finally_body.unwrap_or_else(|| fr.asm.label());
        let l_rethrow = fr.asm.label();
        fr.jump(l_finally_body);
        let hl_default = fr.asm.label();
        fr.asm.bind(hl_default);
        handler_entry(fr, fr.cur_depth + 1);
        let scope_temp = fr.tmp();
        open_catch_scope(fr, activation, base + exc_index(clause_count), scope_temp);
        scope_push(fr);
        // Synthetic `throw;` with a finally present: pop the catch
        // scope, save the exception, call the finally (marker 0), then
        // reload and throw after it.
        scope_pop(fr);
        fr.op1(OP_KILL, scope_temp, 0);
        fr.op0(OP_COERCE_A, 0);
        let saved = fr.tmp();
        fr.setlocal(saved);
        // The rethrow marker follows every abrupt-exit marker the
        // body and handlers allocated (reference dispatch order).
        let rethrow_marker = fr.finally_stack.last().map_or(0, |c| c.cases.len());
        push_marker(fr, u8::try_from(rethrow_marker).unwrap_or(u8::MAX));
        fr.jump(l_finally_body);
        fr.asm.bind_emit(l_rethrow);
        fr.op0(OP_POP, 0);
        let l_case = fr.asm.label();
        fr.asm.bind_emit(l_case);
        if let Some(ctx) = fr.finally_stack.last_mut() {
            ctx.cases.push(l_case);
        }
        fr.getlocal(saved);
        fr.op1(OP_KILL, saved, 0);
        fr.free_tmp(saved);
        fr.op0(OP_THROW, -1);
        push_marker(fr, MARKER_NORMAL);
        scope_pop(fr);
        fr.op1(OP_KILL, scope_temp, 0);
        fr.free_tmp(scope_temp);

        fr.asm.bind(l_finally_body);
        // The finally body runs with the marker plus one more tracked
        // slot (the reference counts its body two deep at entry); the
        // `lookupswitch` pop below leaves the +1 phantom behind.
        fr.cur_depth = body_end_depth + 2;
        // Abrupt exits inside the finally body itself dispatch
        // through this same context (their jump lands on their own
        // stub, right after the jump — see `gen_finally_chain`).
        if let Some(ctx) = fr.finally_stack.last_mut() {
            ctx.in_finally = true;
        }
        let r = self.gen_stmt(fr, fin);
        if let Some(ctx) = fr.finally_stack.last_mut() {
            ctx.in_finally = false;
        }
        r?;
        let l_end = fr.asm.label();
        let cases: Vec<_> = fr
            .finally_stack
            .last()
            .map_or_else(Vec::new, |c| c.cases.clone());
        fr.dbg_before_op(OP_LOOKUPSWITCH);
        fr.asm.lookupswitch(l_end, &cases);
        fr.sd(-1);
        fr.asm.bind(l_end);
        fr.finally_stack.pop();
        fr.exceptions.push(PendingExc {
            from: l_try,
            to: l_default_end,
            target: hl_default,
            type_idx: 0,
            var_idx: 0,
        });
        Ok(())
    }

    /// Abrupt-exit dispatch through crossed finallys (reference
    /// `CodeGenerator` finally handling, probe-verified): for each
    /// crossed context from innermost out, allocate the next marker,
    /// push it, jump to the finally body (or, when the exit sits in
    /// that finally's own body, to the stub right after the jump),
    /// then `label; pop; label` — the second label is the
    /// `lookupswitch` case the dispatch lands on, where the caller
    /// emits the resume (value reload/`returnvalue`, or the final
    /// jump for `break`/`continue`). The caller resumes after this
    /// returns; nested crossings chain segment by segment.
    pub(in crate::emitter) fn gen_finally_chain(fr: &mut Frame, from_depth: usize) {
        for depth in (from_depth..fr.finally_stack.len()).rev() {
            let (marker, body_label, in_finally) = {
                let ctx = &fr.finally_stack[depth];
                (
                    u8::try_from(ctx.cases.len()).unwrap_or(u8::MAX),
                    ctx.body_label,
                    ctx.in_finally,
                )
            };
            push_marker(fr, marker);
            let stub_a = fr.asm.label();
            if in_finally {
                fr.jump(stub_a);
            } else {
                fr.jump(body_label);
            }
            fr.asm.bind_emit(stub_a);
            fr.op0(OP_POP, -1);
            let stub_b = fr.asm.label();
            fr.asm.bind_emit(stub_b);
            fr.finally_stack[depth].cases.push(stub_b);
        }
    }
}
