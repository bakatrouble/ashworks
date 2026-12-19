//! Constant-branch simplification: a literal value feeding a
//! conditional branch whose outcome is provable (see
//! `docs/workflow/optimizer-passes.md` § Constant-branch
//! simplification).
//!
//! Two shapes, both replaced in place (same instruction indices,
//! so branch/exception positions do not move):
//!
//! - `[literal push, iftrue/ifalse L]` — the push's AS3 truthiness
//!   is a compile-time constant (`super::const_fold::literal_truthiness`:
//!   `pushnull`/`pushundefined`/`pushfalse`/`pushnan` are false,
//!   `pushbyte 0`/`pushshort 0`/`pushint 0`/`pushuint 0` are false,
//!   `pushdouble` follows double truthiness incl. NaN/-0,
//!   `pushstring ""` is false, any namespace is true).
//! - `[int push a, int push b, comparison-branch L]` for
//!   `ifnlt`/`ifnle`/`ifngt`/`ifnge`/`ifeq`/`ifne`/`iflt`/`ifle`/
//!   `ifgt`/`ifge`/`ifstricteq`/`ifstrictne` — both operands are
//!   literal ints, so the comparison is a plain `i32` comparison
//!   (no NaN, no loose-equality coercion of strings/objects).
//!
//! Replacement: the pushes become `nop`s and the branch becomes
//! an unconditional `jump` to the same target (provably taken) or
//! a `nop` (provably not taken). Net stack effect is zero either
//! way (push +1, conditional pop −1), frames at every surviving
//! join are unchanged, and the fixpoint's nop/jump/dead passes
//! clean up afterwards. Declined pair-by-pair: any non-literal
//! producer (`getlocal` value unknown), any instruction between
//! push and branch, cross-block patterns, handler-target
//! producers, and provably taken branches to non-instruction
//! targets. Conditionals are never inverted — only replaced when
//! the outcome is already certain.

use std::collections::HashSet;

use crate::constant_pool::ConstantPool;
use crate::op::{
    OP_IFEQ, OP_IFFALSE, OP_IFGE, OP_IFGT, OP_IFLE, OP_IFLT, OP_IFNE, OP_IFNGE, OP_IFNGT, OP_IFNLE,
    OP_IFNLT, OP_IFSTRICTEQ, OP_IFSTRICTNE, OP_IFTRUE, OP_JUMP, OP_NOP,
};

use super::analysis::validate;
use super::const_fold::{int_literal_value, literal_truthiness};
use super::ir::{IrError, IrInstr, IrMethod, TargetRef};
use super::passes::PassOutcome;
use super::rewrite::rebuild;

/// Pass name reported in `super::OptimizeReport`.
pub const PASS_CONST_BRANCH: &str = "const-branch";

fn nop_like(orig_pc: usize) -> IrInstr {
    IrInstr {
        op: OP_NOP,
        operands: Vec::new(),
        branch: None,
        switch: None,
        debug: None,
        orig_pc,
    }
}

/// Taken-ness of a two-operand comparison branch on literal ints
/// `a` (pushed first / deeper) and `b`. The `ifn*` forms branch
/// when the plain comparison is false — with ints there is no
/// NaN, so the negations are exact (`!(a < b)` is `a >= b`).
fn comparison_taken(op: u8, a: i32, b: i32) -> Option<bool> {
    Some(match op {
        OP_IFNLT | OP_IFGE => a >= b,
        OP_IFNLE | OP_IFGT => a > b,
        OP_IFNGT | OP_IFLE => a <= b,
        OP_IFNGE | OP_IFLT => a < b,
        OP_IFEQ | OP_IFSTRICTEQ => a == b,
        OP_IFNE | OP_IFSTRICTNE => a != b,
        _ => return None,
    })
}

/// Same-block/reachable/handler obligations for a pattern span
/// starting at `start` (in-place replacement keeps indices, so
/// exception coverage obligations are covered by the same-block
/// rule: exception boundaries are block leaders).
fn span_is_simplifiable(ir: &IrMethod, handlers: &HashSet<u32>, start: usize, len: usize) -> bool {
    let idx = |k: usize| u32::try_from(start + k).unwrap_or(u32::MAX);
    let Some(first) = ir.block_of(idx(0)) else {
        return false;
    };
    !handlers.contains(&idx(0))
        && ir.blocks[first as usize].reachable
        && (0..len).all(|k| ir.block_of(idx(k)) == Some(first))
}

fn branch_instr(ir: &IrMethod, idx: usize) -> Option<TargetRef> {
    ir.instrs.get(idx).and_then(|ins| ins.branch)
}

/// Replace pushes `[start, branch)` with nops and the branch at
/// `branch` with `jump` (taken) or `nop` (not taken).
fn replace_span(instrs: &mut [IrInstr], start: usize, branch: usize, taken: bool) {
    for slot in &mut instrs[start..branch] {
        let orig_pc = slot.orig_pc;
        *slot = nop_like(orig_pc);
    }
    if taken {
        instrs[branch].op = OP_JUMP;
    } else {
        let orig_pc = instrs[branch].orig_pc;
        instrs[branch] = nop_like(orig_pc);
    }
}

/// Simplify every provable literal branch in one sweep. Patterns
/// are evaluated on the original instruction stream; replacements
/// are in place, so later patterns cannot observe half-rewritten
/// spans.
pub fn simplify_const_branches(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let handlers: HashSet<u32> = ir
        .exceptions
        .iter()
        .filter_map(|e| (*e).handler_instr())
        .collect();
    let mut instrs = ir.instrs.clone();
    let mut simplified: u32 = 0;
    let mut i = 0;
    while i < ir.instrs.len() {
        // Triple: [int a, int b, comparison branch].
        let triple = (i + 2 < ir.instrs.len())
            .then(|| -> Option<(bool, TargetRef)> {
                let a = int_literal_value(pool, &ir.instrs[i])?;
                let b = int_literal_value(pool, &ir.instrs[i + 1])?;
                let taken = comparison_taken(ir.instrs[i + 2].op, a, b)?;
                Some((taken, branch_instr(ir, i + 2)?))
            })
            .flatten();
        if let Some((taken, target)) = triple
            && (!taken || target.instr_index().is_some())
            && span_is_simplifiable(ir, &handlers, i, 3)
        {
            replace_span(&mut instrs, i, i + 2, taken);
            simplified = simplified.saturating_add(1);
            i += 3;
            continue;
        }
        // Pair: [literal push, iftrue/iffalse].
        let pair = (i + 1 < ir.instrs.len())
            .then(|| -> Option<(bool, TargetRef)> {
                let truthy = literal_truthiness(pool, &ir.instrs[i])?;
                let taken = match ir.instrs[i + 1].op {
                    OP_IFTRUE => truthy,
                    OP_IFFALSE => !truthy,
                    _ => return None,
                };
                Some((taken, branch_instr(ir, i + 1)?))
            })
            .flatten();
        if let Some((taken, target)) = pair
            && (!taken || target.instr_index().is_some())
            && span_is_simplifiable(ir, &handlers, i, 2)
        {
            replace_span(&mut instrs, i, i + 1, taken);
            simplified = simplified.saturating_add(1);
            i += 2;
            continue;
        }
        i += 1;
    }
    if simplified == 0 {
        return Ok(PassOutcome {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            simplified: 0,
            skipped: None,
        });
    }
    let new_ir = rebuild(pool, ir, instrs, ir.exceptions.clone())?;
    Ok(PassOutcome {
        ir: new_ir,
        changed: true,
        removed: 0,
        retargeted: 0,
        simplified,
        skipped: None,
    })
}
