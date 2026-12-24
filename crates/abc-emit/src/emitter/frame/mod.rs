//! Bytecode assembler (labels, patches, s24 branch offsets) and per-body codegen frames.

use super::{EmitError, PendingExc, Result};
use ash_abc_core::op::OP_LOOKUPSWITCH;
use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use std::collections::HashMap;

mod impl_frame;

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
    buf: ash_abc_core::reader::Writer,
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
            buf: ash_abc_core::reader::Writer::new(),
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
            self.buf.write_u8(ash_abc_core::op::OP_LABEL);
            self.last_label_pos = Some(self.buf.len());
        }
        let pos = self.buf.len();
        self.labels[l] = Some(pos.saturating_sub(1));
    }

    pub(super) fn position(&self, l: Label) -> Result<usize> {
        self.labels[l].ok_or(EmitError::UnboundLabel { label: l })
    }

    pub(super) fn u8(&mut self, v: u8) {
        self.buf.write_u8(v);
    }

    /// Minimal LEB128 (mirrors `Writer::write_u30`).
    pub(super) fn u30(&mut self, v: u32) {
        self.buf.write_u30(v);
    }

    /// Branch with a label; the caller adjusts the simulated stack depth
    /// (jumps pop nothing, conditions pop one).
    pub(super) fn branch(&mut self, op: u8, label: Label) {
        self.u8(op);
        let pos = self.buf.len();
        self.buf.write_s24(0);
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
        self.buf.write_s24(0);
        self.patches.push(Patch { pos, label, base });
    }

    pub(super) fn finish(mut self) -> Result<Vec<u8>> {
        for p in &self.patches {
            let target = self.labels[p.label].ok_or(EmitError::UnboundLabel { label: p.label })?;
            let off = target as isize - p.base as isize;
            if !(-(1 << 23)..(1 << 23)).contains(&off) {
                return Err(EmitError::BranchOffsetOutOfRange);
            }
            // Java `BytecodeBuffer2.updateOffset` writes the rebased
            // branch displacement with `writeS24(pos, v)` in place
            // (`Encoder.java:3033`, `:3059`).
            self.buf.write_s24_at(p.pos, off as i32);
        }
        Ok(self.buf.into_bytes())
    }
}

/// One enclosing `try/finally`: the finally-body label every crossed
/// abrupt exit jumps to, the dispatch case labels in marker order
/// (abrupt exits first, then the rethrow case, then exits from the
/// finally body itself), and whether the finally body is currently
/// being emitted (exits from it jump to their own stub instead).
pub(super) struct FinallyCtx {
    pub(super) body_label: Label,
    pub(super) cases: Vec<Label>,
    pub(super) in_finally: bool,
}

/// One activation slot: declared name, declared type (`None` = untyped)
/// and whether it holds a nested function declaration.
pub(super) struct ActSlot {
    pub(super) name: Symbol,
    pub(super) ty: Option<A::TypeRef>,
    pub(super) is_fn: bool,
    /// The `...rest` parameter slot (trait name/type are special).
    pub(super) is_rest: bool,
}

/// Body role of a frame (drives store shapes that differ in constructors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameKind {
    /// Ordinary function, method, script or initializer body.
    Method,
    /// Explicit constructor body (`iinit`).
    Ctor,
}

/// Unified static type of a logical (`&&`/`||`) node as an operand of
/// another logical node in a branch-test context. Drives the reference
/// `coerce_a` insertion at inner operands (see `gen_binary`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LogicalTy {
    /// Branch-test root (`gen_test_value`): in a test context, but
    /// no nested logical operand is being generated yet.
    Root,
    /// Both operands statically `Boolean`.
    Boolean,
    /// Any other mix involving a known non-`Boolean`/`*` operand type.
    Object,
    /// Both operands untyped (`*`): no coercion at the inner operands.
    Star,
}

pub(super) struct Frame {
    pub(super) asm: Asm,
    pub(super) locals: HashMap<Symbol, u32>,
    /// Declared type per local (for future `convert`/`coerce` on stores;
    /// absent = untyped/dynamic, no conversion). Stored uninterred so
    /// frame setup never disturbs pool order; intern at the use site.
    pub(super) local_types: HashMap<Symbol, A::TypeRef>,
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
    pub(super) act_slot_map: HashMap<Symbol, u32>,
    /// Activation slots in id order (name, declared type, fn-decl flag)
    /// for entry defaults and body traits; empty in register mode.
    pub(super) act_slot_list: Vec<ActSlot>,
    /// `getscopeobject` operand reaching this frame's activation object
    /// (1 behind the `this` scope, 0 for nested closures without it).
    pub(super) act_depth: u32,
    /// Depth inside E4X filter predicates (bare names resolve
    /// dynamically through the `with` scope object).
    pub(super) filter_depth: u32,
    /// Depth inside `with` bodies: bare loads/stores resolve
    /// dynamically through the scope chain (scope-set multinames)
    /// instead of the static local/slot resolution.
    pub(super) with_depth: u32,
    /// Depth inside `catch` handler bodies: nested functions defined
    /// there capture the catch scope in their `init_scope` (the
    /// reference scope chain carries a catch scope per handler).
    pub(super) catch_depth: u32,
    /// Catch parameter names of enclosing handlers, innermost last:
    /// loads/stores resolve to catch-object slot 1 at depth
    /// `act_depth + 1`.
    pub(super) catch_params: Vec<Symbol>,
    /// Slot traits for named nested functions stored in the activation.
    pub(super) act_traits: Vec<super::TraitRec>,
    /// What the frame builds: `this.x = v` stores initialize
    /// (`initproperty`) in a constructor and set in ordinary methods.
    pub(super) kind: FrameKind,
    pub(super) is_void: bool,
    /// Declared return type of the enclosing function (`None` outside
    /// `build_function` frames): a top-level ternary in `return`
    /// position converts its branches to this type (Java
    /// `ReturnStatementNode` coerces to `return_type`,
    /// `ConstantEvaluator.java:2562`, pushing the coercion into each
    /// conditional branch, `Context.java:682-700`).
    pub(super) return_ty: Option<A::TypeRef>,
    /// Whether this frame emitted the `getlocal0;pushscope` prologue
    /// (nested closures do not — they run on the captured scope).
    pub(super) has_prologue: bool,
    /// `(target, finally_stack_depth_at_loop_entry,
    /// catch_depth_at_loop_entry, with_depth_at_loop_entry)`: abrupt
    /// exits cross (and tear down) only the scopes pushed inside the
    /// loop.
    pub(super) break_stack: Vec<(Label, usize, u32, u32)>,
    pub(super) continue_stack: Vec<(Label, usize, u32, u32)>,
    /// `(name, break_label, continue_stack_depth_at_label,
    /// finally_stack_depth_at_label, catch_depth_at_label,
    /// with_depth_at_label)`.
    pub(super) labeled: Vec<(String, Label, usize, usize, u32, u32)>,
    /// `with`-target temp registers of enclosing `with` bodies
    /// (innermost last): abrupt exits out of a `with` pop its scope
    /// and kill the temp before spilling.
    pub(super) with_temps: Vec<u32>,
    /// Enclosing `try/finally` contexts (innermost last): abrupt exits
    /// (`return`/`break`/`continue`) spill through each crossed
    /// finally's dispatch in marker order.
    pub(super) finally_stack: Vec<FinallyCtx>,
    /// Catch-handler temp registers of enclosing handlers (innermost
    /// last): abrupt exits out of a handler pop its scope and kill
    /// the temp before spilling.
    pub(super) catch_temps: Vec<u32>,
    pub(super) exceptions: Vec<PendingExc>,
    pub(super) cur_depth: i32,
    pub(super) max_depth: u32,
    // Debug-info state (`-compiler.debug`): mirrors the reference
    // `ActionBlockEmitter.DebugInfo` dirty model (see `debug_info`).
    pub(super) dbg: DbgState,
    /// Expected type carried into the next value generation (only a
    /// top-level ternary consumes it, for its branch conversions —
    /// the reference type-checker propagates the context type into
    /// conditional branches). Set/restored by assignment and operand
    /// sites via `gen_value_expected`.
    pub(super) expected_ty: Option<A::TypeRef>,
    /// Unified type of the logical node currently generated as an
    /// operand of an enclosing logical node (`Root` at a branch-test
    /// root; `None` outside `gen_test_value` contexts).
    pub(super) nested_logical: Option<LogicalTy>,
}

/// Per-body debug state: current line plus dirty flags (`$cinit`-style
/// methods suppress file/line ops but still emit `DebugLocal`s).
/// `ops_on`/`line_map` mirror the emitter's `-compiler.debug` gate and
/// generated→original line map so the frame can flush a pending
/// `DebugLine` before a flushing op without emitter context (the
/// reference `ActionBlockEmitter.flushDebugInfo` runs inside its op
/// emitters; the `DebugFile` half still goes through the emitter's
/// explicit flush sites, which own the pool).
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "debug flush gates mirror the reference ActionBlockEmitter state"
)]
pub(super) struct DbgState {
    pub(super) line: i32,
    pub(super) dirty: bool,
    pub(super) file_dirty: bool,
    pub(super) suppress: bool,
    /// `-compiler.debug` gate (`Emitter.debug_ops` at frame creation).
    pub(super) ops_on: bool,
    /// Generated-line → original-line map (shared with the emitter).
    pub(super) line_map: Option<std::sync::Arc<Vec<Option<u32>>>>,
    /// Binding span offsets already emitted as `DebugLocal` ops.
    pub(super) slot_keys: std::collections::HashSet<usize>,
    /// Carried mapped line (`debug_linenum`): seeded from the
    /// emitter at frame creation, updated by `setPosition` on real
    /// positions, written back at frame finish. Synthetic (pos 0)
    /// slots take it as their `DebugLocal` extra.
    pub(super) carried: Option<u32>,
}
