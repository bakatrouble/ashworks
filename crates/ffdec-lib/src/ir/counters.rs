// SPDX-License-Identifier: LGPL-3.0-or-later
//! Process-wide IR/deobfuscator counters (FLEX-275 S3
//! perf evidence): cloned old items, symbolic-execution
//! path steps, converter entries, and production guard
//! trips (conversion budget / computed-size cap).
//! Always-on relaxed atomics (test hook:
//! `FFDEC_IR_COUNTERS=1` makes the CLI print a snapshot
//! at exit; tests use `snapshot`/`reset` directly).

use std::sync::atomic::{AtomicUsize, Ordering};

static CLONED_ITEMS: AtomicUsize = AtomicUsize::new(0);
static PATH_STEPS: AtomicUsize = AtomicUsize::new(0);
static CONVERSIONS: AtomicUsize = AtomicUsize::new(0);
static BUDGET_TRIPS: AtomicUsize = AtomicUsize::new(0);
static COMPUTED_SKIPS: AtomicUsize = AtomicUsize::new(0);

/// Counter snapshot.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counters {
    /// Old-item `clone_box` operations at hot sites
    /// (stack clones, getlocal computed clones, static
    /// substitution clones, register lookups).
    pub cloned_items: usize,
    /// Symbolic-execution steps (deobfuscator walk
    /// iterations + main translate-loop instructions).
    pub path_steps: usize,
    /// `convert_expr` entries (production + tests).
    pub conversions: usize,
    /// Production conversion-budget fallbacks.
    pub budget_trips: usize,
    /// Production computed-size guard skips.
    pub computed_skips: usize,
}

/// Adds `n` cloned old items.
pub fn add_cloned(n: usize) {
    CLONED_ITEMS.fetch_add(n, Ordering::Relaxed);
}

/// Adds one symbolic-execution path step.
pub fn add_path_step() {
    PATH_STEPS.fetch_add(1, Ordering::Relaxed);
}

/// Adds one converter entry.
pub fn add_conversion() {
    CONVERSIONS.fetch_add(1, Ordering::Relaxed);
}

/// Records one conversion-budget trip.
pub fn add_budget_trip() {
    BUDGET_TRIPS.fetch_add(1, Ordering::Relaxed);
}

/// Records one computed-size guard skip.
pub fn add_computed_skip() {
    COMPUTED_SKIPS.fetch_add(1, Ordering::Relaxed);
}

/// Reads all counters.
#[must_use]
pub fn snapshot() -> Counters {
    Counters {
        cloned_items: CLONED_ITEMS.load(Ordering::Relaxed),
        path_steps: PATH_STEPS.load(Ordering::Relaxed),
        conversions: CONVERSIONS.load(Ordering::Relaxed),
        budget_trips: BUDGET_TRIPS.load(Ordering::Relaxed),
        computed_skips: COMPUTED_SKIPS.load(Ordering::Relaxed),
    }
}

/// Zeroes all counters (tests; parallel test binaries
/// share the process, so counter asserts use deltas).
pub fn reset() {
    for counter in [
        &CLONED_ITEMS,
        &PATH_STEPS,
        &CONVERSIONS,
        &BUDGET_TRIPS,
        &COMPUTED_SKIPS,
    ] {
        counter.store(0, Ordering::Relaxed);
    }
}
