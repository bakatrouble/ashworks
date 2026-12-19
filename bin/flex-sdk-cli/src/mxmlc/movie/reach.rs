//! Reachable-unit computation for frame export: which compiled units the
//! reference `DependencyWalker.traverse` would visit from the frame
//! classes.
//!
//! Extracted from [`super::frames`] along phase seams so each file stays
//! under the layout cap; behavior is unchanged.

use std::collections::HashSet;

/// Units reachable from the link roots (reference
/// `DependencyWalker.traverse` over the frame classes): every root unit's
/// defs plus the forced roots (frame classes, `-includes`), following unit
/// reference edges with colon/dotted/package folding. Only reachable units
/// export onto frames or appear in the link report — unreachable theme
/// style modules and unused bundles never emit (a plain-AS app links just
/// its own class, like the reference's 125-byte `DoABC`).
/// Def variant (`:`/`.` folds) → unit index for colon/dotted lookups.
fn index_unit_defs(units: &[flex_linker::LinkUnit]) -> std::collections::HashMap<String, usize> {
    let mut by_def: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (index, unit) in units.iter().enumerate() {
        for def in &unit.definitions {
            by_def.entry(def.clone()).or_insert(index);
            by_def.entry(def.replace(':', ".")).or_insert(index);
            by_def.entry(def.replace('.', ":")).or_insert(index);
        }
    }
    by_def
}

/// Trailing-`.*` (or `:*`) spec or bare package name → the package to
/// expand, mirroring the framework-root expansion in `cli::assemble`.
fn package_spec(def: &str, by_def: &std::collections::HashMap<String, usize>) -> Option<String> {
    if let Some(prefix) = def.strip_suffix(".*").or_else(|| def.strip_suffix(":*")) {
        Some(prefix.to_string())
    } else if (def.contains('.') || def.contains(':')) && !by_def.contains_key(def) {
        Some(def.to_string())
    } else {
        None
    }
}

/// Push every unit definition in `dotted` package onto the worklist.
fn expand_package(
    units: &[flex_linker::LinkUnit],
    dotted: &str,
    seen: &mut HashSet<String>,
    work: &mut Vec<String>,
) {
    for unit in units {
        if unit
            .definitions
            .iter()
            .any(|unit_def| flex_ids::QName::parse_any(unit_def).package().as_str() == dotted)
        {
            for unit_def in &unit.definitions {
                if seen.insert(unit_def.clone()) {
                    work.push(unit_def.clone());
                }
            }
        }
    }
}

/// Follow one visited def to its unit; on a hit, queue the unit's
/// references and mark the unit reachable.
fn visit_def(
    def: &str,
    units: &[flex_linker::LinkUnit],
    by_def: &std::collections::HashMap<String, usize>,
    reachable: &mut HashSet<String>,
    work: &mut Vec<String>,
) {
    let mut hit: Option<usize> = None;
    for variant in [
        def.to_string(),
        def.replace(':', "."),
        def.replace('.', ":"),
    ] {
        if let Some(&index) = by_def.get(&variant) {
            hit = Some(index);
            break;
        }
    }
    if let Some(index) = hit {
        let unit = &units[index];
        if reachable.insert(unit.name.clone()) {
            work.extend(
                unit.references
                    .iter()
                    .map(|qname| qname.dotted().to_string()),
            );
        }
    }
}

pub(crate) fn reachable_unit_names(
    units: &[flex_linker::LinkUnit],
    extra_roots: &[String],
) -> HashSet<String> {
    let by_def = index_unit_defs(units);
    let mut seen: HashSet<String> = HashSet::new();
    let mut reachable: HashSet<String> = HashSet::new();
    let mut work: Vec<String> = Vec::new();
    for unit in units.iter().filter(|unit| unit.is_root) {
        work.extend(unit.definitions.iter().cloned());
    }
    // No flagged root (driver handoff quirk): keep every unit so the
    // movie never links empty.
    if work.is_empty() {
        return units.iter().map(|unit| unit.name.clone()).collect();
    }
    work.extend(extra_roots.iter().cloned());
    while let Some(def) = work.pop() {
        // Package expansion for trailing-`.*` (or `:*`) specs and bare
        // package names with no winning def (mirrors the framework-root
        // expansion in `cli::assemble`, scoped to unit defs).
        if let Some(package) = package_spec(&def, &by_def) {
            expand_package(units, &package.replace(':', "."), &mut seen, &mut work);
            seen.insert(def);
            continue;
        }
        if !seen.insert(def.clone()) {
            continue;
        }
        visit_def(&def, units, &by_def, &mut reachable, &mut work);
    }
    reachable
}
