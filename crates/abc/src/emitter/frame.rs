//! Bytecode assembler (labels, patches, s24 branch offsets) and per-body codegen frames.

use super::{PendingExc, Result, err};
use crate::op::{
    OP_GETLOCAL, OP_GETLOCAL0, OP_GETLOCAL1, OP_GETLOCAL2, OP_GETLOCAL3, OP_JUMP, OP_LOOKUPSWITCH,
    OP_SETLOCAL, OP_SETLOCAL0, OP_SETLOCAL1, OP_SETLOCAL2, OP_SETLOCAL3,
};
use asc_frontend::ast as A;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Assembler (bytecode + labels; branch offsets are s24 relative to the end of
// the branch instruction, matching the AVM2 convention)
// ---------------------------------------------------------------------------

pub(super) type Label = usize;

pub(super) struct Patch {
    /// Offset in `buf` where the 3-byte s24 field starts.
    pub(super) pos: usize,
    pub(super) label: Label,
    /// Buffer offset the displacement is measured from: the end of the
    /// branch instruction for `jump`/`if*`, the `lookupswitch` opcode for
    /// the switch table.
    pub(super) base: usize,
}

pub(super) struct Asm {
    pub(super) buf: Vec<u8>,
    pub(super) labels: Vec<Option<usize>>,
    pub(super) patches: Vec<Patch>,
    /// Buffer length right after the most recent `0x09` label byte (the
    /// reference emits a real `label` op at loop bodies and switch cases;
    /// adjacent targets share one).
    last_label_pos: Option<usize>,
}

impl Asm {
    pub(super) fn new() -> Self {
        Self {
            buf: Vec::new(),
            labels: Vec::new(),
            patches: Vec::new(),
            last_label_pos: None,
        }
    }

    pub(super) fn label(&mut self) -> Label {
        let id = self.labels.len();
        self.labels.push(None);
        id
    }

    pub(super) fn bind(&mut self, l: Label) {
        let pos = self.buf.len();
        self.labels[l] = Some(pos);
    }

    /// Bind a loop-body/switch-case label, emitting the reference's real
    /// `label` op (`0x09`) unless one already sits at this position
    /// (adjacent targets share it). The label resolves to the `label` op
    /// itself: branch offsets in the reference land on the `0x09`.
    pub(super) fn bind_emit(&mut self, l: Label) {
        if self.last_label_pos != Some(self.buf.len()) {
            self.buf.push(crate::op::OP_LABEL);
            self.last_label_pos = Some(self.buf.len());
        }
        let pos = self.buf.len();
        self.labels[l] = Some(pos.saturating_sub(1));
    }

    pub(super) fn position(&self, l: Label) -> Result<usize> {
        self.labels[l].ok_or_else(|| err(format!("unbound label {l}")))
    }

    pub(super) fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    /// Minimal LEB128 (mirrors `Writer::write_u30`).
    pub(super) fn u30(&mut self, v: u32) {
        if v < 128 {
            self.buf.push(v as u8);
        } else if v < 16_384 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 7) as u8 & 0x7f);
        } else if v < 2_097_152 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 14) as u8 & 0x7f);
        } else if v < 268_435_456 {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 14) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 21) as u8 & 0x7f);
        } else {
            self.buf.push((v as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 7) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 14) as u8 & 0x7f) | 0x80);
            self.buf.push(((v >> 21) as u8 & 0x7f) | 0x80);
            self.buf.push((v >> 28) as u8 & 0x0f);
        }
    }

    /// Branch with a label; the caller adjusts the simulated stack depth
    /// (jumps pop nothing, conditions pop one).
    pub(super) fn branch(&mut self, op: u8, label: Label) {
        self.u8(op);
        let pos = self.buf.len();
        self.buf.extend_from_slice(&[0, 0, 0]);
        self.patches.push(Patch {
            pos,
            label,
            base: pos + 3,
        });
    }

    /// `lookupswitch` over case labels (index `i` jumps to `cases[i]`, the
    /// last entry-count slot is the default), mirroring the reference
    /// `SwitchTable`: displacements are relative to the opcode itself, the
    /// count is `cases.len() - 1`, and there are `cases.len()` offsets.
    /// The caller accounts for the popped index in the stack estimate.
    pub(super) fn lookupswitch(&mut self, default: Label, cases: &[Label]) {
        let start = self.buf.len();
        self.u8(OP_LOOKUPSWITCH);
        self.switch_slot(default, start);
        self.u30(u32::try_from(cases.len().saturating_sub(1)).unwrap_or(0));
        for &case in cases {
            self.switch_slot(case, start);
        }
    }

    fn switch_slot(&mut self, label: Label, base: usize) {
        let pos = self.buf.len();
        self.buf.extend_from_slice(&[0, 0, 0]);
        self.patches.push(Patch { pos, label, base });
    }

    pub(super) fn finish(mut self) -> Result<Vec<u8>> {
        for p in &self.patches {
            let target =
                self.labels[p.label].ok_or_else(|| err(format!("unbound label {}", p.label)))?;
            let off = target as isize - p.base as isize;
            if !(-(1 << 23)..(1 << 23)).contains(&off) {
                return Err(err("branch offset out of s24 range"));
            }
            let b = (off as i32).to_le_bytes();
            self.buf[p.pos] = b[0];
            self.buf[p.pos + 1] = b[1];
            self.buf[p.pos + 2] = b[2];
        }
        Ok(self.buf)
    }
}

/// One activation slot: declared name, declared type (`None` = untyped)
/// and whether it holds a nested function declaration.
pub(super) struct ActSlot {
    pub(super) name: String,
    pub(super) ty: Option<A::TypeExpression>,
    pub(super) is_fn: bool,
}

/// Body role of a frame (drives store shapes that differ in constructors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameKind {
    /// Ordinary function, method, script or initializer body.
    Method,
    /// Explicit constructor body (`iinit`).
    Ctor,
}

pub(super) struct Frame {
    pub(super) asm: Asm,
    pub(super) locals: HashMap<String, u32>,
    /// Declared type per local (for future `convert`/`coerce` on stores;
    /// absent = untyped/dynamic, no conversion). Stored uninterred so
    /// frame setup never disturbs pool order; intern at the use site.
    pub(super) local_types: HashMap<String, A::TypeExpression>,
    /// Enclosing method's `init_scope` (nested emits inherit it).
    pub(super) init_scope: u32,
    /// Next free register. Reg 0 is `this`; 1..=nparams are parameters
    /// (reserved by [`Frame::new`]), the rest are locals/temps.
    pub(super) next_local: u32,
    /// Freed temp registers, reused by [`Frame::tmp`].
    pub(super) free_regs: Vec<u32>,
    /// Pre-built nested functions: `(debug key, method)` in source order.
    /// Statement/expression codegen reuses these instead of building twice
    /// (the reference assigns nested methods before the enclosing one).
    pub(super) pending: Vec<(Option<String>, u32, bool)>,
    pub(super) cur_scope_extra: u32,
    pub(super) max_scope_extra: u32,
    pub(super) needs_activation: bool,
    /// Register holding the activation object (set by the prologue).
    pub(super) activation: Option<u32>,
    /// Next activation slot id (1-based, declaration order).
    pub(super) act_slots: u32,
    /// Activation slot ids by name (params, vars, nested functions) when
    /// the frame needs activation; empty in register mode.
    pub(super) act_slot_map: HashMap<String, u32>,
    /// Activation slots in id order (name, declared type, fn-decl flag)
    /// for entry defaults and body traits; empty in register mode.
    pub(super) act_slot_list: Vec<ActSlot>,
    /// `getscopeobject` operand reaching this frame's activation object
    /// (1 behind the `this` scope, 0 for nested closures without it).
    pub(super) act_depth: u32,
    /// Depth inside E4X filter predicates (bare names resolve
    /// dynamically through the `with` scope object).
    pub(super) filter_depth: u32,
    /// Slot traits for named nested functions stored in the activation.
    pub(super) act_traits: Vec<super::TraitRec>,
    /// What the frame builds: `this.x = v` stores initialize
    /// (`initproperty`) in a constructor and set in ordinary methods.
    pub(super) kind: FrameKind,
    pub(super) is_void: bool,
    /// Whether this frame emitted the `getlocal0;pushscope` prologue
    /// (nested closures do not — they run on the captured scope).
    pub(super) has_prologue: bool,
    pub(super) break_stack: Vec<Label>,
    pub(super) continue_stack: Vec<Label>,
    /// `(name, break_label, continue_stack_depth_at_label)`.
    pub(super) labeled: Vec<(String, Label, usize)>,
    pub(super) exceptions: Vec<PendingExc>,
    pub(super) cur_depth: i32,
    pub(super) max_depth: u32,
    // Debug-info state (`-compiler.debug`): mirrors the reference
    // `ActionBlockEmitter.DebugInfo` dirty model (see `debug_info`).
    pub(super) dbg: DbgState,
}

/// Per-body debug state: current line plus dirty flags (`$cinit`-style
/// methods suppress file/line ops but still emit `DebugLocal`s).
#[derive(Clone, Debug)]
pub(super) struct DbgState {
    pub(super) line: i32,
    pub(super) dirty: bool,
    pub(super) file_dirty: bool,
    pub(super) suppress: bool,
    /// Binding span offsets already emitted as `DebugLocal` ops.
    pub(super) slot_keys: std::collections::HashSet<usize>,
}

impl Frame {
    pub(super) fn new(nparams: u32, is_void: bool) -> Self {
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
            act_traits: Vec::new(),
            kind: FrameKind::Method,
            is_void,
            has_prologue: true,
            break_stack: Vec::new(),
            continue_stack: Vec::new(),
            labeled: Vec::new(),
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
        }
    }

    /// Simulated stack-depth bookkeeping for the `max_stack` estimate.
    /// Not clamped at zero: the reference simulation carries deficits
    /// from code-less expressions (omitted `trace(...)` values), which
    /// lowers the recorded `max_stack` accordingly.
    pub(super) fn sd(&mut self, d: i32) {
        self.cur_depth += d;
        if self.cur_depth > 0 {
            self.max_depth = self.max_depth.max(self.cur_depth as u32);
        }
    }

    pub(super) fn op0(&mut self, op: u8, delta: i32) {
        self.asm.u8(op);
        self.sd(delta);
    }

    pub(super) fn op1(&mut self, op: u8, v: u32, delta: i32) {
        self.asm.u8(op);
        self.asm.u30(v);
        self.sd(delta);
    }

    pub(super) fn op2(&mut self, op: u8, a: u32, b: u32, delta: i32) {
        self.asm.u8(op);
        self.asm.u30(a);
        self.asm.u30(b);
        self.sd(delta);
    }

    /// Unconditional jump (pops nothing).
    pub(super) fn jump(&mut self, l: Label) {
        self.asm.branch(OP_JUMP, l);
    }

    /// Conditional branch (pops the condition).
    pub(super) fn br(&mut self, op: u8, l: Label) {
        self.asm.branch(op, l);
        self.sd(-1);
    }

    pub(super) fn getlocal(&mut self, r: u32) {
        match r {
            0 => self.op0(OP_GETLOCAL0, 1),
            1 => self.op0(OP_GETLOCAL1, 1),
            2 => self.op0(OP_GETLOCAL2, 1),
            3 => self.op0(OP_GETLOCAL3, 1),
            _ => self.op1(OP_GETLOCAL, r, 1),
        }
    }

    pub(super) fn setlocal(&mut self, r: u32) {
        match r {
            0 => self.op0(OP_SETLOCAL0, -1),
            1 => self.op0(OP_SETLOCAL1, -1),
            2 => self.op0(OP_SETLOCAL2, -1),
            3 => self.op0(OP_SETLOCAL3, -1),
            _ => self.op1(OP_SETLOCAL, r, -1),
        }
    }

    pub(super) fn declare(&mut self, name: &str) -> u32 {
        if let Some(&r) = self.locals.get(name) {
            return r;
        }
        let r = self.next_local;
        self.next_local += 1;
        self.locals.insert(name.to_owned(), r);
        r
    }

    /// Bind parameter `i` (0-based) to register `i + 1`.
    pub(super) fn bind_param(&mut self, i: u32, name: &str) {
        let r = i + 1;
        self.locals.insert(name.to_owned(), r);
        self.next_local = self.next_local.max(r + 1);
    }

    pub(super) fn tmp(&mut self) -> u32 {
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
    pub(super) fn free_tmp(&mut self, r: u32) {
        self.free_regs.push(r);
    }

    /// Take the pre-built nested method matching `key` (first unused, in
    /// source order), marking it consumed. `None` when the pre-pass never
    /// saw it — the caller builds it inline as a fallback.
    pub(super) fn take_pending(&mut self, key: Option<&String>) -> Option<u32> {
        for (k, mi, used) in &mut self.pending {
            if !*used && k.as_ref() == key {
                *used = true;
                return Some(*mi);
            }
        }
        None
    }

    pub(super) fn push_scope_extra(&mut self, n: u32) {
        self.cur_scope_extra += n;
        self.max_scope_extra = self.max_scope_extra.max(self.cur_scope_extra);
    }

    pub(super) fn pop_scope_extra(&mut self, n: u32) {
        self.cur_scope_extra = self.cur_scope_extra.saturating_sub(n);
    }
}
