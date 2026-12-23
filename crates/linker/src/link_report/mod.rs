//! Java-faithful `-link-report` XML (`flex2.linker.DependencyWalker.dump`).
//!
//! Java map:
//!
//! - `DependencyWalker.dump(state)` → [`render_link_report`]: `<report>` →
//!   `<scripts>` (one `<script name mod size optimizedsize>` per visited
//!   linkable, with `<def/>`, `<pre/>`, `<dep/>` children) → `<external-defs>`
//!   (`<ext/>` for referenced externs, `<missing/>` for unresolved
//!   non-externs). No `type` attributes anywhere — `DependencyWalker.dump`
//!   emits none (`DependencyWalker.java:296-305`): the catalog's `i`/`n`/`s`
//!   /`e` split only decides `pre` vs `dep` membership, exactly like
//!   `CULinkable` (`inheritance` → prerequisites, `expressions` +
//!   `namespaces` + `types` + `extraClasses` + `resourceBundles` → deps).
//! - `CULinkable.getName()` → [`unit_script_report`] `name` (source path as
//!   given); `SwcScript.toString()` → [`framework_script_report`] `name`
//!   (`swcLocation(def1, def2, ...)`); `getLastModified()` → `mod`
//!   (catalog `mod` for SWC scripts); `unit.bytes.size()` → `size` — the
//!   real unit ABC length (`CompilationUnit.bytes` is ABC since the
//!   `ash_abc_emit` switch; the old codegen-text sizing is gone).
//! - `macromedia.abc.Optimizer.optimize(bytes).size()` → `optimizedsize`:
//!   computed by the CLI report path (`ash_abc_core::merge_abcs`, debug stripped,
//!   peephole on). The optimizer port is partial, so the value can differ
//!   from the reference; [`REPORT_ALLOW_LIST`] names it as the one tolerated
//!   attribute and [`ReportFidelity::Structural`] ignores exactly it.
//! - `AbcCompiler` re-analysis (`SyntaxTreeEvaluator` + `checkResourceBundles`)
//!   over each SWC script's ABC is what the reference report reflects — not
//!   the raw catalog `SwcDependencySet`. Two consequences live here:
//!   [`is_reportable_dep`] drops catalog edges into a world the link never
//!   resolves (e.g. `org.osmf.*`: `osmf.swc` is absent from the shipped
//!   `frameworks/libs`, so the reference carries no such edge anywhere),
//!   and `resource_bundles::resource_bundle_names` recovers the
//!   `[ResourceBundle]` edges (`en_US$*_properties`) per script ABC.
//!
//! Canonical ordering: scripts sorted by `name`, `def`/`pre`/`dep`/`ext`/
//! `missing` ids sorted. Java iterates `HashMap`/`HashSet` (the order is
//! incidental hash-bucket placement, not a report contract), so the port
//! emits the deterministic sorted order; the golden harness canonicalizes
//! both sides by sorting element runs (see `plan-parity-phaseout.md`,
//! batch 1).
//!
//! Hand-rolled emitter, `quick-xml` 0.42 for the normalizing diff only
//! (workspace XML rule: no other XML crate).
//!
//! [`analyze_why_linked`] is an additive sibling over the same
//! [`LinkReport`] graph (pulling roots/chains + size attribution);
//! it changes no XML output. [`parse_link_report`] reads a saved
//! report back into a [`LinkReport`] (the one parser behind both
//! [`first_divergence`] and saved-report consumers).

/// One visited linkable's report entry (mirrors the `Linkable` surface
/// `DependencyWalker.dump` reads: name, last-modified, byte size,
/// definitions, prerequisites, dependencies).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportScript {
    /// `CULinkable.getName()` / `SwcScript.toString()`.
    pub name: String,
    /// `getLastModified()` (epoch millis; catalog `mod` for SWC scripts).
    /// Rendered raw; harnesses normalize to `<MOD>`.
    pub modtime: i64,
    /// `unit.bytes.size()`.
    pub size: u64,
    /// `Optimizer.optimize(bytes).size()` — merged single-frame size from
    /// the CLI report path (partial optimizer, see module docs).
    pub optimized_size: u64,
    /// `getDefinitions()`.
    pub defs: Vec<String>,
    /// `getPrerequisites()` (catalog `type="i"`).
    pub pres: Vec<String>,
    /// `getDependencies()` (catalog `n`/`s`/`e`/untyped).
    pub deps: Vec<String>,
}

/// A whole `DependencyWalker.dump` payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkReport {
    /// Visited linkables (rendered sorted by `name`).
    pub scripts: Vec<ReportScript>,
    /// Referenced externs actually depended on (`state.getExternal() ∩
    /// unresolved`, the `<ext/>` lines).
    pub externals: Vec<String>,
    /// Unresolved non-externs (the `<missing/>` lines; empty on a
    /// successful link — link failure aborts before any report is written).
    pub missing: Vec<String>,
}

/// `true` for ids the Java report can carry.
///
/// Mirrors `CULinkable.addDeps`: only `QName` names enter the dep sets, so
/// import specs (`flash.display.*`) never appear in a reference report. The
/// driver records raw import specs where Java's ASC analysis records per-use
/// QNames (method-level resolution gap); the report drops `*` ids rather
/// than emitting ids the reference can never contain.
#[must_use]
pub fn is_link_id(id: &str) -> bool {
    !id.is_empty() && !id.contains('*')
}

pub(super) fn sorted_unique(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = ids.into_iter().filter(|id| is_link_id(id)).collect();
    out.sort();
    out.dedup();
    out
}

/// Insertion-order twin of [`sorted_unique`] (filter + dedup, no sort):
/// keeps the caller's recorded sequence for edge lists whose order is
/// consumed as a sequence (e.g. prerequisite collection before render
/// sorts them for the report).
pub(super) fn ordered_unique(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids.into_iter().filter(|id| is_link_id(id)) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

mod compare;
mod names;
mod normalize;
mod parse;
mod render;
mod why_linked;

pub use compare::{REPORT_ALLOW_LIST, ReportFidelity, first_divergence};
pub use names::{
    fold_qname, is_reportable_dep, qualify_bare_id, report_def_name, resolve_bare_pair,
    simple_name, split_inheritance,
};
pub use normalize::{canonicalize_link_report, normalize_link_report};
pub use parse::{LinkReportParseError, parse_link_report};
pub(crate) use render::{elem, empty_elem, format_link_report_xml, indented_lines};
pub use render::{
    escape_xml, framework_script_report, render_link_report, report_location_name,
    unit_script_report,
};
pub use why_linked::{
    WhyChainLink, WhyLinkedDelta, WhyLinkedDeltaKind, WhyLinkedEntry, WhyLinkedPackage,
    WhyLinkedPackageDelta, WhyLinkedReport, WhyLinkedRoot, WhyLinkedRootDelta,
    WhyLinkedScriptDelta, analyze_why_linked, diff_why_linked, render_why_linked,
    render_why_linked_delta,
};
