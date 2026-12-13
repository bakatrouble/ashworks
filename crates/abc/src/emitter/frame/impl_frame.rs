//! `Frame` methods (stack bookkeeping, register allocation, scope depth).

use super::{Asm, DbgState, Frame, FrameKind, Label};
use crate::op::{
    OP_GETLOCAL, OP_GETLOCAL0, OP_GETLOCAL1, OP_GETLOCAL2, OP_GETLOCAL3, OP_JUMP, OP_SETLOCAL,
    OP_SETLOCAL0, OP_SETLOCAL1, OP_SETLOCAL2, OP_SETLOCAL3,
};
use std::collections::HashMap;

impl Frame {
    pub(in crate::emitter) fn new(nparams: u32, is_void: bool) -> Self {
        Self {
            asm: Asm::new(),
            locals: HashMap::new(),
            local_types: HashMap::new(),
            init_scope: 0,
            next_local: nparams + 1,
            free_regs: Vec::new(),
            pending: Vec::new(),
            cur_scope_extra: 0,
            max_scope_extra: 0,
            needs_activation: false,
            activation: None,
            act_slots: 1,
            act_slot_map: HashMap::new(),
            act_slot_list: Vec::new(),
            act_depth: 1,
            filter_depth: 0,
            with_depth: 0,
            catch_params: Vec::new(),
            act_traits: Vec::new(),
            kind: FrameKind::Method,
            is_void,
            has_prologue: true,
            break_stack: Vec::new(),
            continue_stack: Vec::new(),
            labeled: Vec::new(),
            finally_stack: Vec::new(),
            catch_temps: Vec::new(),
            exceptions: Vec::new(),
            cur_depth: 0,
            max_depth: 0,
            dbg: DbgState {
                line: -1,
                dirty: false,
                file_dirty: true,
                suppress: false,
                slot_keys: std::collections::HashSet::new(),
            },
            expected_ty: None,
            nested_logical: None,
        }
    }

    /// Simulated stack-depth bookkeeping for the `max_stack` estimate.
    /// Not clamped at zero: the reference simulation carries deficits
    /// from code-less expressions (omitted `trace(...)` values), which
    /// lowers the recorded `max_stack` accordingly.
    pub(in crate::emitter) fn sd(&mut self, d: i32) {
        self.cur_depth += d;
        if self.cur_depth > 0 {
            self.max_depth = self.max_depth.max(self.cur_depth as u32);
        }
    }

    pub(in crate::emitter) fn op0(&mut self, op: u8, delta: i32) {
        self.asm.u8(op);
        self.sd(delta);
    }

    pub(in crate::emitter) fn op1(&mut self, op: u8, v: u32, delta: i32) {
        self.asm.u8(op);
        self.asm.u30(v);
        self.sd(delta);
    }

    pub(in crate::emitter) fn op2(&mut self, op: u8, a: u32, b: u32, delta: i32) {
        self.asm.u8(op);
        self.asm.u30(a);
        self.asm.u30(b);
        self.sd(delta);
    }

    /// Unconditional jump (pops nothing).
    pub(in crate::emitter) fn jump(&mut self, l: Label) {
        self.asm.branch(OP_JUMP, l);
    }

    /// Conditional branch (pops the condition).
    pub(in crate::emitter) fn br(&mut self, op: u8, l: Label) {
        self.asm.branch(op, l);
        self.sd(-1);
    }

    pub(in crate::emitter) fn getlocal(&mut self, r: u32) {
        match r {
            0 => self.op0(OP_GETLOCAL0, 1),
            1 => self.op0(OP_GETLOCAL1, 1),
            2 => self.op0(OP_GETLOCAL2, 1),
            3 => self.op0(OP_GETLOCAL3, 1),
            _ => self.op1(OP_GETLOCAL, r, 1),
        }
    }

    pub(in crate::emitter) fn setlocal(&mut self, r: u32) {
        match r {
            0 => self.op0(OP_SETLOCAL0, -1),
            1 => self.op0(OP_SETLOCAL1, -1),
            2 => self.op0(OP_SETLOCAL2, -1),
            3 => self.op0(OP_SETLOCAL3, -1),
            _ => self.op1(OP_SETLOCAL, r, -1),
        }
    }

    pub(in crate::emitter) fn declare(&mut self, name: &str) -> u32 {
        if let Some(&r) = self.locals.get(name) {
            return r;
        }
        let r = self.next_local;
        self.next_local += 1;
        self.locals.insert(name.to_owned(), r);
        r
    }

    /// Bind parameter `i` (0-based) to register `i + 1`.
    pub(in crate::emitter) fn bind_param(&mut self, i: u32, name: &str) {
        let r = i + 1;
        self.locals.insert(name.to_owned(), r);
        self.next_local = self.next_local.max(r + 1);
    }

    /// Whether `name` is the parameter of an enclosing catch handler
    /// (innermost scope wins, shadowing same-name locals).
    pub(in crate::emitter) fn is_catch_param(&self, name: &str) -> bool {
        self.catch_params.iter().rev().any(|n| n == name)
    }

    pub(in crate::emitter) fn tmp(&mut self) -> u32 {
        if let Some(r) = self.free_regs.pop() {
            return r;
        }
        let r = self.next_local;
        self.next_local += 1;
        r
    }

    /// Release a temp register back to the free list. Call once the
    /// temporary's value is consumed; keeps `num_locals` tight.
    /// Currently threaded through the member-increment shape (the reference
    /// `freeTemp`s both temps, so consecutive member increments reuse the
    /// same registers).
    pub(in crate::emitter) fn free_tmp(&mut self, r: u32) {
        self.free_regs.push(r);
    }

    /// Take the pre-built nested method matching `key` (first unused, in
    /// source order), marking it consumed. `None` when the pre-pass never
    /// saw it — the caller builds it inline as a fallback.
    pub(in crate::emitter) fn take_pending(&mut self, key: Option<&String>) -> Option<u32> {
        for (k, mi, used) in &mut self.pending {
            if !*used && k.as_ref() == key {
                *used = true;
                return Some(*mi);
            }
        }
        None
    }

    pub(in crate::emitter) fn push_scope_extra(&mut self, n: u32) {
        self.cur_scope_extra += n;
        self.max_scope_extra = self.max_scope_extra.max(self.cur_scope_extra);
    }

    pub(in crate::emitter) fn pop_scope_extra(&mut self, n: u32) {
        self.cur_scope_extra = self.cur_scope_extra.saturating_sub(n);
    }
}
