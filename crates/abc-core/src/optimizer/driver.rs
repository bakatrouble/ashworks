//! Per-body fixpoint driver and aggregate stats (moved from
//! `super::passes` for the layout cap; re-exported there so
//! `passes::optimize_method_with` / `passes::MethodStats` paths
//! hold).

use crate::constant_pool::ConstantPool;

use super::analysis::validate;
use super::ir::{IrError, IrMethod};
use super::passes::{
    PASS_DEAD_CODE, PASS_JUMP_SIMPLIFICATION, PASS_NOP_REMOVAL, PassSkip, remove_nops,
    remove_unreachable, simplify_jumps,
};
use super::selection::{OptimizePass, PassSelection};

const MAX_CYCLES: usize = 8;

impl Default for MethodStats {
    fn default() -> Self {
        Self {
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            pure_pops_removed: 0,
            const_folds: 0,
            const_branches: 0,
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
    /// Literal int patterns folded by const-fold.
    pub const_folds: u32,
    /// Literal branches simplified by const-branch.
    pub const_branches: u32,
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
            + self.const_folds
            + self.const_branches
            > 0
    }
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

/// One simplifying-pass step (const-fold / const-branch share this
/// shape): run when selected, add `simplified` to the pass's
/// counter on change, record engine skips otherwise. Returns
/// whether the body changed.
#[expect(
    clippy::too_many_arguments,
    reason = "one step needs the pool, body, stats, selection, pass identity, counter and pass fn"
)]
fn run_simplifying_pass(
    pool: &ConstantPool,
    cur: &mut IrMethod,
    stats: &mut MethodStats,
    selection: PassSelection,
    pass: OptimizePass,
    name: &'static str,
    counter: impl FnOnce(&mut MethodStats) -> &mut u32,
    run: fn(&ConstantPool, &IrMethod) -> Result<super::passes::PassOutcome, IrError>,
) -> Result<bool, IrError> {
    if !selection.contains(pass) {
        return Ok(false);
    }
    let outcome = run(pool, cur)?;
    stats.ran_passes = stats.ran_passes.with(pass);
    if outcome.changed {
        let count = counter(stats);
        *count = count.saturating_add(outcome.simplified);
        *cur = outcome.ir;
        return Ok(true);
    }
    if let Some(reason) = outcome.skipped {
        stats.passes_skipped = stats.passes_skipped.saturating_add(1);
        stats.skips.push(PassSkip { pass: name, reason });
    }
    Ok(false)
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
        any |= run_simplifying_pass(
            pool,
            &mut cur,
            &mut stats,
            selection,
            OptimizePass::ConstFold,
            super::const_fold::PASS_CONST_FOLD,
            |s: &mut MethodStats| &mut s.const_folds,
            super::const_fold::fold_constants,
        )?;
        any |= run_simplifying_pass(
            pool,
            &mut cur,
            &mut stats,
            selection,
            OptimizePass::ConstBranch,
            super::const_branch::PASS_CONST_BRANCH,
            |s: &mut MethodStats| &mut s.const_branches,
            super::const_branch::simplify_const_branches,
        )?;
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
