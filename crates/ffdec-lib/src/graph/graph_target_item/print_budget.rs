// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-thread print work counters (split of
//! `target_base` for the layout limit): cloned-item and
//! reachability-step counts behind the print budgets.

thread_local! {
    /// Cloned items on this thread (print
    /// budget): every item clone passes through
    /// `TargetBase::clone`, so this counts cloned nodes
    /// across all deep clones.
    pub(super) static CLONED_ITEMS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Reachability-walk steps on this thread (
    /// print budget): `hasPathTo`/`getReachableParts`
    /// add one unit per part visited.
    pub(super) static PATH_STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Cloned items on this thread (see `CLONED_ITEMS`).
#[must_use]
pub(crate) fn cloned_items() -> u64 {
    CLONED_ITEMS.with(std::cell::Cell::get)
}

/// Reachability steps on this thread (see `PATH_STEPS`).
#[must_use]
pub(crate) fn path_steps() -> u64 {
    PATH_STEPS.with(std::cell::Cell::get)
}

/// Adds reachability steps on this thread.
pub(crate) fn add_path_steps(n: u64) {
    PATH_STEPS.with(|c| c.set(c.get() + n));
}

/// Resets both work counters on this thread.
pub(crate) fn reset_work_counters() {
    CLONED_ITEMS.with(|c| c.set(0));
    PATH_STEPS.with(|c| c.set(0));
}
