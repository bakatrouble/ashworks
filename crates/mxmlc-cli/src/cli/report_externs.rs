//! Report `external-defs` plus the per-script optimized-size helper.
//!
//! Extracted from [`super::report_parts`] along phase seams so each file
//! stays under the layout cap; behavior is unchanged.

use std::collections::HashSet;

/// Reference `Optimizer.optimize(bytes).size()` for one script: the
/// frame merge of a single input (debug info and all metadata stripped,
/// peephole on — mirroring `macromedia.abc.Optimizer.optimize`, which the
/// link report sizes with). Falls back to the raw length when the input
/// is not mergeable (empty stubs never reach here).
pub(crate) fn optimized_size(abc: &[u8]) -> u64 {
    if abc.is_empty() {
        return 0;
    }
    let options = abc::MergeOptions {
        debug: false,
        keep_metadata: HashSet::new(),
        peephole: true,
    };
    abc::merge_abcs(&[abc], &options).map_or(abc.len() as u64, |merged| merged.len() as u64)
}

/// `external-defs`: traversed-but-unlinked ids, split into externs
/// actually depended on (`ext`) vs unresolvable non-externs (`missing`)
/// — exactly `DependencyWalker.dump` (`extdefs ∩ unresolved`). A dep
/// that was referenced but never traversed (an untraversed `di` edge
/// under `-include-inheritance-dependencies-only`) stays invisible.
/// Exts are collected in traversal order, then reordered to the JDK8
/// `HashSet` walk that `dump` observes (`extern_universe` = size of the
/// whole `LinkState.extdefs` set); without a SWC context the insertion
/// order is kept. Empty `missing` on a successful link (failures abort
/// before any report, like Java's `LinkingFailed`).
#[allow(
    clippy::too_many_arguments,
    reason = "report inputs threaded verbatim; grouping churns the single call site"
)]
pub(crate) fn collect_externals(
    report: &mut flex_linker::LinkReport,
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
    inheritance_only: bool,
    traversed: &HashSet<String>,
    extern_first: &HashSet<String>,
    extern_seed: &[(i64, Vec<String>)],
    forced_ordered: &[String],
    extern_universe: Option<usize>,
) {
    fn traversed_has(traversed: &HashSet<String>, id: &str) -> bool {
        traversed.contains(id)
            || traversed.contains(&id.replace(':', "."))
            || traversed.contains(&id.replace('.', ":"))
    }
    let mut ordered: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let push = |id: &str, ordered: &mut Vec<String>, seen: &mut HashSet<String>| {
        // Canonical colon fold: closure roots arrive dotted while script
        // edges are already folded — compare and emit one form.
        let folded = flex_linker::fold_qname(id);
        if linked.contains(folded.as_str()) {
            return;
        }
        if inheritance_only && !traversed_has(traversed, &folded) {
            return;
        }
        if seen.insert(folded.clone()) {
            ordered.push(folded);
        }
    };
    let mut first: Vec<&String> = extern_first.iter().collect();
    first.sort();
    for id in first {
        push(id, &mut ordered, &mut seen);
    }
    for script in &report.scripts {
        for id in script.deps.iter().chain(script.pres.iter()) {
            push(id, &mut ordered, &mut seen);
        }
    }
    for id in ordered {
        // Resource-bundle edges are recorded while their scripts still
        // link via the `I18n` driver slot (open gap): known future defs,
        // neither externs nor missing.
        if flex_linker::is_resource_bundle_id(&id) {
            continue;
        }
        if is_extern(&id) {
            report.externals.push(id);
        } else {
            report.missing.push(id);
        }
    }
    // `DependencyWalker.dump` walks `LinkState.extdefs` / `unresolved`
    // (`java.util.HashSet`), so the order is the JDK8 bucket walk over the
    // whole set, not traversal order. The universe size (all external
    // defs: playerglobal/RSL) decides the table capacity.
    if let Some(size) = extern_universe {
        // `<ext>`: walk of the whole external-def set (`LinkState.extdefs`).
        // With seed scripts available, replay the Java seeding chain
        // (see `ext_java_order`); otherwise the bucket walk over the
        // insertion order above.
        let missing_universe = report.externals.len() + report.missing.len();
        report.externals = if extern_seed.is_empty() {
            flex_linker::hashset_order(report.externals.clone(), size)
        } else {
            flex_linker::ext_java_order(extern_seed, forced_ordered, &report.externals)
        };
        // `<missing>`: walk of `LinkState.unresolved`, which holds every
        // referenced extern (printed or not).
        report.missing = flex_linker::hashset_order(report.missing.clone(), missing_universe);
    }
}
