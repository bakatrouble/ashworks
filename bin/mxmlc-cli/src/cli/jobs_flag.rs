//! Port-only `-jobs[=<n>]` / `--jobs[=<n>]` / `-j[=<n>]` worker-count
//! switch (compile-pipeline parallelization, FLEX-1; see
//! `docs/workflow/parallelize.md`). Java `mxmlc` has no such flag —
//! like `--check`, this is a port extension and intentionally absent
//! from the reference help texts.
//!
//! The setting definition itself lives on the derive group
//! (`config_args::compiler::Compiler::jobs`, the single definition
//! since FLEX-152 slice 2); this module owns only the value
//! semantics that sit around it: the bare-flag `auto` sentinel, the
//! resolved worker count, and reference-shaped validation.
//!
//! Semantics: absent = `1` (the exact serial baseline); a bare flag
//! (`-jobs`, `--jobs`, `-j`) = `std::thread::available_parallelism`;
//! `-jobs=<n>` = `n` workers (an explicit `auto` is accepted as the
//! bare-flag sentinel). Any other value must be an integer in
//! `1..=1024`; validation rejects it in the reference
//! `command line: Error: variable jobs specifies illegal value
//! '<raw>'` form. Results must be identical for every value:
//! the count only changes how much independent work runs
//! concurrently, never collection order.

use super::config_args::mxmlc_args::MxmlcArgs;

/// Bare-flag sentinel (`default_missing = "auto"` on the derive
/// field): resolve to the machine's available parallelism at the
/// point of use.
pub(crate) const AUTO_JOBS: &str = "auto";

/// Largest accepted explicit worker count.
const MAX_JOBS: i64 = 1024;

/// Reference-shaped validation body for an illegal explicit value
/// (`None` when valid, including the bare-flag `auto` sentinel).
pub(crate) fn jobs_error(raw: &str) -> Option<String> {
    if raw == AUTO_JOBS {
        return None;
    }
    let ok = raw
        .trim()
        .parse::<i64>()
        .is_ok_and(|v| (1..=MAX_JOBS).contains(&v));
    if ok {
        None
    } else {
        Some(format!("variable jobs specifies illegal value '{raw}'"))
    }
}

/// Resolve a raw `-jobs` value to a worker count (see module doc).
pub(crate) fn effective_jobs_value(raw: Option<&str>) -> usize {
    match raw {
        None => 1,
        Some(AUTO_JOBS) => match std::thread::available_parallelism() {
            Ok(n) => n.get(),
            Err(_) => 1,
        },
        Some(text) => text.trim().parse::<usize>().unwrap_or(1).max(1),
    }
}

impl MxmlcArgs {
    /// Effective `-jobs` worker count (delegates to the `Compiler`
    /// group accessor where the definition lives).
    pub(crate) fn effective_jobs(&self) -> usize {
        self.compiler.effective_jobs()
    }
}
