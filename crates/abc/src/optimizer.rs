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

/// Optimizer switch. Default off; flipping it on is a compile-time decision
/// until the optimizer exists — calling `optimize` while disabled returns
/// the input unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptimizeConfig {
    /// Master switch. Always `false` in the spike: there is nothing behind it.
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

    /// Pass-through while disabled. Returns an error if `enabled`, so no
    /// caller can silently believe optimized output exists.
    pub fn optimize(&self, abc: &[u8]) -> Result<Vec<u8>, crate::reader::Error> {
        if self.enabled {
            return Err(crate::reader::Error::InvalidData(
                "GlobalOptimizer is not ported yet (design doc only)".into(),
            ));
        }
        Ok(abc.to_vec())
    }
}
