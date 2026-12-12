//! Java `HashMap`/`HashSet` iteration order for the SWC write path.
//!
//! `SwcMovie` seeds `DependencyWalker.LinkState.defs` with every linkable
//! definition (framework/playerglobal units included) and iterates the
//! `HashMap` key set; the catalog scripts therefore come out in JDK bucket
//! order, not declaration order. [`flex_media::hashmap_iteration_order`]
//! emulates the JDK table, and this module maps that order back onto the
//! non-external units, then applies the prerequisite DFS.

use std::collections::HashMap;

use flex_media::hashmap_iteration_order;

/// One linkable unit's ordering inputs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitDefs {
    /// Top-level definitions in declaration order.
    pub defs: Vec<String>,
    /// Prerequisite (inheritance) definitions.
    pub inheritance: Vec<String>,
}

/// Visit order of `units` (indices), mirroring `DependencyWalker.traverse`:
/// the map key set seeds the queue, prerequisites are visited first.
///
/// `external_count` is the number of framework/playerglobal definitions the
/// reference inserts between the compiled units and the generated root; the
/// names are irrelevant to the output (they are filtered as externs) but
/// their count fixes the `HashMap` capacity.
#[must_use]
pub fn visit_order(units: &[UnitDefs], external_count: usize, root: Option<usize>) -> Vec<usize> {
    let unit_of_key = |index: usize| -> Option<usize> {
        let mut base = 0;
        for (unit, defs) in units.iter().enumerate() {
            if Some(unit) == root {
                continue;
            }
            if index < base + defs.defs.len() {
                return Some(unit);
            }
            base += defs.defs.len();
        }
        if let Some(root) = root
            && index >= base + external_count
        {
            return Some(root);
        }
        None
    };
    let def_count: usize = units.iter().map(|u| u.defs.len()).sum();
    let mut keys: Vec<String> = Vec::with_capacity(def_count + external_count + 1);
    for (unit, entry) in units.iter().enumerate() {
        if Some(unit) == root {
            continue;
        }
        keys.extend(entry.defs.iter().cloned());
    }
    for i in 0..external_count {
        keys.push(format!("\u{0}external{i}"));
    }
    if let Some(root) = root {
        keys.extend(units[root].defs.iter().cloned());
    }
    let order = hashmap_iteration_order(&keys);
    let mut seen = vec![false; units.len()];
    let mut def_unit: HashMap<&str, usize> = HashMap::new();
    for (unit, entry) in units.iter().enumerate() {
        for def in &entry.defs {
            def_unit.entry(def.as_str()).or_insert(unit);
        }
    }
    let mut out: Vec<usize> = Vec::new();
    for index in order {
        let Some(unit) = unit_of_key(index) else {
            continue;
        };
        if seen[unit] {
            continue;
        }
        visit(unit, units, &def_unit, &mut seen, &mut out);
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

/// Java `HashSet<String>` iteration order for one dependency set (the
/// catalog writes each type's ids in this order).
#[must_use]
pub fn set_order(ids: &[String]) -> Vec<String> {
    hashmap_iteration_order(ids)
        .into_iter()
        .map(|i| ids[i].clone())
        .collect()
}
