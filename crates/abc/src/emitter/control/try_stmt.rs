//! `try` / `catch` / `finally` in the reference shape (`ASC`, verified
//! against probe SWFs with `omit-trace-statements`).
//!
//! - Each catch handler re-enters the method scope (`getlocal0; pushscope;
//!   getlocal<activation>; pushscope`), opens a catch scope object
//!   (`newcatch i`) and stores the exception into its slot 1
//!   (`dup; pushscope; swap; setslot 1; popscope`). The catch variable has
//!   no register: the body finds it by name on the scope stack.
//! - `finally` without catches keeps the catch scope pushed in the handler,
//!   runs the finally body and rethrows (`throw`). Normal completion runs
//!   the finally body inline.
//! - Catches with a `finally`: handlers, then the normal completion (finally
//!   copy and marker), then the catch-all and the dispatch.
//! - Catches without one: the body falls into the normal marker, a
//!   catch-all dispatches the rethrow, and the handlers sit after the
//!   dispatch.
//! - A catch-all saves the exception, pushes marker `0` and jumps to a
//!   `lookupswitch` dispatch. Normal completion pushes marker `255`. Case 0
//!   rethrows, the default falls to the end.
//!
//! Exception-table indices (`newcatch i`) count from the entries already
//! pushed by nested statements (`base`).

use super::super::frame::{Frame, Label};
use super::super::{PendingExc, Result};
use crate::op::{
    OP_COERCE_A, OP_DUP, OP_KILL, OP_NEWCATCH, OP_POP, OP_POPSCOPE, OP_PUSHBYTE, OP_PUSHSCOPE,
    OP_SETSLOT, OP_SWAP, OP_THROW,
};
use asc_frontend::ast as A;

/// Marker pushed by normal completion.
const MARKER_NORMAL: u8 = 255;
/// Marker pushed by the catch-all handler (rethrow the saved exception).
const MARKER_RETHROW: u8 = 0;

/// Stack depth at a handler entry. The reference's `max_stack` for these
/// shapes is one above the exception-plus-scope peak, so the entry counts
/// two slots; the body and the marker reset the estimate explicitly.
fn handler_entry(fr: &mut Frame) {
    fr.cur_depth = 2;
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

fn push_marker(fr: &mut Frame, marker: u8) {
    fr.asm.u8(OP_PUSHBYTE);
    fr.asm.u8(marker);
    fr.sd(1);
}

fn exc_index(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

/// Registers of one try statement: the catch scope temp and the saved
/// exception of the catch-all.
#[derive(Clone, Copy)]
struct Temps {
    scope: u32,
    saved: u32,
}

impl super::super::Emitter<'_> {
    pub(super) fn gen_try(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
        finally: Option<&A::Stmt>,
    ) -> Result<()> {
        match (catches.is_empty(), finally) {
            (true, Some(fin)) => self.gen_finally_only(fr, body, fin),
            (false, None) => self.gen_catch_only(fr, body, catches),
            _ => self.gen_catches_and_finally(fr, body, catches, finally),
        }
    }

    /// Catch clause `index` at handler `hl`.
    fn gen_clause(
        &mut self,
        fr: &mut Frame,
        index: u32,
        catch: &A::Catch,
        hl: Label,
        temp: u32,
    ) -> Result<()> {
        let activation = fr.activation;
        fr.asm.bind(hl);
        handler_entry(fr);
        open_catch_scope(fr, activation, index, temp);
        fr.op0(OP_DUP, 1);
        scope_push(fr);
        fr.op0(OP_SWAP, 0);
        fr.op1(OP_SETSLOT, 1, -2);
        scope_pop(fr);
        fr.op1(OP_KILL, temp, 0);
        fr.cur_depth = 0;
        self.gen_stmt(fr, &catch.body)
    }

    fn push_clause_entry(
        &mut self,
        fr: &mut Frame,
        from: Label,
        to: Label,
        target: Label,
        catch: &A::Catch,
    ) {
        let type_idx = catch.param.ty.as_ref().map_or(0, |t| self.type_to_mn(t));
        let var_idx = self.qname_public(&catch.param.name);
        fr.exceptions.push(PendingExc {
            from,
            to,
            target,
            type_idx,
            var_idx,
        });
    }

    /// `try { } catch … { } [finally { }]` with a finally.
    fn gen_catches_and_finally(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
        finally: Option<&A::Stmt>,
    ) -> Result<()> {
        let Some(fin) = finally else {
            return self.gen_catch_only(fr, body, catches);
        };
        let l_try = fr.asm.label();
        let l_try_end = fr.asm.label();
        let l_end = fr.asm.label();
        let l_normal = fr.asm.label();
        let handlers: Vec<Label> = catches.iter().map(|_| fr.asm.label()).collect();

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        fr.asm.bind(l_try_end);
        // The first catch clause's line flushes before the jump over
        // the handlers (reference `setPosition` at the catch node).
        if let Some(catch) = catches.first() {
            self.dbg_set_line(fr, catch.param.span.line);
            self.dbg_flush(fr);
        }
        fr.jump(l_normal);

        let base = exc_index(fr.exceptions.len());
        let scope = fr.tmp();
        let saved = fr.tmp();
        for (i, (catch, hl)) in catches.iter().zip(&handlers).enumerate() {
            self.gen_clause(fr, base + exc_index(i), catch, *hl, scope)?;
            if i + 1 < catches.len() {
                fr.jump(l_normal);
            }
        }
        for (catch, hl) in catches.iter().zip(&handlers) {
            self.push_clause_entry(fr, l_try, l_try_end, *hl, catch);
        }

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

        let temps = Temps { scope, saved };
        let l_rethrow = fr.asm.label();
        Self::gen_catch_all(
            fr,
            exc_index(catches.len()) + base,
            temps,
            l_catch_all,
            l_dispatch,
        );
        self.gen_rethrow(fr, Some(fin), temps, l_rethrow)?;
        Self::gen_dispatch(fr, l_dispatch, l_end, l_rethrow);
        fr.asm.bind(l_end);

        fr.exceptions.push(PendingExc {
            from: l_try,
            to: l_catch_all_end,
            target: l_catch_all,
            type_idx: 0,
            var_idx: 0,
        });
        fr.free_tmp(scope);
        fr.free_tmp(saved);
        fr.cur_depth = 0;
        Ok(())
    }

    /// `try { } finally { }`: the handler runs the finally body and throws
    /// the saved exception; normal completion runs the finally body inline.
    fn gen_finally_only(&mut self, fr: &mut Frame, body: &A::Stmt, fin: &A::Stmt) -> Result<()> {
        let activation = fr.activation;
        let l_try = fr.asm.label();
        let l_try_end = fr.asm.label();
        let l_normal = fr.asm.label();
        let l_handler = fr.asm.label();
        let l_end = fr.asm.label();

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        fr.asm.bind(l_try_end);
        fr.jump(l_normal);

        let base = exc_index(fr.exceptions.len());
        let temp = fr.tmp();
        fr.asm.bind(l_handler);
        handler_entry(fr);
        open_catch_scope(fr, activation, base, temp);
        scope_push(fr);
        self.gen_stmt(fr, fin)?;
        fr.op0(OP_THROW, -1);
        // Dead tail kept from the reference (unreachable after `throw`).
        scope_pop(fr);
        fr.op1(OP_KILL, temp, 0);

        fr.cur_depth = 0;
        fr.asm.bind(l_normal);
        self.gen_stmt(fr, fin)?;
        fr.asm.bind(l_end);
        fr.exceptions.push(PendingExc {
            from: l_try,
            to: l_try_end,
            target: l_handler,
            type_idx: 0,
            var_idx: 0,
        });
        fr.free_tmp(temp);
        fr.cur_depth = 0;
        Ok(())
    }

    /// `try { } catch … { }` without finally.
    fn gen_catch_only(
        &mut self,
        fr: &mut Frame,
        body: &A::Stmt,
        catches: &[A::Catch],
    ) -> Result<()> {
        let l_try = fr.asm.label();
        let l_ca_end = fr.asm.label();
        let l_ca = fr.asm.label();
        let l_dispatch = fr.asm.label();
        let l_after = fr.asm.label();
        let l_end = fr.asm.label();
        let handlers: Vec<Label> = catches.iter().map(|_| fr.asm.label()).collect();

        fr.asm.bind(l_try);
        self.gen_stmt(fr, body)?;
        push_marker(fr, MARKER_NORMAL);
        fr.asm.bind(l_ca_end);
        if let Some(catch) = catches.first() {
            self.dbg_set_line(fr, catch.param.span.line);
            self.dbg_flush(fr);
        }
        fr.jump(l_dispatch);

        let base = exc_index(fr.exceptions.len());
        let temps = Temps {
            scope: fr.tmp(),
            saved: fr.tmp(),
        };
        let l_rethrow = fr.asm.label();
        Self::gen_catch_all(fr, base, temps, l_ca, l_dispatch);
        self.gen_rethrow(fr, None, temps, l_rethrow)?;
        Self::gen_dispatch(fr, l_dispatch, l_after, l_rethrow);
        fr.asm.bind(l_after);
        fr.jump(l_end);

        fr.exceptions.push(PendingExc {
            from: l_try,
            to: l_ca_end,
            target: l_ca,
            type_idx: 0,
            var_idx: 0,
        });
        let count = catches.len();
        for (i, (catch, hl)) in catches.iter().zip(&handlers).enumerate() {
            self.push_clause_entry(fr, l_try, l_after, *hl, catch);
            self.gen_clause(fr, base + 1 + exc_index(i), catch, *hl, temps.scope)?;
            if i + 1 < count {
                fr.jump(l_end);
            }
        }
        fr.asm.bind(l_end);
        fr.free_tmp(temps.scope);
        fr.free_tmp(temps.saved);
        fr.cur_depth = 0;
        Ok(())
    }

    /// Catch-all: save the exception, push the rethrow marker.
    fn gen_catch_all(
        fr: &mut Frame,
        index: u32,
        temps: Temps,
        l_catch_all: Label,
        l_dispatch: Label,
    ) {
        let activation = fr.activation;
        fr.asm.bind(l_catch_all);
        handler_entry(fr);
        open_catch_scope(fr, activation, index, temps.scope);
        scope_push(fr);
        scope_pop(fr);
        fr.op1(OP_KILL, temps.scope, 0);
        fr.op0(OP_COERCE_A, 0);
        fr.setlocal(temps.saved);
        fr.cur_depth = 0;
        push_marker(fr, MARKER_RETHROW);
        fr.jump(l_dispatch);
    }

    /// Rethrow path (dispatch case 0): the finally body if any, then
    /// rethrow the saved exception.
    fn gen_rethrow(
        &mut self,
        fr: &mut Frame,
        fin: Option<&A::Stmt>,
        temps: Temps,
        l_rethrow: Label,
    ) -> Result<()> {
        let l_filler = fr.asm.label();
        fr.cur_depth = 0;
        fr.asm.bind_emit(l_filler);
        fr.op0(OP_POP, 0);
        fr.asm.bind_emit(l_rethrow);
        if let Some(f) = fin {
            self.gen_stmt(fr, f)?;
        }
        fr.getlocal(temps.saved);
        fr.op1(OP_KILL, temps.saved, 0);
        fr.op0(OP_THROW, -1);
        // Dead tail kept from the reference (unreachable after `throw`).
        push_marker(fr, MARKER_NORMAL);
        scope_pop(fr);
        fr.op1(OP_KILL, temps.scope, 0);
        Ok(())
    }

    /// Marker dispatch: case 0 jumps to the rethrow, the default to `l_default`.
    fn gen_dispatch(fr: &mut Frame, l_dispatch: Label, l_default: Label, l_rethrow: Label) {
        fr.asm.bind(l_dispatch);
        fr.cur_depth = 1;
        fr.asm.lookupswitch(l_default, &[l_rethrow]);
        fr.sd(-1);
    }
}
