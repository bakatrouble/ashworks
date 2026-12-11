//! `try` / `catch` / `finally` in the reference shape (`ASC`, verified
//! against probe SWFs with `omit-trace-statements`).
//!
//! - Each catch handler re-enters the method scope (`getlocal0; pushscope;
//!   getlocal<activation>; pushscope`), opens a catch scope object
//!   (`newcatch i`) and stores the exception into its slot 1
//!   (`dup; pushscope; swap; setslot 1; popscope`). The catch variable has
//!   no register: the body finds it by name on the scope stack.
//! - `finally` is a catch-all handler. It keeps the exception in a register,
//!   pushes completion marker `0` and jumps to the dispatch. Normal
//!   completion runs the finally body and pushes marker `255`. The dispatch
//!   is a `lookupswitch` on the marker: case 0 runs the finally body again
//!   and rethrows the saved exception, the default falls to the end.

use super::super::frame::Frame;
use super::super::{PendingExc, Result};
use crate::op::{
    OP_COERCE_A, OP_DUP, OP_KILL, OP_NEWCATCH, OP_POP, OP_POPSCOPE, OP_PUSHBYTE, OP_PUSHSCOPE,
    OP_SETSLOT, OP_SWAP, OP_THROW,
};
use asc_frontend::ast as A;

/// Marker pushed by normal completion of the finally body.
const MARKER_NORMAL: u8 = 255;
/// Marker pushed by the catch-all handler (rethrow the saved exception).
const MARKER_RETHROW: u8 = 0;

/// Handler prologue shared by catch clauses and the catch-all: the
/// exception is on the stack; leaves `[exc, catch scope]` with the scope
/// saved in `temp`.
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

/// Stack depth at a handler entry. The reference's `max_stack` for these
/// shapes is one above the exception-plus-scope peak, so the entry counts
/// two slots; the body and the marker reset the estimate explicitly.
fn handler_entry(fr: &mut Frame) {
    fr.cur_depth = 2;
}

fn push_marker(fr: &mut Frame, marker: u8) {
    fr.asm.u8(OP_PUSHBYTE);
    fr.asm.u8(marker);
    fr.sd(1);
}

impl super::super::Emitter<'_> {
    pub(super) fn gen_try(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
        finally: Option<&A::Stmt>,
    ) -> Result<()> {
        // Script-level frames have no activation object: the handler then
        // restores only `this` (unverified against the reference).
        let activation = fr.activation;
        let l_try = fr.asm.label();
        let l_try_end = fr.asm.label();
        let l_end = fr.asm.label();
        let l_normal = fr.asm.label();
        let handlers: Vec<_> = catches.iter().map(|_| fr.asm.label()).collect();
        // Normal exits go to the finally copy when there is a finally, else
        // straight past the handlers.
        let exit = if finally.is_some() { l_normal } else { l_end };

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        fr.asm.bind(l_try_end);
        fr.jump(exit);

        let catch_temp = fr.tmp();
        for (i, (catch, hl)) in catches.iter().zip(&handlers).enumerate() {
            fr.asm.bind(*hl);
            handler_entry(fr);
            open_catch_scope(fr, activation, u32::try_from(i).unwrap_or(0), catch_temp);
            fr.op0(OP_DUP, 1);
            scope_push(fr);
            fr.op0(OP_SWAP, 0);
            fr.op1(OP_SETSLOT, 1, -2);
            scope_pop(fr);
            fr.op1(OP_KILL, catch_temp, 0);
            fr.cur_depth = 0;
            self.gen_stmt(fr, &catch.body)?;
            if i + 1 < catches.len() {
                fr.jump(exit);
            }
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

        let Some(fin) = finally else {
            fr.cur_depth = 0;
            fr.asm.bind(l_normal);
            fr.asm.bind(l_end);
            return Ok(());
        };

        // Normal completion (try body or last catch clause): finally, then
        // the normal marker.
        fr.cur_depth = 0;
        fr.asm.bind(l_normal);
        self.gen_stmt(fr, fin)?;
        push_marker(fr, MARKER_NORMAL);
        let l_catch_all = fr.asm.label();
        let l_catch_all_end = fr.asm.label();
        let l_dispatch = fr.asm.label();
        fr.asm.bind(l_catch_all_end);
        fr.jump(l_dispatch);

        // Catch-all: save the exception, push the rethrow marker.
        fr.asm.bind(l_catch_all);
        handler_entry(fr);
        let saved = fr.tmp();
        open_catch_scope(
            fr,
            activation,
            u32::try_from(catches.len()).unwrap_or(0),
            catch_temp,
        );
        scope_push(fr);
        scope_pop(fr);
        fr.op1(OP_KILL, catch_temp, 0);
        fr.op0(OP_COERCE_A, 0);
        fr.setlocal(saved);
        fr.cur_depth = 0;
        push_marker(fr, MARKER_RETHROW);
        fr.jump(l_dispatch);

        // Rethrow path (dispatch case 0): finally body, then rethrow.
        let l_filler = fr.asm.label();
        let l_rethrow = fr.asm.label();
        fr.cur_depth = 0;
        fr.asm.bind_emit(l_filler);
        fr.op0(OP_POP, 0);
        fr.asm.bind_emit(l_rethrow);
        self.gen_stmt(fr, fin)?;
        fr.getlocal(saved);
        fr.op1(OP_KILL, saved, 0);
        fr.op0(OP_THROW, -1);
        // Dead tail kept from the reference (unreachable after `throw`).
        push_marker(fr, MARKER_NORMAL);
        scope_pop(fr);
        fr.op1(OP_KILL, catch_temp, 0);

        // Dispatch on the marker: case 0 rethrows, the default ends.
        fr.asm.bind(l_dispatch);
        fr.cur_depth = 1;
        fr.asm.lookupswitch(l_end, &[l_rethrow]);
        fr.sd(-1);
        fr.asm.bind(l_end);

        fr.exceptions.push(PendingExc {
            from: l_try,
            to: l_catch_all_end,
            target: l_catch_all,
            type_idx: 0,
            var_idx: 0,
        });
        fr.cur_depth = 0;
        Ok(())
    }
}
