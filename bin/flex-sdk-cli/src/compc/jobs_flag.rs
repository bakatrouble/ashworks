//! Port-only `-jobs[=<n>]` / `--jobs[=<n>]` / `-j[=<n>]` worker-count
//! switch (compile-pipeline parallelization, FLEX-1; see
//! `docs/workflow/parallelize.md`). Java `compc` has no such variable
//! — the launcher table in `crate::compc::args::JAVA_LONG_FLAGS`
//! (transcribed from the reference `compc` spellings) lists none —
//! so this follows the `mxmlc` port-only precedent exactly: like
//! `mxmlc-cli`'s `-jobs`, it is absent from the reference help texts
//! by design.
//!
//! The setting definition itself lives on the derive group
//! (`config_args::toggles::Toggles::jobs`, the single definition;
//! compc has no `Compiler` group, and `Toggles` is its
//! compiler-toggle home — the same driver-knob placement as
//! `mxmlc`'s `Compiler::jobs`); the value semantics (bare-flag
//! `auto` sentinel, resolved worker count, reference-shaped
//! validation) live in `flex_cli_kit::flags` since FLEX-302 —
//! this module re-exports them under the historical names and
//! keeps the `CompcArgs` accessor. Semantics: absent = `1`
//! (the exact serial baseline); a bare flag =
//! `available_parallelism`; `-jobs=<n>` in `1..=1024`
//! (explicit `auto` accepted). Results must be identical for
//! every value: the count only changes how much independent
//! work runs concurrently, never collection order.

pub(crate) use flex_cli_kit::flags::{effective_jobs_value, jobs_error};

use crate::compc::args::CompcArgs;

impl CompcArgs {
    /// Effective `-jobs` worker count (delegates to the shared
    /// value resolution in `flex_cli_kit::flags`; the definition
    /// lives on the `Toggles` derive group).
    #[must_use]
    pub fn effective_jobs(&self) -> usize {
        effective_jobs_value(self.jobs.as_deref())
    }
}
