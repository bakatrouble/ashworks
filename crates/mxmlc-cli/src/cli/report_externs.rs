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
        jobs: 1,
    };
    abc::merge_abcs(&[abc], &options).map_or(abc.len() as u64, |merged| merged.len() as u64)
}

/// `external-defs`: traversed-but-unlinked ids, split into externs
/// actually depended on (`ext`) vs unresolvable non-externs (`missing`)
/// — exactly `DependencyWalker.dump` (`extdefs ∩ unresolved`: Java
/// prints an external only when `unresolved` contains it,
/// `DependencyWalker.java:329`, and `unresolved` gains a name only
/// when traversal actually resolves a reference to it, `:269,275`).
/// A dep that was referenced but never traversed (an untraversed `di`
/// edge under `-include-inheritance-dependencies-only`) stays
/// invisible. Closure externs (`extern_first`) surface only when a
/// linked script actually depends on them the same way: the closure
/// walk roots wildcard/bare-package import expansions (e.g. a bare
/// `flash.net` unit reference expands to every playerglobal def in
/// the package), and those expansion-only externs were never
/// depended on, so they stay invisible here exactly as in `dump`.
/// Both lists are sorted (batch 1 of `plan-parity-phaseout.md`: the
/// reference `HashSet` walk is incidental order, not content). Empty
/// `missing` on a successful link (failures abort before any report,
/// like Java's `LinkingFailed`).
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "report inputs threaded verbatim; grouping churns the single call site, \
              and every caller/test passes the std hasher"
)]
pub fn collect_externals(
    report: &mut flex_linker::LinkReport,
    linked: &HashSet<String>,
    is_extern: &dyn Fn(&str) -> bool,
    inheritance_only: bool,
    traversed: &HashSet<String>,
    extern_first: &HashSet<String>,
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
    // Ids some linked script actually depends on (the report-side
    // image of Java's `unresolved`): closure externs outside this set
    // were only visited via import-expansion roots, never depended on.
    let depended: HashSet<String> = report
        .scripts
        .iter()
        .flat_map(|script| script.deps.iter().chain(script.pres.iter()))
        .map(|id| flex_linker::fold_qname(id))
        .collect();
    let mut first: Vec<&String> = extern_first.iter().collect();
    first.sort();
    for id in first {
        if depended.contains(&flex_linker::fold_qname(id)) {
            push(id, &mut ordered, &mut seen);
        }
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
    report.externals.sort();
    report.externals.dedup();
    report.missing.sort();
    report.missing.dedup();
}
