//! `link_report::why_linked::diff`: size-delta between two
//! [`super::WhyLinkedReport`]s (before → after).
//!
//! The delta is computed over why-linked analyses, not raw
//! `LinkReport`s: roots, reachability, and package grouping are
//! already resolved by [`super::analyze_why_linked`] (callers analyse
//! both sides with the same roots), so this module is a pure,
//! deterministic comparison — name-sorted rows, only actual changes
//! listed, absent sides read as zero. A script counts as changed
//! only when its `size` or `optimized_size` moved; a root counts
//! when its reachable count/sizes or exclusive size moved; a package
//! likewise. Pure edge rewiring with identical sizes therefore
//! yields no script rows (root/package rows still surface any
//! attribution change they cause).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::{WhyLinkedEntry, WhyLinkedPackage, WhyLinkedReport, WhyLinkedRoot};

/// Whether a script/root/package row exists only after (`Added`),
/// only before (`Removed`), or on both sides with a moved value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyLinkedDeltaKind {
    /// Present only in the after report.
    Added,
    /// Present only in the before report.
    Removed,
    /// Present in both, with changed size figures.
    Changed,
}

impl WhyLinkedDeltaKind {
    fn label(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Changed => "changed",
        }
    }
}

/// One script's size movement (absent side reads as 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedScriptDelta {
    /// Script name.
    pub name: String,
    /// Added / removed / resized (in `optimized_size` only counts).
    pub kind: WhyLinkedDeltaKind,
    /// `size` before (0 when added).
    pub before_size: u64,
    /// `size` after (0 when removed).
    pub after_size: u64,
    /// `after_size - before_size`.
    pub size_delta: i64,
    /// `optimized_size` before (0 when added).
    pub before_optimized_size: u64,
    /// `optimized_size` after (0 when removed).
    pub after_optimized_size: u64,
    /// `after_optimized_size - before_optimized_size`.
    pub optimized_delta: i64,
}

/// One root's attribution movement (reachable + exclusive sizes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedRootDelta {
    /// Root script name.
    pub root: String,
    /// Added / removed / changed attribution.
    pub kind: WhyLinkedDeltaKind,
    /// Reachable script count before/after and their difference.
    pub before_scripts: usize,
    /// Reachable script count after.
    pub after_scripts: usize,
    /// `after_scripts - before_scripts`.
    pub scripts_delta: i64,
    /// Reachable `size` before/after and their difference.
    pub before_size: u64,
    /// Reachable `size` after.
    pub after_size: u64,
    /// `after_size - before_size`.
    pub size_delta: i64,
    /// Exclusive `size` before/after and their difference.
    pub before_exclusive_size: u64,
    /// Exclusive `size` after.
    pub after_exclusive_size: u64,
    /// `after_exclusive_size - before_exclusive_size`.
    pub exclusive_delta: i64,
}

/// One package's rollup movement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyLinkedPackageDelta {
    /// Package name (empty = default package).
    pub package: String,
    /// Added / removed / changed rollup.
    pub kind: WhyLinkedDeltaKind,
    /// Script count before/after and their difference.
    pub before_scripts: usize,
    /// Script count after.
    pub after_scripts: usize,
    /// `after_scripts - before_scripts`.
    pub scripts_delta: i64,
    /// `size` before/after and their difference.
    pub before_size: u64,
    /// `size` after.
    pub after_size: u64,
    /// `after_size - before_size`.
    pub size_delta: i64,
    /// `optimized_size` before/after and their difference.
    pub before_optimized_size: u64,
    /// `optimized_size` after.
    pub after_optimized_size: u64,
    /// `after_optimized_size - before_optimized_size`.
    pub optimized_delta: i64,
}

/// Whole-report size delta (before → after), changed rows only,
/// each list sorted by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WhyLinkedDelta {
    /// Scripts added, removed, or resized.
    pub scripts: Vec<WhyLinkedScriptDelta>,
    /// Roots whose attribution moved.
    pub roots: Vec<WhyLinkedRootDelta>,
    /// Packages whose rollup moved.
    pub packages: Vec<WhyLinkedPackageDelta>,
    /// Total `size` before/after and their difference.
    pub before_total_size: u64,
    /// Total `size` after.
    pub after_total_size: u64,
    /// `after_total_size - before_total_size` (the sum of the
    /// per-script `size_delta`s when both reports are consistent).
    pub total_size_delta: i64,
    /// Total `optimized_size` before/after and their difference.
    pub before_total_optimized_size: u64,
    /// Total `optimized_size` after.
    pub after_total_optimized_size: u64,
    /// `after_total_optimized_size - before_total_optimized_size`.
    pub total_optimized_delta: i64,
    /// `true` when nothing moved: no script/root/package rows and
    /// equal totals.
    pub equal: bool,
}

fn delta(after: u64, before: u64) -> i64 {
    // ABC byte sizes sit far below i64::MAX in any linkable report;
    // saturate rather than overflow on hand-built extremes.
    let is_big = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
    is_big(after).saturating_sub(is_big(before))
}

fn count_delta(after: usize, before: usize) -> i64 {
    delta(after as u64, before as u64)
}

fn script_row(
    name: &str,
    before: Option<&WhyLinkedEntry>,
    after: Option<&WhyLinkedEntry>,
) -> Option<WhyLinkedScriptDelta> {
    let (before_size, before_opt) = before.map_or((0, 0), |e| (e.size, e.optimized_size));
    let (after_size, after_opt) = after.map_or((0, 0), |e| (e.size, e.optimized_size));
    let kind = match (before, after) {
        (None, Some(_)) => WhyLinkedDeltaKind::Added,
        (Some(_), None) => WhyLinkedDeltaKind::Removed,
        (Some(_), Some(_)) if before_size != after_size || before_opt != after_opt => {
            WhyLinkedDeltaKind::Changed
        }
        _ => return None,
    };
    Some(WhyLinkedScriptDelta {
        name: name.to_string(),
        kind,
        before_size,
        after_size,
        size_delta: delta(after_size, before_size),
        before_optimized_size: before_opt,
        after_optimized_size: after_opt,
        optimized_delta: delta(after_opt, before_opt),
    })
}

fn root_row(
    name: &str,
    before: Option<&WhyLinkedRoot>,
    after: Option<&WhyLinkedRoot>,
) -> Option<WhyLinkedRootDelta> {
    let (b_scripts, b_size, b_exclusive) =
        before.map_or((0, 0, 0), |r| (r.scripts, r.size, r.exclusive_size));
    let (a_scripts, a_size, a_exclusive) =
        after.map_or((0, 0, 0), |r| (r.scripts, r.size, r.exclusive_size));
    let kind = match (before, after) {
        (None, Some(_)) => WhyLinkedDeltaKind::Added,
        (Some(_), None) => WhyLinkedDeltaKind::Removed,
        (Some(_), Some(_))
            if b_scripts != a_scripts || b_size != a_size || b_exclusive != a_exclusive =>
        {
            WhyLinkedDeltaKind::Changed
        }
        _ => return None,
    };
    Some(WhyLinkedRootDelta {
        root: name.to_string(),
        kind,
        before_scripts: b_scripts,
        after_scripts: a_scripts,
        scripts_delta: count_delta(a_scripts, b_scripts),
        before_size: b_size,
        after_size: a_size,
        size_delta: delta(a_size, b_size),
        before_exclusive_size: b_exclusive,
        after_exclusive_size: a_exclusive,
        exclusive_delta: delta(a_exclusive, b_exclusive),
    })
}

fn package_row(
    name: &str,
    before: Option<&WhyLinkedPackage>,
    after: Option<&WhyLinkedPackage>,
) -> Option<WhyLinkedPackageDelta> {
    let (b_scripts, b_size, b_opt) =
        before.map_or((0, 0, 0), |p| (p.scripts, p.size, p.optimized_size));
    let (a_scripts, a_size, a_opt) =
        after.map_or((0, 0, 0), |p| (p.scripts, p.size, p.optimized_size));
    let kind = match (before, after) {
        (None, Some(_)) => WhyLinkedDeltaKind::Added,
        (Some(_), None) => WhyLinkedDeltaKind::Removed,
        (Some(_), Some(_)) if b_scripts != a_scripts || b_size != a_size || b_opt != a_opt => {
            WhyLinkedDeltaKind::Changed
        }
        _ => return None,
    };
    Some(WhyLinkedPackageDelta {
        package: name.to_string(),
        kind,
        before_scripts: b_scripts,
        after_scripts: a_scripts,
        scripts_delta: count_delta(a_scripts, b_scripts),
        before_size: b_size,
        after_size: a_size,
        size_delta: delta(a_size, b_size),
        before_optimized_size: b_opt,
        after_optimized_size: a_opt,
        optimized_delta: delta(a_opt, b_opt),
    })
}

fn keyed<'a, T>(rows: &'a [T], key: impl Fn(&'a T) -> &'a str) -> BTreeMap<&'a str, &'a T> {
    rows.iter().map(|row| (key(row), row)).collect()
}

/// Delta between two why-linked analyses (before → after). Both
/// sides should come from [`super::analyze_why_linked`] with the
/// same roots for the root rows to line up name-for-name; with
/// inferred roots each side infers its own (the usual CLI case).
#[must_use]
pub fn diff_why_linked(before: &WhyLinkedReport, after: &WhyLinkedReport) -> WhyLinkedDelta {
    let before_scripts = keyed(&before.entries, |e| e.name.as_str());
    let after_scripts = keyed(&after.entries, |e| e.name.as_str());
    let names: std::collections::BTreeSet<&str> = before_scripts
        .keys()
        .chain(after_scripts.keys())
        .copied()
        .collect();
    let scripts: Vec<WhyLinkedScriptDelta> = names
        .iter()
        .filter_map(|name| {
            script_row(
                name,
                before_scripts.get(name).copied(),
                after_scripts.get(name).copied(),
            )
        })
        .collect();
    let before_roots = keyed(&before.root_attribution, |r| r.root.as_str());
    let after_roots = keyed(&after.root_attribution, |r| r.root.as_str());
    let root_names: std::collections::BTreeSet<&str> = before_roots
        .keys()
        .chain(after_roots.keys())
        .copied()
        .collect();
    let roots: Vec<WhyLinkedRootDelta> = root_names
        .iter()
        .filter_map(|name| {
            root_row(
                name,
                before_roots.get(name).copied(),
                after_roots.get(name).copied(),
            )
        })
        .collect();
    let before_packages = keyed(&before.packages, |p| p.package.as_str());
    let after_packages = keyed(&after.packages, |p| p.package.as_str());
    let package_names: std::collections::BTreeSet<&str> = before_packages
        .keys()
        .chain(after_packages.keys())
        .copied()
        .collect();
    let packages: Vec<WhyLinkedPackageDelta> = package_names
        .iter()
        .filter_map(|name| {
            package_row(
                name,
                before_packages.get(name).copied(),
                after_packages.get(name).copied(),
            )
        })
        .collect();
    let total_size_delta = delta(after.total_size, before.total_size);
    let total_optimized_delta = delta(after.total_optimized_size, before.total_optimized_size);
    let equal = scripts.is_empty()
        && roots.is_empty()
        && packages.is_empty()
        && total_size_delta == 0
        && total_optimized_delta == 0;
    WhyLinkedDelta {
        scripts,
        roots,
        packages,
        before_total_size: before.total_size,
        after_total_size: after.total_size,
        total_size_delta,
        before_total_optimized_size: before.total_optimized_size,
        after_total_optimized_size: after.total_optimized_size,
        total_optimized_delta,
        equal,
    }
}

/// Render [`WhyLinkedDelta`] as stable plain text: header totals,
/// then changed script/root/package rows (name-sorted).
#[must_use]
pub fn render_why_linked_delta(delta: &WhyLinkedDelta) -> String {
    let mut out = format!(
        "why-linked-diff equal={} total_size_delta={:+} before_total_size={} after_total_size={} total_optimized_size_delta={:+} before_total_optimized_size={} after_total_optimized_size={}\n",
        delta.equal,
        delta.total_size_delta,
        delta.before_total_size,
        delta.after_total_size,
        delta.total_optimized_delta,
        delta.before_total_optimized_size,
        delta.after_total_optimized_size
    );
    for row in &delta.scripts {
        let _ = writeln!(
            out,
            "script {} {} size_delta={:+} optimized_size_delta={:+} before_size={} after_size={} before_optimized_size={} after_optimized_size={}",
            row.kind.label(),
            row.name,
            row.size_delta,
            row.optimized_delta,
            row.before_size,
            row.after_size,
            row.before_optimized_size,
            row.after_optimized_size
        );
    }
    for row in &delta.roots {
        let _ = writeln!(
            out,
            "root {} {} scripts_delta={:+} size_delta={:+} exclusive_size_delta={:+}",
            row.kind.label(),
            row.root,
            row.scripts_delta,
            row.size_delta,
            row.exclusive_delta
        );
    }
    for row in &delta.packages {
        let label = if row.package.is_empty() {
            "(default)"
        } else {
            &row.package
        };
        let _ = writeln!(
            out,
            "package {} {} scripts_delta={:+} size_delta={:+} optimized_size_delta={:+}",
            row.kind.label(),
            label,
            row.scripts_delta,
            row.size_delta,
            row.optimized_delta
        );
    }
    out
}
