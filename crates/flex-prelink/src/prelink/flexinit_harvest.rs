//! FlexInit effect-trigger / inheriting-style harvest over the SWC
//! closure (`flex2.tools.PreLink.processInitClass` port).
//!
//! Java unions `u.effectTriggers` into a `TreeMap` and
//! `u.styles.getInheritingStyles()` into a `HashSet` over every
//! compilation unit in batch order (`flex2/tools/PreLink.java:983-1016`),
//! then emits triggers sorted by name (`PreLink.java:1746-1760`) and
//! styles in `HashSet` iteration order (`PreLink.java:1762-1788`).
//! [`inheriting_style_order`] keeps the functional staging and
//! emits first-occurrence declaration order:
//!
//! 1. `Styles.addStyle` (`Styles.java:72-79`) registers `[Style]`
//!    declarations in declaration order, inheriting and
//!    non-inheriting alike; a declaration conflicting on the
//!    `inherit` flag is rejected (`Styles.java:75-76`), a same-flag
//!    repeat keeps its first slot.
//! 2. Inheriting styles are taken in that per-unit declaration
//!    order, then unioned across units in unit order (first
//!    occurrence wins). The reference's three `HashMap`/`HashSet`
//!    walks (declMap, temp set, outer set) were incidental
//!    ordering only; style registration order among distinct
//!    names is not behavioral (names bind by string).
//!
//! Unit order is deterministic compilation-unit order followed by
//! SWC catalog order ([`closure_groups`]), restricted to the
//! reachable-with-skins closure [`super::harvest::harvested_metadata`]
//! uses. This replaced the Java batch2 wave append-order simulation
//! (FLEX-283): the order-sensitive consumers below bind by name
//! (styles by string, accessibility impls deduped by first
//! occurrence, effect triggers in a name-sorted map), so Java's
//! append order has no behavioral content. Without an SWC libpath
//! the harvest is empty (the hermetic defaults in
//! `codegen::flex_init` apply).

use std::collections::{BTreeMap, HashMap};

use flex_resolve::CompilationUnit;

/// Harvested FlexInit registration surface for one generated batch.
#[derive(Debug, Clone, Default)]
pub(super) struct FlexInitHarvest {
    /// `(trigger, event)` pairs in `TreeMap` (trigger-name) order.
    pub effect_triggers: Vec<(String, String)>,
    /// Inheriting style names in first-occurrence declaration order.
    pub inheriting_styles: Vec<String>,
}

/// First-occurrence declaration order for the per-unit declaration
/// sequences `units` (each `(name, inheriting)` in `[Style]`
/// declaration order): per unit, the first declaration of a name
/// wins (an inherit-flag conflict is rejected, a same-flag repeat
/// keeps its slot); inheriting names then union across units in
/// unit order. Pure function of the declaration sequences; unit
/// order is the caller's.
#[must_use]
pub fn inheriting_style_order(units: &[Vec<(String, bool)>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entries in units {
        // Styles.addStyle: first declaration wins on inherit-flag
        // conflict (rejected), same-flag repeats keep their slot.
        let mut first: Vec<&(String, bool)> = Vec::new();
        for entry in entries {
            if !first.iter().any(|(name, _)| name == &entry.0) {
                first.push(entry);
            }
        }
        for (name, inherit) in first {
            if *inherit && !out.contains(name) {
                out.push(name.clone());
            }
        }
    }
    out
}

/// First-occurrence order for accessibility implementations
/// (`PreLink.processInitClass`, `flex2/tools/PreLink.java:1018-1028,1629-1645`):
/// unit (inventory) order, then each unit's impls in
/// declaration/def order. `units` holds each unit's impls in
/// declaration/def order (deduped by the caller); duplicates
/// across units keep their first occurrence.
#[must_use]
pub fn accessibility_order(units: &[Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for unit in units {
        for name in unit {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
    }
    out
}

fn dotted(name: &str) -> String {
    name.replace(':', ".")
}

fn is_player(location: &str) -> bool {
    std::path::Path::new(location)
        .file_name()
        .is_some_and(|name| name == "playerglobal.swc")
}

/// Non-player catalog scripts' definition lists (dotted) in
/// location/library/script order — the catalog tail of
/// [`closure_groups`].
fn catalog_script_defs(swc: &flex_resolve::resolve::SwcLibpath) -> Vec<Vec<String>> {
    let mut scripts: Vec<Vec<String>> = Vec::new();
    for location in swc.locations() {
        if is_player(location) {
            continue;
        }
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        let mut lib_paths: Vec<&String> = cached.catalog.libraries.keys().collect();
        lib_paths.sort();
        for path in lib_paths {
            let Some(lib) = cached.catalog.libraries.get(path) else {
                continue;
            };
            for script in &lib.scripts {
                scripts.push(script.defs.iter().map(|d| dotted(d)).collect());
            }
        }
    }
    scripts
}

/// Unit groups (dotted defs per unit) over the reachable `closure`:
/// compilation units in their given order first (each unit's defs
/// in definition order), then remaining closure scripts in catalog
/// order. Each def appears in exactly one group (first occurrence
/// wins), mirroring the former inventory walk without simulating
/// Java's batch2 wave append order (FLEX-283).
pub(super) fn closure_groups(
    swc: &flex_resolve::resolve::SwcLibpath,
    units: &[CompilationUnit],
    closure: &std::collections::HashSet<String>,
) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut emitted: std::collections::HashSet<String> = std::collections::HashSet::new();
    for unit in units {
        let defs: Vec<String> = unit
            .defs
            .definitions()
            .map(|q| q.to_string())
            .filter(|d| closure.contains(d) && !emitted.contains(d))
            .collect();
        if !defs.is_empty() {
            emitted.extend(defs.iter().cloned());
            groups.push(defs);
        }
    }
    for defs in catalog_script_defs(swc) {
        let defs: Vec<String> = defs
            .into_iter()
            .filter(|d| closure.contains(d) && !emitted.contains(d))
            .collect();
        if !defs.is_empty() {
            emitted.extend(defs.iter().cloned());
            groups.push(defs);
        }
    }
    groups
}

/// Harvest effects and inheriting styles over the reachable SWC
/// closure in deterministic unit/catalog order (see module docs).
pub(super) fn harvested_flex_init(
    swc: &flex_resolve::resolve::SwcLibpath,
    units: &[CompilationUnit],
    extra_roots: &[String],
) -> FlexInitHarvest {
    // class -> [(trigger, event)] / [(style, inheriting)], ABC order.
    let mut effects: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut styles: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for location in swc.locations() {
        let path = std::path::Path::new(location);
        if let Ok(entries) = flex_swc::class_effect_triggers_from_swc(path) {
            for (class, trigger, event) in entries {
                effects.entry(class).or_default().push((trigger, event));
            }
        }
        if let Ok(entries) = flex_swc::class_styles_from_swc(path) {
            for (class, name, inheriting) in entries {
                styles.entry(class).or_default().push((name, inheriting));
            }
        }
    }
    if effects.is_empty() && styles.is_empty() {
        return FlexInitHarvest::default();
    }
    let roots: Vec<String> = super::reach::root_deps(units)
        .into_iter()
        .chain(
            units
                .iter()
                .flat_map(|unit| unit.defs.definitions().map(|q| q.to_string())),
        )
        .chain(extra_roots.iter().cloned())
        .filter(|name| !name.contains('$'))
        .collect();
    let closure = super::reach::reachable_with_skins(swc, roots);
    let groups = closure_groups(swc, units, &closure);
    // TreeMap putAll over the closure in unit order
    // (PreLink.java:983,1013): later units overwrite earlier ones.
    let mut triggers: BTreeMap<String, String> = BTreeMap::new();
    for group in &groups {
        for def in group {
            if let Some(entries) = effects.get(def) {
                for (trigger, event) in entries {
                    triggers.insert(trigger.clone(), event.clone());
                }
            }
        }
    }
    let style_units: Vec<Vec<(String, bool)>> = groups
        .iter()
        .map(|group| {
            group
                .iter()
                .flat_map(|def| styles.get(def).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    FlexInitHarvest {
        effect_triggers: triggers.into_iter().collect(),
        inheriting_styles: inheriting_style_order(&style_units),
    }
}
