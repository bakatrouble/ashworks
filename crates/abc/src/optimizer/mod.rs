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

pub mod analysis;
pub(crate) mod cfg;
pub mod decode;
pub mod emit;
pub mod file;
pub mod ir;
pub mod passes;
pub mod reach;
pub(crate) mod reach_names;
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
}

impl Default for OptimizeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            passes: PassSelection::ALL,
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
            classes_removed: 0,
            methods_removed: 0,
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
        let (bytes, stats) = match file::optimize_abc_with(abc, self.passes) {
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
        report.classes_removed = stats.classes_removed;
        report.methods_removed = stats.methods_removed;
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

pub use report::{EffectiveMode, OptimizeOutcome, OptimizeSkip};

/// Outcome record for [`OptimizeConfig::optimize_reported`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptimizeReport {
    /// The caller explicitly opted in (`enabled: true`).
    pub requested: bool,
    /// Stage 4 outcome (see [`OptimizeOutcome`]); `Unavailable` is
    /// never a success claim.
    pub outcome: OptimizeOutcome,
    /// Selected pass names in pipeline order (empty when not
    /// requested).
    pub selected_passes: Vec<&'static str>,
    /// Selected passes that ran to completion on at least one body,
    /// in pipeline order (empty when nothing ran).
    pub executed_passes: Vec<&'static str>,
    /// Bounded distinct skip reasons (see [`OptimizeSkip`]; capped
    /// in `file::MAX_REPORTED_SKIPS`, counters stay exact).
    pub skipped: Vec<OptimizeSkip>,
    /// True only when at least one pass transformation survived
    /// emit+verify into the returned bytes.
    pub applied_transforms: bool,
    /// Method bodies carried through the IR (`0` when pass-through
    /// or unavailable).
    pub bodies: usize,
    /// Bodies whose transformed IR was emitted (verified).
    pub transformed_bodies: usize,
    /// Bodies where a pass skipped or a transformed candidate fell
    /// back to the untransformed IR.
    pub skipped_bodies: usize,
    /// `nop` instructions removed (verified, emitted bodies only).
    pub nops_removed: u32,
    /// Branch/switch targets retargeted through jump chains.
    pub jumps_threaded: u32,
    /// Unconditional jump-to-next instructions removed.
    pub jumps_removed: u32,
    /// Unreachable instructions removed.
    pub dead_removed: u32,
    /// Classes removed by tree shaking (stage 5; only counted when
    /// the shaken file verified and was emitted). Always `0` on the
    /// `OptimizeConfig` path (no closed-world roots there).
    pub classes_removed: u32,
    /// Methods removed by the tree-shaking cascade (stage 5).
    pub methods_removed: u32,
    pub bytes_in: usize,
    pub bytes_out: usize,
}

impl OptimizeReport {
    /// Effective mode: `Off` (not requested), `On` (the optimizer
    /// ran — with or without changes), or `Unavailable` (requested
    /// but could not run; see `skipped`).
    #[must_use]
    pub fn effective_mode(&self) -> EffectiveMode {
        match self.outcome {
            OptimizeOutcome::NotRequested => EffectiveMode::Off,
            OptimizeOutcome::Applied | OptimizeOutcome::RanUnchanged => EffectiveMode::On,
            OptimizeOutcome::Unavailable => EffectiveMode::Unavailable,
        }
    }

    /// Output size minus input size: negative when the output shrank.
    /// Quality signal only, never a correctness claim.
    #[must_use]
    pub fn size_delta(&self) -> i64 {
        i64::try_from(self.bytes_out).unwrap_or(i64::MAX)
            - i64::try_from(self.bytes_in).unwrap_or(i64::MAX)
    }

    /// Names of passes that contributed at least one verified
    /// transformation, in pipeline order.
    #[must_use]
    pub fn applied_pass_names(&self) -> &'static [&'static str] {
        const N: &str = passes::PASS_NOP_REMOVAL;
        const J: &str = passes::PASS_JUMP_SIMPLIFICATION;
        const D: &str = passes::PASS_DEAD_CODE;
        const T: &str = passes::PASS_TREE_SHAKING;
        match (
            self.nops_removed > 0,
            self.jumps_threaded > 0 || self.jumps_removed > 0,
            self.dead_removed > 0,
            self.classes_removed > 0,
        ) {
            (false, false, false, false) => &[],
            (true, false, false, false) => &[N],
            (false, true, false, false) => &[J],
            (false, false, true, false) => &[D],
            (false, false, false, true) => &[T],
            (true, true, false, false) => &[N, J],
            (true, false, true, false) => &[N, D],
            (true, false, false, true) => &[N, T],
            (false, true, true, false) => &[J, D],
            (false, true, false, true) => &[J, T],
            (false, false, true, true) => &[D, T],
            (true, true, true, false) => &[N, J, D],
            (true, true, false, true) => &[N, J, T],
            (true, false, true, true) => &[N, D, T],
            (false, true, true, true) => &[J, D, T],
            (true, true, true, true) => &[N, J, D, T],
        }
    }
}
