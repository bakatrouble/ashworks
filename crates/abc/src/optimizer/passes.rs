//! Stage 3 optimizer passes: conservative, independently testable
//! transformations on the stage 1–2 IR (see
//! `docs/workflow/optimizer-passes.md` for the full contract).
//!
//! Every pass validates its input with [`validate`], refuses (skips) a
//! body it cannot prove safe instead of guessing, and rebuilds +
//! re-validates the result (blocks, frames, successors) before
//! returning it. Passes never emit bytes: emission goes through
//! `emit` + verifier round-trip in `file`, all-or-nothing per body.
//!
//! Invariants every pass preserves: entry instruction reachability,
//! exception ranges/handlers (a removal that would empty an exception
//! range skips the whole pass for that body, so `newcatch` indices
//! never move), operand-stack/scope depths at every surviving join,
//! `debug` instructions on reachable code, and pool/method operands
//! verbatim. Evaluation order/side effects of surviving instructions stay
//! untouched (pure-pop deletes only provably effect-free reachable pairs).

use std::collections::HashSet;

use crate::constant_pool::ConstantPool;
use crate::op::{OP_JUMP, OP_NOP};
use crate::verify::tables::spec;

use super::analysis::validate;
use super::cfg::reachable_instrs;
use super::ir::{IrError, IrInstr, IrMethod, TargetRef};
use super::rewrite::{Removal, rebuild, remove_instructions};

/// Pass name reported in [`super::OptimizeReport`].
pub const PASS_NOP_REMOVAL: &str = "nop-removal";
/// Pass name reported in [`super::OptimizeReport`].
pub const PASS_JUMP_SIMPLIFICATION: &str = "jump-simplification";
/// Pass name reported in [`super::OptimizeReport`].
pub const PASS_DEAD_CODE: &str = "dead-code";
/// Stage 5 tree-shaking pass name (see `super::treeshake`; never in
/// the default `PassSelection::ALL` — explicit naming only).
pub const PASS_TREE_SHAKING: &str = "tree-shaking";
/// Pool-cleanup pass name (see `super::pool`/`super::pool_apply`;
/// never in the default `PassSelection::ALL` — explicit only).
pub const PASS_POOL_CLEANUP: &str = "pool-cleanup";

const MAX_CYCLES: usize = 8;

pub use super::selection::{OptimizePass, PassSelection, UnknownOptimizePass};

/// Outcome of one pass on one body. `skipped` names why the pass made
/// no (further) change; a skipped pass is never reported as applied.
#[derive(Clone, Debug)]
pub struct PassOutcome {
    pub ir: IrMethod,
    pub changed: bool,
    /// Instructions physically removed (nop/dead/jump-to-next).
    pub removed: u32,
    /// Branch/switch targets retargeted by jump threading.
    pub retargeted: u32,
    pub skipped: Option<&'static str>,
}

impl PassOutcome {
    fn unchanged(ir: &IrMethod, skipped: Option<&'static str>) -> Self {
        Self {
            ir: ir.clone(),
            changed: false,
            removed: 0,
            retargeted: 0,
            skipped,
        }
    }
}

/// One pass declining to transform a body (bounded reason from the
/// rewrite engine; see the stage 4 doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassSkip {
    /// Stable name of the pass that skipped.
    pub pass: &'static str,
    /// Why it skipped (fixed strings from the rewrite engine).
    pub reason: &'static str,
}

impl Default for MethodStats {
    fn default() -> Self {
        Self {
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            pure_pops_removed: 0,
            passes_skipped: 0,
            // Not `PassSelection::default()` (which is `ALL`): nothing
            // has run yet.
            ran_passes: PassSelection::NONE,
            skips: Vec::new(),
        }
    }
}

/// Aggregate counts for [`optimize_method`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodStats {
    pub nops_removed: u32,
    pub jumps_threaded: u32,
    pub jumps_removed: u32,
    pub dead_removed: u32,
    /// Pure producer+`pop` pairs removed.
    pub pure_pops_removed: u32,
    pub passes_skipped: u32,
    /// Passes that ran to completion at least once on this body.
    pub ran_passes: PassSelection,
    /// Pass-skip events (the same reason may repeat across cycles).
    pub skips: Vec<PassSkip>,
}

impl MethodStats {
    #[must_use]
    pub fn any_change(&self) -> bool {
        self.nops_removed
            + self.jumps_threaded
            + self.jumps_removed
            + self.dead_removed
            + self.pure_pops_removed
            > 0
    }
}

/// (c) `nop` removal. Preconditions: `nop` (0x02) is stack/scope
/// neutral with fallthrough flow (verifier table). Every reference to
/// a removed nop (branch, switch, exception boundary/handler) remaps
/// to the next surviving instruction, which is exactly where falloff
/// from the nop would have gone. Bodies where that remapping would
/// empty an exception range skip unchanged.
pub fn remove_nops(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let remove: Vec<bool> = ir.instrs.iter().map(|i| i.op == OP_NOP).collect();
    match remove_instructions(pool, ir, &remove)? {
        Removal::Removed(new_ir, removed) => Ok(PassOutcome {
            ir: new_ir,
            changed: removed > 0,
            removed,
            retargeted: 0,
            skipped: None,
        }),
        Removal::Skipped(reason) => {
            if remove.iter().any(|&r| r) {
                Ok(PassOutcome::unchanged(ir, Some(reason)))
            } else {
                Ok(PassOutcome::unchanged(ir, None))
            }
        }
    }
}

/// (a) Unreachable-block elimination. Roots: entry + exception
/// handlers (the CFG definition). Only instructions the CFG proves
/// unreachable are removed; their exception coverage shrinks by
/// remapping (never by dropping entries — see
/// `remove_instructions` (in `rewrite`)). Unreachable `debug`, traps, and far
/// branches go with their blocks; reachable code is untouched.
pub fn remove_unreachable(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let reachable = reachable_instrs(&ir.instrs, &ir.exceptions);
    let remove: Vec<bool> = reachable.iter().map(|&r| !r).collect();
    match remove_instructions(pool, ir, &remove)? {
        Removal::Removed(new_ir, removed) => Ok(PassOutcome {
            ir: new_ir,
            changed: removed > 0,
            removed,
            retargeted: 0,
            skipped: None,
        }),
        Removal::Skipped(reason) => {
            if remove.iter().any(|&r| r) {
                Ok(PassOutcome::unchanged(ir, Some(reason)))
            } else {
                Ok(PassOutcome::unchanged(ir, None))
            }
        }
    }
}

fn is_unconditional_jump(ins: &IrInstr) -> bool {
    ins.op == OP_JUMP
        && spec(ins.op)
            .is_some_and(|s| ins.branch.is_some() && s.form == crate::verify::tables::Form::S24)
}

/// Follow a chain of unconditional jumps to its final target.
/// Returns the original target on a cycle, at a handler entry, or at
/// a non-instruction jump target (conservative: never thread through
/// those). A skipped jump has no stack/scope effect and cannot throw,
/// so bypassing it cannot change observable behavior or frames.
fn follow_chain(ir: &IrMethod, start: TargetRef, handlers: &HashSet<u32>) -> TargetRef {
    let mut visited: HashSet<u32> = HashSet::new();
    let mut cur = start;
    loop {
        let Some(i) = cur.instr_index() else {
            return cur;
        };
        if !visited.insert(i) {
            return start;
        }
        let Some(ins) = ir.instrs.get(i as usize) else {
            return start;
        };
        if !is_unconditional_jump(ins) || handlers.contains(&i) {
            return cur;
        }
        match ins.branch {
            Some(TargetRef::Instr(_)) => cur = ins.branch.unwrap_or(start),
            _ => return cur,
        }
    }
}

/// (b) Redundant-jump simplification, two conservative steps:
/// 1. Threading: retarget branch/switch targets through chains of
///    unconditional jumps (never through a handler entry, never
///    around a cycle, and a switch retarget is reverted when it would
///    break non-decreasing case order). This covers "conditional
///    branch over a jump" without touching the conditional opcode
///    (no inversion — see the passes doc for NaN/coercion reasons).
/// 2. Jump-to-next removal: delete an unconditional `jump` whose
///    target is the following instruction (fallthrough is identical;
///    `jump` has no stack/scope effect).
///
/// Conditional branches are never removed or inverted: their operand
/// pops and truthiness/comparison coercion stay exactly as written.
pub fn simplify_jumps(pool: &ConstantPool, ir: &IrMethod) -> Result<PassOutcome, IrError> {
    validate(ir)?;
    let handlers: HashSet<u32> = ir
        .exceptions
        .iter()
        .filter_map(|e| (*e).handler_instr())
        .collect();
    let mut instrs = ir.instrs.clone();
    let mut retargeted: u32 = 0;
    for ins in &mut instrs {
        if let Some(old) = ins.branch {
            let new = follow_chain(ir, old, &handlers);
            if new != old {
                ins.branch = Some(new);
                retargeted = retargeted.saturating_add(1);
            }
        }
        if let Some(sw) = &mut ins.switch {
            let default = follow_chain(ir, sw.default, &handlers);
            let cases: Vec<TargetRef> = sw
                .cases
                .iter()
                .map(|&c| follow_chain(ir, c, &handlers))
                .collect();
            let ordered = cases.windows(2).all(|w| {
                w[0].instr_index().unwrap_or(u32::MAX) <= w[1].instr_index().unwrap_or(u32::MAX)
            });
            if ordered && (default != sw.default || cases != sw.cases) {
                retargeted = retargeted.saturating_add(1);
                sw.default = default;
                sw.cases = cases;
            }
        }
    }
    let threaded = if retargeted > 0 {
        rebuild(pool, ir, instrs, ir.exceptions.clone())?
    } else {
        ir.clone()
    };
    // Step 2: unconditional jump-to-next removal on the threaded IR.
    let remove: Vec<bool> = threaded
        .instrs
        .iter()
        .enumerate()
        .map(|(i, ins)| {
            is_unconditional_jump(ins)
                && ins.branch
                    == Some(TargetRef::Instr(
                        u32::try_from(i).unwrap_or(u32::MAX).saturating_add(1),
                    ))
        })
        .collect();
    let mut removed: u32 = 0;
    let mut skipped: Option<&'static str> = None;
    let final_ir = if remove.iter().any(|&r| r) {
        match remove_instructions(pool, &threaded, &remove)? {
            Removal::Removed(new_ir, n) => {
                removed = n;
                new_ir
            }
            Removal::Skipped(reason) => {
                skipped = Some(reason);
                threaded
            }
        }
    } else {
        threaded
    };
    Ok(PassOutcome {
        changed: retargeted + removed > 0,
        ir: final_ir,
        removed,
        retargeted,
        skipped,
    })
}

/// Run all stage 3 passes on one method to a fixpoint (bounded):
/// nop removal, jump simplification, dead-code removal, repeated
/// until a full cycle changes nothing. Each pass validates before and
/// after (via rebuild); an `Err` aborts the whole method transform
/// and the caller falls back to the untransformed IR.
pub fn optimize_method(
    pool: &ConstantPool,
    ir: &IrMethod,
) -> Result<(IrMethod, MethodStats), IrError> {
    optimize_method_with(pool, ir, PassSelection::ALL)
}

/// Like [`optimize_method`] with an explicit pass selection: only the
/// selected passes run (in pipeline order), so an unselected pass can
/// neither transform nor be reported as executed for this body.
pub fn optimize_method_with(
    pool: &ConstantPool,
    ir: &IrMethod,
    selection: PassSelection,
) -> Result<(IrMethod, MethodStats), IrError> {
    validate(ir)?;
    let mut cur = ir.clone();
    let mut stats = MethodStats::default();
    for _ in 0..MAX_CYCLES {
        let mut any = false;
        if selection.contains(OptimizePass::NopRemoval) {
            let nops = remove_nops(pool, &cur)?;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::NopRemoval);
            if nops.changed {
                stats.nops_removed = stats.nops_removed.saturating_add(nops.removed);
                cur = nops.ir;
                any = true;
            } else if let Some(reason) = nops.skipped {
                stats.passes_skipped = stats.passes_skipped.saturating_add(1);
                stats.skips.push(PassSkip {
                    pass: PASS_NOP_REMOVAL,
                    reason,
                });
            }
        }
        if selection.contains(OptimizePass::PurePop) {
            let pops = super::pure_pop::remove_pure_pops(pool, &cur)?;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::PurePop);
            if pops.changed {
                stats.pure_pops_removed = stats.pure_pops_removed.saturating_add(pops.removed / 2);
                cur = pops.ir;
                any = true;
            } else if let Some(reason) = pops.skipped {
                stats.passes_skipped = stats.passes_skipped.saturating_add(1);
                stats.skips.push(PassSkip {
                    pass: super::pure_pop::PASS_PURE_POP,
                    reason,
                });
            }
        }
        if selection.contains(OptimizePass::JumpSimplification) {
            let jumps = simplify_jumps(pool, &cur)?;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::JumpSimplification);
            if jumps.changed {
                stats.jumps_threaded = stats.jumps_threaded.saturating_add(jumps.retargeted);
                stats.jumps_removed = stats.jumps_removed.saturating_add(jumps.removed);
                cur = jumps.ir;
                any = true;
            }
            if let Some(reason) = jumps.skipped {
                stats.passes_skipped = stats.passes_skipped.saturating_add(1);
                stats.skips.push(PassSkip {
                    pass: PASS_JUMP_SIMPLIFICATION,
                    reason,
                });
            }
        }
        if selection.contains(OptimizePass::DeadCode) {
            let dead = remove_unreachable(pool, &cur)?;
            stats.ran_passes = stats.ran_passes.with(OptimizePass::DeadCode);
            if dead.changed {
                stats.dead_removed = stats.dead_removed.saturating_add(dead.removed);
                cur = dead.ir;
                any = true;
            } else if let Some(reason) = dead.skipped {
                stats.passes_skipped = stats.passes_skipped.saturating_add(1);
                stats.skips.push(PassSkip {
                    pass: PASS_DEAD_CODE,
                    reason,
                });
            }
        }
        if !any {
            break;
        }
    }
    Ok((cur, stats))
}
