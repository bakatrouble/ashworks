//! Deterministic visit order for the SWC write path.
//!
//! Phase-out: the seed queue used to follow a Java `HashMap` key-set
//! walk (`DependencyWalker.LinkState.defs`). Units are now visited
//! in declaration order (the order their definitions are supplied),
//! with prerequisites (inheritance) still visited first via DFS.
//! `external_count` is retained in the signature for existing
//! callers; externals are filtered out of the output and no longer
//! influence ordering.

use std::collections::HashMap;

/// One linkable unit's ordering inputs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitDefs {
    /// Top-level definitions in declaration order.
    pub defs: Vec<String>,
    /// Prerequisite (inheritance) definitions.
    pub inheritance: Vec<String>,
}

/// Visit order of `units` (indices): declaration order seeds the
/// walk, prerequisites are visited first (DFS).
///
/// `external_count` (framework/playerglobal definitions the
/// reference interleaved in the seed map) is accepted for caller
/// compatibility and ignored: externals never appear in the output
/// and no longer perturb the order. `root` (the generated root
/// unit) is visited last, after every non-root unit reachable from
/// the declaration-order walk.
#[must_use]
pub fn visit_order(units: &[UnitDefs], _external_count: usize, root: Option<usize>) -> Vec<usize> {
    let mut seen = vec![false; units.len()];
    let mut def_unit: HashMap<&str, usize> = HashMap::new();
    for (unit, entry) in units.iter().enumerate() {
        for def in &entry.defs {
            def_unit.entry(def.as_str()).or_insert(unit);
        }
    }
    let mut out: Vec<usize> = Vec::new();
    for unit in 0..units.len() {
        if Some(unit) == root {
            continue;
        }
        visit(unit, units, &def_unit, &mut seen, &mut out);
    }
    if let Some(root) = root {
        visit(root, units, &def_unit, &mut seen, &mut out);
    }
    out
}

fn visit(
    unit: usize,
    units: &[UnitDefs],
    def_unit: &HashMap<&str, usize>,
    seen: &mut [bool],
    out: &mut Vec<usize>,
) {
    if seen[unit] {
        return;
    }
    seen[unit] = true;
    for base in &units[unit].inheritance {
        if let Some(&prereq) = def_unit.get(base.as_str()) {
            visit(prereq, units, def_unit, seen, out);
        }
    }
    out.push(unit);
}

/// Order for one dependency set (the catalog writes each type's ids
/// in this order): the supplied order, unchanged. Callers supply
/// ids in declaration/use order; the order is retained verbatim so
/// catalog output is deterministic.
#[must_use]
pub fn set_order(ids: &[String]) -> Vec<String> {
    ids.to_vec()
}
