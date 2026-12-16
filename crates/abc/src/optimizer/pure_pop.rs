//! Pure-pop elimination: remove a provably effect-free producer
//! instruction immediately followed by `pop` (see
//! `docs/workflow/optimizer-passes.md` § Pure-pop elimination).
//!
//! This is the first *reachable* dead-expression step: the value a
//! pure producer pushes is discarded by the very next instruction,
//! so neither instruction can be observed, provided every proof
//! obligation below holds. Any doubt means the pair stays verbatim:
//! the producer list is closed, adjacency is exact, and no
//! type/coercion reasoning is used anywhere.
//!
//! Proof obligations for a pair at indices `i, i + 1`:
//!
//! 1. `i` is a closed-list pure producer: a constant push
//!    (`pushnull`, `pushundefined`, `pushbyte`, `pushshort`,
//!    `pushtrue`, `pushfalse`, `pushnan`, `pushstring`, `pushint`,
//!    `pushuint`, `pushdouble`, `pushnamespace`) or a local load
//!    (`getlocal`, `getlocal0`..`getlocal3`). These read no scope,
//!    property, slot, or stack slot beyond (for locals) a register
//!    read that yields the stored value without invoking getters,
//!    coercions, or user code, and cannot throw on a valid body.
//!    Everything else — dynamic property/scope lookups, calls,
//!    allocations, iterators, `pushscope`, `dup`, conversions —
//!    is excluded by the closed list, however pure it may look.
//! 2. `i + 1` is exactly `pop`: no `debug`, `label`, conversion, or
//!    any other instruction sits between producer and pop, so no
//!    coercion of the produced value can run.
//! 3. Both instructions are in the same basic block. Block leaders
//!    are branch/switch targets, fallthroughs after terminators,
//!    and exception `from`/`to`/handler positions, so this proves
//!    nothing branches, switches, or enters an exception range
//!    onto the `pop` (where a removed pop would strand the
//!    incoming operand), and no control leaves between the pair.
//! 4. The block is reachable. Unreachable pairs are left for
//!    dead-code removal, which owns unreachable blocks.
//! 5. The producer is not an exception-handler target. Handler
//!    seed frames stay exactly where they were, matching the
//!    other passes' handler barrier (`simplify_jumps`).
//! 6. Both instructions have identical covering-exception sets and
//!    no exception range covers exactly the pair. Pure producers
//!    and `pop` cannot throw, so shrinking coverage by the pair
//!    cannot change which handler runs; the exact-pair case would
//!    empty a range and is declined here instead of aborting the
//!    whole pass through the removal engine.
//!
//! Branches *to* the producer are fine: the removal engine remaps
//! them to the instruction after the `pop`, whose stack depth is
//! the depth before the producer (producer +1, pop −1). Frames are
//! rebuilt and re-validated, and the file pipeline still requires
//! emit + verifier round-trip per body, all-or-nothing.

use std::collections::HashSet;

use crate::constant_pool::ConstantPool;
use crate::op::{
    OP_GETLOCAL, OP_GETLOCAL0, OP_GETLOCAL1, OP_GETLOCAL2, OP_GETLOCAL3, OP_POP, OP_PUSHBYTE,
    OP_PUSHDOUBLE, OP_PUSHFALSE, OP_PUSHINT, OP_PUSHNAMESPACE, OP_PUSHNAN, OP_PUSHNULL,
    OP_PUSHSHORT, OP_PUSHSTRING, OP_PUSHTRUE, OP_PUSHUINT, OP_PUSHUNDEFINED,
};

use super::analysis::validate;
use super::ir::{IrError, IrMethod};
use super::passes::PassOutcome;
use super::rewrite::{Removal, remove_instructions};

/// Pass name reported in `super::OptimizeReport`.
pub const PASS_PURE_POP: &str = "pure-pop";

/// Closed pure-producer list (obligation 1 in the module doc).
fn is_pure_producer(op: u8) -> bool {
    matches!(
        op,
        OP_PUSHNULL
            | OP_PUSHUNDEFINED
            | OP_PUSHBYTE
            | OP_PUSHSHORT
            | OP_PUSHTRUE
            | OP_PUSHFALSE
            | OP_PUSHNAN
            | OP_PUSHSTRING
            | OP_PUSHINT
            | OP_PUSHUINT
            | OP_PUSHDOUBLE
            | OP_PUSHNAMESPACE
            | OP_GETLOCAL
            | OP_GETLOCAL0
            | OP_GETLOCAL1
            | OP_GETLOCAL2
            | OP_GETLOCAL3
    )
}

/// Per-instruction covering-exception lists (obligation 6).
fn covering_exceptions(ir: &IrMethod) -> Vec<Vec<u32>> {
    let len = ir.instrs.len();
    (0..len)
        .map(|idx| {
            ir.exceptions
                .iter()
                .enumerate()
                .filter_map(|(ei, e)| {
                    let from = e.from.index(len);
                    let to = e.to.index(len);
                    let idx = u32::try_from(idx).unwrap_or(u32::MAX);
                    (from <= idx && idx < to).then(|| u32::try_from(ei).unwrap_or(u32::MAX))
                })
                .collect()
        })
        .collect()
}

fn pair_is_removable(
    ir: &IrMethod,
    handlers: &HashSet<u32>,
    covering: &[Vec<u32>],
    i: usize,
) -> bool {
    let len = ir.instrs.len();
    if i + 1 >= len || !is_pure_producer(ir.instrs[i].op) || ir.instrs[i + 1].op != OP_POP {
        return false;
    }
    let idx = u32::try_from(i).unwrap_or(u32::MAX);
    let (Some(b0), Some(b1)) = (ir.block_of(idx), ir.block_of(idx.saturating_add(1))) else {
        return false;
    };
    if b0 != b1 || !ir.blocks[b0 as usize].reachable || handlers.contains(&idx) {
        return false;
    }
    if covering.get(i) != covering.get(i + 1) {
        return false;
    }
    // A range covering exactly the pair would empty under removal.
    !ir.exceptions
        .iter()
        .any(|e| e.from.index(len) == idx && e.to.index(len) == idx.saturating_add(2))
}

/// Remove every qualifying pure producer + `pop` pair. Validates
/// before and (via the removal engine's rebuild) after; a removal
/// the engine declines skips the whole pass for this body with the
/// bounded reason, never a partial transform.
pub fn remove_pure_pops(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let handlers: HashSet<u32> = ir
        .exceptions
        .iter()
        .filter_map(|e| (*e).handler_instr())
        .collect();
    let covering = covering_exceptions(ir);
    let mut remove = vec![false; ir.instrs.len()];
    let mut marked = false;
    let mut i = 0;
    while i + 1 < ir.instrs.len() {
        if pair_is_removable(ir, &handlers, &covering, i) {
            remove[i] = true;
            remove[i + 1] = true;
            marked = true;
            i += 2;
        } else {
            i += 1;
        }
    }
    if !marked {
        return Ok(PassOutcome {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            skipped: None,
        });
    }
    match remove_instructions(pool, ir, &remove)? {
        Removal::Removed(new_ir, removed) => Ok(PassOutcome {
            ir: new_ir,
            changed: removed > 0,
            removed,
            retargeted: 0,
            skipped: None,
        }),
        Removal::Skipped(reason) => Ok(PassOutcome {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            skipped: Some(reason),
        }),
    }
}
