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

pub mod analysis;
pub(crate) mod cfg;
pub mod decode;
pub mod emit;
pub mod file;
pub mod ir;
pub mod passes;
pub(crate) mod rewrite;

pub use analysis::{FrameAnalysis, FrameFacts};
pub use ir::{
    BasicBlock, CodePos, Edge, EdgeKind, FrameState, IrDebug, IrError, IrException, IrInstr,
    IrMethod, IrSwitch, TargetRef,
};

/// Optimizer switch. Default off; flipping it on is a compile-time decision
/// until the optimizer exists — calling `optimize` while disabled returns
/// the input unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptimizeConfig {
    /// Master switch. Default `false` (byte pass-through); the
    /// compiler wiring (`from_mxmlc_flag`) still forces it off.
    pub enabled: bool,
}

impl OptimizeConfig {
    /// Wire the resolved `mxmlc` `-compiler.optimize` flag to the optimizer
    /// switch. Java defaults this flag **on** (`flex-config` keeps that
    /// default for resolution parity), but the Rust optimizer is not ported
    /// yet, so this always returns `enabled: false` — the request is
    /// recorded only via the `requested` return next to it.
    ///
    /// Returns `(effective_config, requested)`: `requested` is what the user
    /// asked for, `effective_config.enabled` is always `false` until the
    /// flip-on criteria in `docs/workflow/plan-optimizer-locales.md` §1
    /// are met.
    #[must_use]
    pub fn from_mxmlc_flag(requested: bool) -> (Self, bool) {
        (Self { enabled: false }, requested)
    }

    /// Pass-through while disabled. When `enabled`, runs the stage 3
    /// passes (decode→transform→emit→verify per body, falling back
    /// whole-body to the untransformed IR when a candidate fails);
    /// bodies the IR refuses are a loud error, never silent output.
    pub fn optimize(&self, abc: &[u8]) -> Result<Vec<u8>, crate::reader::Error> {
        if self.enabled {
            return self
                .optimize_reported(abc)
                .map(|(bytes, _)| bytes)
                .map_err(|e| crate::reader::Error::InvalidData(e.to_string()));
        }
        Ok(abc.to_vec())
    }

    /// Reported form of [`Self::optimize`]: the report counts only
    /// transformations in bodies that were emitted after verification
    /// (see [`OptimizeReport`]).
    pub fn optimize_reported(&self, abc: &[u8]) -> Result<(Vec<u8>, OptimizeReport), IrError> {
        if !self.enabled {
            return Ok((
                abc.to_vec(),
                OptimizeReport {
                    requested: false,
                    applied_transforms: false,
                    bodies: 0,
                    skipped_bodies: 0,
                    nops_removed: 0,
                    jumps_threaded: 0,
                    jumps_removed: 0,
                    dead_removed: 0,
                    bytes_in: abc.len(),
                    bytes_out: abc.len(),
                },
            ));
        }
        let (bytes, stats) = file::optimize_abc(abc)?;
        Ok((
            bytes.clone(),
            OptimizeReport {
                requested: true,
                applied_transforms: stats.any_change(),
                bodies: stats.bodies as usize,
                skipped_bodies: stats.skipped_bodies as usize,
                nops_removed: stats.nops_removed,
                jumps_threaded: stats.jumps_threaded,
                jumps_removed: stats.jumps_removed,
                dead_removed: stats.dead_removed,
                bytes_in: abc.len(),
                bytes_out: bytes.len(),
            },
        ))
    }
}

/// Outcome record for [`OptimizeConfig::optimize_reported`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptimizeReport {
    /// The caller explicitly opted in (`enabled: true`).
    pub requested: bool,
    /// True only when at least one pass transformation survived
    /// emit+verify into the returned bytes.
    pub applied_transforms: bool,
    /// Method bodies carried through the IR (`0` when pass-through).
    pub bodies: usize,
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
    pub bytes_in: usize,
    pub bytes_out: usize,
}

impl OptimizeReport {
    /// Names of passes that contributed at least one verified
    /// transformation, in pipeline order.
    #[must_use]
    pub fn applied_pass_names(&self) -> &'static [&'static str] {
        match (
            self.nops_removed > 0,
            self.jumps_threaded > 0 || self.jumps_removed > 0,
            self.dead_removed > 0,
        ) {
            (false, false, false) => &[],
            (true, false, false) => &[passes::PASS_NOP_REMOVAL],
            (false, true, false) => &[passes::PASS_JUMP_SIMPLIFICATION],
            (false, false, true) => &[passes::PASS_DEAD_CODE],
            (true, true, false) => &[passes::PASS_NOP_REMOVAL, passes::PASS_JUMP_SIMPLIFICATION],
            (true, false, true) => &[passes::PASS_NOP_REMOVAL, passes::PASS_DEAD_CODE],
            (false, true, true) => &[passes::PASS_JUMP_SIMPLIFICATION, passes::PASS_DEAD_CODE],
            (true, true, true) => &[
                passes::PASS_NOP_REMOVAL,
                passes::PASS_JUMP_SIMPLIFICATION,
                passes::PASS_DEAD_CODE,
            ],
        }
    }
}
