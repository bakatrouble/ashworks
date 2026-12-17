//! `adobe.abc.GlobalOptimizer` — DELIBERATELY NOT PORTED (spike phase).
//!
//! This module is a flag plus a design record. See
//! `docs/workflow/spike-abc.md` § Optimizer for the full plan.
//!
//! ## What it is (Java, 9729 LOC + 20 support files)
//!
//! Whole-program ABC→ABC optimizer that runs under mxmlc `-optimize`
//! (default-on in real builds). Entry:
//! `GlobalOptimizer.optimize(raw_abc, filename, optimizer_configs,
//! import_filespecs)` (`GlobalOptimizer.java:3610`, `legacy_verifier=true`
//! default), plus a `main()` CLI (`-obscure_natives -no_c_gen
//! -preserve_method_names -legacy_verifier …`).
//!
//! Pipeline at a high level:
//! 1. Parse ABC into a CFG: `Block`/`Edge`/`Expr`/`Method`/`Handler` with
//!    `Symtab`/`Nsset`/`Namespace`/`Name`/`Typeref`/`Type`.
//! 2. `TypeAnalysis` — type/null/const lattice, SCCP-style branch
//!    simplification (incl. null-ness in the lattice).
//! 3. `CallGraph` + dataflow opts: dominator-based DVN/LVN, phi merging,
//!    `findpropstrict+getproperty → getlex` combining, `inc/declocal`
//!    normalization, dead-code + unused-cpool elimination, cpool frequency
//!    re-sort, `max_stack/max_regs/scope_depth` recalc, try/catch-aware
//!    scheduling (`stk_sched2`), then re-emit (`AbcWriter`).
//!
//! ## Why it stays off
//!
//! It rewrites method bodies and re-sorts the pool, so any behavioral or
//! encoding skew breaks byte-parity silently. Port stance (per
//! `docs/workflow/inventory-asc.md` §5): gate behind `-optimize`, ship with
//! it **off** until the plain codec has proven byte-parity; Ruffle has no
//! equivalent — hand-port when the time comes. Estimated size: ~10k LOC
//! Java → several weeks; needs the opcode table + verifier first.
//!
//! ## Stage 1–2 foundation (this module's `ir` submodule)
//!
//! `docs/workflow/optimizer-ir.md` is the supported-surface inventory.
//! `ir` decodes method bodies into an explicit CFG (basic blocks,
//! exception edges, stack/scope frames) and re-emits them with
//! recomputed offsets/headers.
//!
//! ## Stage 3 passes (this module's `passes` submodule)
//!
//! `docs/workflow/optimizer-passes.md` documents the conservative
//! passes: `nop` removal, redundant-jump simplification (threading +
//! unconditional jump-to-next removal; never conditional removal or
//! inversion), and unreachable-block elimination. Each pass validates
//! before/after and skips bodies it cannot prove safe. With
//! `enabled: true`, [`OptimizeConfig::optimize_reported`] runs the
//! passes per body with emit+verify all-or-nothing fallback, and
//! [`OptimizeReport`] counts only transformations in bodies that were
//! actually emitted. The default stays off (`from_mxmlc_flag` still
//! forces `enabled: false`) and compiler behavior is unchanged.
//!
//! ## Pure-pop elimination (explicit opt-in per-body pass)
//!
//! `docs/workflow/optimizer-passes.md` § Pure-pop elimination
//! documents the first reachable dead-expression step
//! ([`pure_pop::remove_pure_pops`]): a closed-list effect-free
//! producer (constant push / local load) immediately followed by
//! `pop` in the same reachable block is removed with full frames
//! rebuild. Selectable by name (`pure-pop`) only — never in
//! `PassSelection::ALL` — counted in
//! [`OptimizeReport::pure_pops_removed`].
//!
//! ## Constant folding / branches (explicit opt-in per-body passes)
//!
//! [`const_fold::fold_constants`] / [`const_branch::simplify_const_branches`]
//! fold literal int patterns and simplify literal branches under
//! closed-list proof obligations (see their module docs).
//! Selectable by name only, never in `PassSelection::ALL`.
//!
//! ## Stage 4 integration (opt-in reporting + pass selection)
//!
//! `docs/workflow/optimizer-stage4.md` documents the explicit
//! opt-in contract: [`OptimizeConfig`] carries a bounded
//! [`PassSelection`]; [`OptimizeReport`] truthfully separates
//! requested vs effective mode (`outcome`/`effective_mode()`),
//! selected vs executed vs applied passes, and bounded skip reasons
//! ([`OptimizeSkip`]). Unsupported input falls back to the input
//! bytes with an `Unavailable` outcome in the reported form; the
//! plain [`OptimizeConfig::optimize`] stays loud. The compiler
//! default remains off.
//!
//! ## Stage 5 tree shaking (reachability + conservative removal)
//!
//! `docs/workflow/optimizer-stage5.md` documents the root/hazard
//! model. [`reach::analyze`] proves classes unreachable only under
//! caller-supplied closed-world roots ([`file::optimize_abc_with_roots`]);
//! the `OptimizeConfig`/CLI path supplies no roots, so tree
//! shaking selected there is skipped with a recorded reason and
//! bytes stay unchanged. The pass is never in `PassSelection::ALL`.
//!
//! ## Stage 5b SWF reachability roots (movie plumbing)
//!
//! `docs/workflow/optimizer-stage5b.md` documents the
//! `mxmlc-cli` movie layer supplying SWF roots (document class,
//! `SymbolClass`, `ExportAssets`) through
//! [`OptimizeConfig::optimize_reported_with_roots`] — but only
//! when the whole movie is provably a closed world (single
//! merged ABC unit, no loader frame, no RSL/timeline/extra-frame
//! shapes); otherwise the bounded `NotClosed` reason is
//! reported and bytes stay unchanged. The report's
//! `tree_shaking_roots` field records which supply was used.
//!
//! ## Pool cleanup (opt-in whole-file pass)
//!
//! `docs/workflow/optimizer-passes.md` § Pool cleanup documents the
//! conservative constant-pool pass ([`pool_live::analyze`] +
//! `pool_apply::apply`): live indices computed over the whole ABC,
//! unreferenced entries dropped, every site remapped through
//! per-family maps. Runs after tree shaking and the per-body
//! passes; any unprovable site skips the whole file with a bounded
//! reason. Never in `PassSelection::ALL`.

pub mod analysis;
pub(crate) mod cfg;
pub mod const_branch;
pub mod const_fold;
pub mod decode;
pub(crate) mod driver;
pub mod emit;
pub mod file;
pub mod ir;
pub mod passes;
pub(crate) mod pipeline;
pub mod pool;
pub mod pool_apply;
pub mod pool_live;
pub mod pure_pop;
pub mod reach;
pub(crate) mod reach_delta;
pub(crate) mod reach_names;
pub(crate) mod reach_par;
pub(crate) mod reach_site;
pub mod report;
pub(crate) mod rewrite;
pub mod selection;
pub mod treeshake;

pub use analysis::{FrameAnalysis, FrameFacts};
pub use ir::{
    BasicBlock, CodePos, Edge, EdgeKind, FrameState, IrDebug, IrError, IrException, IrInstr,
    IrMethod, IrSwitch, TargetRef,
};

pub use selection::{OptimizePass, PassSelection, UnknownOptimizePass};

/// Optimizer switch. Default off (byte pass-through): the compiler
/// default stays off until the plan's rollout gates are met (see
/// `docs/workflow/optimizer-stage4.md`). `enabled: true` is an
/// explicit per-call opt-in with a bounded pass selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptimizeConfig {
    /// Master switch. Default `false` (byte pass-through); the
    /// historic compiler wiring (`from_mxmlc_flag`) still forces it off.
    pub enabled: bool,
    /// Passes to run when enabled (default: all stage 3 passes).
    pub passes: PassSelection,
    /// Worker cap for parallel per-body work: the pipeline
    /// (slice 17), per-body IR decode (slice 18),
    /// pool-cleanup per-body internals (slice 19) and
    /// tree-shaking reachability (slice 20); structured
    /// decode, hazard/bounds prelude, pool-cleanup analysis
    /// and whole-file verify stay serial. `1` (default)
    /// keeps the exact serial order/code path, mirroring
    /// `MergeOptions::jobs`.
    pub jobs: usize,
}

impl Default for OptimizeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            passes: PassSelection::ALL,
            jobs: 1,
        }
    }
}

impl OptimizeConfig {
    /// Config with every stage 3 pass selected.
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            passes: PassSelection::ALL,
            jobs: 1,
        }
    }

    /// Enabled config running exactly `selection` (may be empty;
    /// an empty selection is reported as unavailable, see
    /// [`OptimizeReport`]).
    #[must_use]
    pub fn with_passes(selection: PassSelection) -> Self {
        Self {
            enabled: true,
            passes: selection,
            jobs: 1,
        }
    }

    /// Enabled config running only `pass`.
    #[must_use]
    pub fn only(pass: OptimizePass) -> Self {
        Self::with_passes(PassSelection::only(pass))
    }

    /// Wire the resolved `mxmlc` `-compiler.optimize` flag to the optimizer
    /// switch. Java defaults this flag **on** (`flex-config` keeps that
    /// default for resolution parity), so the *resolved* value cannot
    /// distinguish an explicit CLI request from the shipped default —
    /// enabling ABC passes from it would change default compiler
    /// output. This helper therefore still returns `enabled: false`
    /// (all passes selected, none effective) and records the request
    /// only via the `requested` return. Callers that need the stage 4
    /// opt-in use an explicit request (CLI `-optimizer.optimize`),
    /// never the resolved historic flag (see the stage 4 doc).
    ///
    /// Returns `(effective_config, requested)`.
    #[must_use]
    pub fn from_mxmlc_flag(requested: bool) -> (Self, bool) {
        (Self::default(), requested)
    }

    /// Pass-through while disabled. When `enabled`, runs the selected
    /// passes (decode→transform→emit→verify per body, falling back
    /// whole-body to the untransformed IR when a candidate fails).
    /// A requested-but-unavailable optimization (unsupported input or
    /// an empty selection) is a loud error here — use
    /// [`Self::optimize_reported`] for the forgiving reported form
    /// that returns the input bytes with an `Unavailable` report.
    pub fn optimize(&self, abc: &[u8]) -> Result<Vec<u8>, crate::reader::Error> {
        if !self.enabled {
            return Ok(abc.to_vec());
        }
        let (bytes, report) = self
            .optimize_reported(abc)
            .map_err(|e| crate::reader::Error::InvalidData(e.to_string()))?;
        if report.outcome == OptimizeOutcome::Unavailable {
            let reason = report
                .skipped
                .first()
                .map_or_else(|| "optimizer unavailable".to_string(), ToString::to_string);
            return Err(crate::reader::Error::InvalidData(reason));
        }
        Ok(bytes)
    }

    /// Reported form of [`Self::optimize`] (stage 4 contract, see
    /// `docs/workflow/optimizer-stage4.md`): never presents a
    /// requested-but-unavailable optimizer as success.
    ///
    /// - Disabled: input bytes unchanged, `NotRequested` report.
    /// - Enabled with an empty selection, or input the IR cannot
    ///   decode/emit (unsupported opcodes, malformed ABC): input
    ///   bytes unchanged plus an `Unavailable` report naming the
    ///   reason — never partial or invalid transformed bytes.
    /// - Enabled and ran: verified transformed bytes when a pass
    ///   transformation survived emit+verify (`Applied`), else the
    ///   *original* input bytes (`RanUnchanged`) so an optimizer-on
    ///   run that fires nothing is byte-identical to optimizer-off.
    ///
    /// The report counts only transformations in bodies that were
    /// emitted after verification (see [`OptimizeReport`]).
    pub fn optimize_reported(&self, abc: &[u8]) -> Result<(Vec<u8>, OptimizeReport), IrError> {
        self.optimize_reported_with_roots(abc, &TreeShakeRoots::Unknown)
    }

    /// Loud form of [`Self::optimize_reported_with_roots`] with
    /// caller-supplied stage 5b tree-shaking roots (see
    /// [`Self::optimize`]).
    pub fn optimize_with_roots(
        &self,
        abc: &[u8],
        roots: &TreeShakeRoots,
    ) -> Result<Vec<u8>, crate::reader::Error> {
        if !self.enabled {
            return Ok(abc.to_vec());
        }
        let (bytes, report) = self
            .optimize_reported_with_roots(abc, roots)
            .map_err(|e| crate::reader::Error::InvalidData(e.to_string()))?;
        if report.outcome == OptimizeOutcome::Unavailable {
            let reason = report
                .skipped
                .first()
                .map_or_else(|| "optimizer unavailable".to_string(), ToString::to_string);
            return Err(crate::reader::Error::InvalidData(reason));
        }
        Ok(bytes)
    }

    /// [`Self::optimize_reported`] plus the stage 5/5b tree-shaking
    /// root supply: `TreeShakeRoots::Closed(..)` is the caller's
    /// closed-world assertion for this ABC (for the CLI/movie path:
    /// the SWF roots extracted in `mxmlc-cli`'s
    /// `movie::optroots`), `Unknown` keeps the stage 5 no-roots
    /// skip, and `NotClosed(reason)` records the bounded
    /// not-a-closed-world reason. The report's
    /// `tree_shaking_roots` field mirrors what was actually used.
    pub fn optimize_reported_with_roots(
        &self,
        abc: &[u8],
        roots: &TreeShakeRoots,
    ) -> Result<(Vec<u8>, OptimizeReport), IrError> {
        let tree_shaking_selected = self.enabled && self.passes.contains(OptimizePass::TreeShaking);
        let mut report = OptimizeReport {
            requested: self.enabled,
            outcome: if self.enabled {
                OptimizeOutcome::Unavailable
            } else {
                OptimizeOutcome::NotRequested
            },
            selected_passes: if self.enabled {
                self.passes.names()
            } else {
                Vec::new()
            },
            executed_passes: Vec::new(),
            skipped: Vec::new(),
            applied_transforms: false,
            bodies: 0,
            transformed_bodies: 0,
            skipped_bodies: 0,
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            pure_pops_removed: 0,
            const_folds: 0,
            const_branches: 0,
            classes_removed: 0,
            methods_removed: 0,
            pool_entries_removed: 0,
            tree_shaking_roots: if tree_shaking_selected {
                match roots {
                    TreeShakeRoots::NotSelected => TreeShakeRoots::Unknown,
                    other => other.clone(),
                }
            } else {
                TreeShakeRoots::NotSelected
            },
            bytes_in: abc.len(),
            bytes_out: abc.len(),
        };
        if !self.enabled {
            return Ok((abc.to_vec(), report));
        }
        if self.passes.is_empty() {
            report.skipped.push(OptimizeSkip::NoPassesSelected);
            return Ok((abc.to_vec(), report));
        }
        let (bytes, stats) =
            match file::optimize_abc_with_root_set_jobs(abc, self.passes, roots, self.jobs) {
                Ok(pair) => pair,
                Err(error) => {
                    // Unsupported-input policy (stage 4): fall back to the
                    // unoptimized input with an explicit reason. The
                    // plain `optimize()` above turns this outcome back
                    // into a loud error.
                    report.skipped.push(OptimizeSkip::UnsupportedInput {
                        reason: error.to_string(),
                    });
                    return Ok((abc.to_vec(), report));
                }
            };
        let changed = stats.any_change();
        report.executed_passes = stats.ran_passes.names();
        report.skipped = stats.skips;
        report.bodies = stats.bodies as usize;
        report.transformed_bodies = stats.transformed_bodies as usize;
        report.skipped_bodies = stats.skipped_bodies as usize;
        report.nops_removed = stats.nops_removed;
        report.jumps_threaded = stats.jumps_threaded;
        report.jumps_removed = stats.jumps_removed;
        report.dead_removed = stats.dead_removed;
        report.pure_pops_removed = stats.pure_pops_removed;
        report.const_folds = stats.const_folds;
        report.const_branches = stats.const_branches;
        report.classes_removed = stats.classes_removed;
        report.methods_removed = stats.methods_removed;
        report.pool_entries_removed = stats.pool_entries_removed;
        if tree_shaking_selected {
            report.tree_shaking_roots = stats.tree_shaking_roots;
        }
        if changed {
            report.outcome = OptimizeOutcome::Applied;
            report.applied_transforms = true;
            report.bytes_out = bytes.len();
            Ok((bytes, report))
        } else {
            report.outcome = OptimizeOutcome::RanUnchanged;
            Ok((abc.to_vec(), report))
        }
    }
}

pub use report::{EffectiveMode, OptimizeOutcome, OptimizeReport, OptimizeSkip, TreeShakeRoots};
