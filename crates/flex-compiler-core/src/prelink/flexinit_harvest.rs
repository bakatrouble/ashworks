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
//! Unit order is the `sources` append order of the batch2 waves
//! (`flex2/compiler/CompilerAPI.java:413-425,3261-3265`), computed by
//! [`super::wave_graph::unit_groups`]; the closure itself is the
//! reachable-with-skins set [`super::harvest::harvested_metadata`]
//! uses. Without an SWC libpath the harvest is empty (the hermetic
//! defaults in `codegen::flex_init` apply).

use std::collections::{BTreeMap, HashMap};

use crate::CompilationUnit;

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
