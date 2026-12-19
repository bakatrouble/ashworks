//! Port-only `-jobs[=<n>]` / `--jobs[=<n>]` / `-j[=<n>]` worker-count
//! switch (compile-pipeline parallelization, FLEX-1; see
//! `docs/workflow/parallelize.md`). Java `mxmlc` has no such flag —
//! like `--check`, this is a port extension and intentionally absent
//! from the reference help texts.
//!
//! The setting definition itself lives on the derive group
//! (`config_args::compiler::Compiler::jobs`, the single definition
//! since FLEX-152 slice 2); the value semantics (bare-flag `auto`
//! sentinel, resolved worker count, reference-shaped validation)
//! live in `flex_cli_kit::flags` since FLEX-302 — this module
//! re-exports them under the historical names and keeps the
//! `MxmlcArgs` accessor. Semantics: absent = `1` (the exact
//! serial baseline); a bare flag = `available_parallelism`;
//! `-jobs=<n>` in `1..=1024` (explicit `auto` accepted). Results
//! must be identical for every value: the count only changes
//! how much independent work runs concurrently, never
//! collection order.

pub(crate) use flex_cli_kit::flags::{effective_jobs_value, jobs_error};

use super::config_args::mxmlc_args::MxmlcArgs;

impl MxmlcArgs {
    /// Effective `-jobs` worker count (delegates to the `Compiler`
    /// group accessor where the definition lives).
    pub(crate) fn effective_jobs(&self) -> usize {
        self.compiler.effective_jobs()
    }
}
