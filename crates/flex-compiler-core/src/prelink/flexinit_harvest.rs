//! FlexInit effect-trigger / inheriting-style harvest over the SWC
//! closure (`flex2.tools.PreLink.processInitClass` port).
//!
//! Java unions `u.effectTriggers` into a `TreeMap` and
//! `u.styles.getInheritingStyles()` into a `HashSet` over every
//! compilation unit in batch order (`flex2/tools/PreLink.java:983-1016`),
//! then emits triggers sorted by name (`PreLink.java:1746-1760`) and
//! styles in `HashSet` iteration order (`PreLink.java:1762-1788`).
//! [`inheriting_style_order`] reproduces the per-unit
//! `Styles.getInheritingStyles` staging exactly:
//!
//! 1. `Styles.declMap` is a `HashMap<String, MetaData>(16)`
//!    (`flex2/compiler/css/Styles.java:56-65`) fed by `addStyle` in
//!    `[Style]` declaration order, inheriting and non-inheriting
//!    alike (`Styles.java:72-79`); a declaration conflicting on the
//!    `inherit` flag is rejected (`Styles.java:75-76`), a same-flag
//!    repeat replaces the value in place.
//! 2. `getInheritingStyles` walks `declMap.keySet()` bucket order
//!    into a fresh default `HashSet` (`Styles.java:120-141`).
//! 3. `PreLink` `addAll`s each unit's set into the outer default
//!    `HashSet` (`PreLink.java:984,1016`).
//!
//! Unit order is the `sources` append order of the batch2 waves
//! (`flex2/compiler/CompilerAPI.java:413-425,3261-3265`), computed by
//! [`super::wave_graph::unit_groups`]; the closure itself is the
//! reachable-with-skins set [`super::harvest::harvested_metadata`]
//! uses. Without an SWC libpath the harvest is empty (the hermetic
//! defaults in `codegen::flex_init` apply).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::CompilationUnit;

/// Harvested FlexInit registration surface for one generated batch.
#[derive(Debug, Clone, Default)]
pub(super) struct FlexInitHarvest {
    /// `(trigger, event)` pairs in `TreeMap` (trigger-name) order.
    pub effect_triggers: Vec<(String, String)>,
    /// Inheriting style names in Java `HashSet` iteration order.
    pub inheriting_styles: Vec<String>,
}

/// Outer `HashSet` iteration order for the per-unit declaration
/// sequences `units` (each `(name, inheriting)` in `[Style]`
/// declaration order): declMap bucket walk -> temp `HashSet` walk ->
/// outer `HashSet` walk, JDK8 tail-append/lo-hi-split semantics via
/// [`flex_media::hashmap_iteration_order`]. Pure function of the
/// declaration sequences; unit order is the caller's.
#[must_use]
pub fn inheriting_style_order(units: &[Vec<(String, bool)>]) -> Vec<String> {
    let mut fed: Vec<String> = Vec::new();
    for entries in units {
        // Styles.addStyle: first declaration wins on inherit-flag
        // conflict (rejected), same-flag repeats keep their slot.
        let mut inheriting: HashMap<&str, bool> = HashMap::new();
        let mut unique: Vec<String> = Vec::new();
        for (name, inherit) in entries {
            match inheriting.get(name.as_str()) {
                Some(&existing) if existing != *inherit => {}
                Some(_) => {}
                None => {
                    inheriting.insert(name, *inherit);
                    unique.push(name.clone());
                }
            }
        }
        // declMap = HashMap(16): capacity from explicit initial 16.
        let decl_order = flex_media::hashmap_iteration_order_sized(&unique, 16);
        let filtered: Vec<String> = decl_order
            .into_iter()
            .filter(|&i| inheriting[unique[i].as_str()])
            .map(|i| unique[i].clone())
            .collect();
        // getInheritingStyles temp HashSet (default capacity).
        let temp_order = flex_media::hashmap_iteration_order(&filtered);
        fed.extend(temp_order.into_iter().map(|i| filtered[i].clone()));
    }
    // Outer HashSet addAll: duplicate adds are no-ops, so feed the
    // first-occurrence sequence.
    let mut seen: HashSet<String> = HashSet::new();
    let mut insertion: Vec<String> = Vec::new();
    for name in fed {
        if seen.insert(name.clone()) {
            insertion.push(name);
        }
    }
    flex_media::hashmap_iteration_order(&insertion)
        .into_iter()
        .map(|i| insertion[i].clone())
        .collect()
}

/// Outer `HashSet` iteration order for accessibility implementations
/// (`PreLink.processInitClass`, `flex2/tools/PreLink.java:1018-1028,1629-1645`):
/// each unit's impls walk its own `HashSet`
/// (`CompilationUnit.addAccessibilityClass`, `CompilationUnit.java:529-549`)
/// into the outer default `HashSet` in unit (inventory) order, and
/// `codegenAccessibilityList` emits that walk — so within a bucket,
/// first-insertion (unit) order wins, not name order. `units` holds
/// each unit's impls in declaration/def order (deduped by the caller).
#[must_use]
pub fn accessibility_order(units: &[Vec<String>]) -> Vec<String> {
    let mut insertion: Vec<String> = Vec::new();
    for unit in units {
        let walk = flex_media::hashmap_iteration_order(unit);
        for &i in &walk {
            if !insertion.contains(&unit[i]) {
                insertion.push(unit[i].clone());
            }
        }
    }
    flex_media::hashmap_iteration_order(&insertion)
        .into_iter()
        .map(|i| insertion[i].clone())
        .collect()
}

/// Harvest effects and inheriting styles over the reachable SWC
/// closure in Java `sources` append order (see module docs).
/// `initial_sources` are the driver input source names (the batch2
/// seed units, `CompilerAPI.java:1483-1508`).
pub(super) fn harvested_flex_init(
    swc: &crate::resolve::SwcLibpath,
    units: &[CompilationUnit],
    extra_roots: &[String],
    initial_sources: &[String],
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
                .flat_map(|unit| unit.definitions.iter().cloned()),
        )
        .chain(extra_roots.iter().cloned())
        .filter(|name| !name.contains('$'))
        .collect();
    let closure = super::reach::reachable_with_skins(swc, roots);
    let groups = super::wave_graph::unit_groups(swc, units, initial_sources, &closure);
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
