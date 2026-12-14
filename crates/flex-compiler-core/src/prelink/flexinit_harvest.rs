//! FlexInit effect-trigger / inheriting-style harvest over the SWC
//! closure (`flex2.tools.PreLink.processInitClass` port).
//!
//! Java unions `u.effectTriggers` and `u.styles.getInheritingStyles()`
//! over every compilation unit in the batch inventory
//! (`flex2/tools/PreLink.java:1013,1016`), then emits them sorted by
//! trigger name (`TreeMap`, `PreLink.java:983`) and in `HashSet`
//! iteration order for styles (`PreLink.java:984,1762-1788`). The
//! inventory at that point is the units compiled before `postRun`:
//! roots, their dependency closure, and the generated `_Styles` unit
//! (`CompilerAPI.java:1571-1613`). Mirrored here by the same
//! reachable-with-skins closure [`super::harvest::harvested_metadata`]
//! uses for accessibility/remote-class/mixin harvests, seeded with the
//! styles-body references plus `-includes` classes. Empty without an
//! SWC libpath (the hermetic defaults in `codegen::flex_init` apply).

use std::collections::{BTreeMap, HashMap};

use crate::CompilationUnit;

/// Harvested FlexInit registration surface for one generated batch.
#[derive(Debug, Clone, Default)]
pub(super) struct FlexInitHarvest {
    /// `(trigger, event)` pairs in `TreeMap` (trigger-name) order.
    pub effect_triggers: Vec<(String, String)>,
    /// Inheriting style names in Java `HashSet` iteration order.
    pub inheriting_styles: Vec<String>,
}

/// `[Effect]` triggers and inheriting `[Style]` names over the
/// reachable SWC closure (see module docs). Classes are visited in
/// sorted-def order, matching [`super::harvest::harvested_metadata`].
pub(super) fn harvested_flex_init(
    swc: &crate::resolve::SwcLibpath,
    units: &[CompilationUnit],
    extra_roots: &[String],
) -> FlexInitHarvest {
    // class -> [(trigger, event)] / [style names], ABC encounter order.
    let mut effects: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut styles: HashMap<String, Vec<String>> = HashMap::new();
    for location in swc.locations() {
        let path = std::path::Path::new(location);
        if let Ok(entries) = flex_swc::class_effect_triggers_from_swc(path) {
            for (class, trigger, event) in entries {
                effects.entry(class).or_default().push((trigger, event));
            }
        }
        if let Ok(entries) = flex_swc::class_inheriting_styles_from_swc(path) {
            for (class, name) in entries {
                styles.entry(class).or_default().push(name);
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
    let reachable = super::reach::reachable_with_skins(swc, roots);
    let mut defs: Vec<String> = reachable.into_iter().collect();
    defs.sort();
    // TreeMap putAll over the closure (Java PreLink.java:983,1013).
    let mut triggers: BTreeMap<String, String> = BTreeMap::new();
    for def in &defs {
        if let Some(entries) = effects.get(def) {
            for (trigger, event) in entries {
                triggers.insert(trigger.clone(), event.clone());
            }
        }
    }
    // HashSet union (PreLink.java:984,1016); emitted in HashSet order.
    let mut insertion: Vec<String> = Vec::new();
    for def in &defs {
        if let Some(names) = styles.get(def) {
            for name in names {
                if !insertion.contains(name) {
                    insertion.push(name.clone());
                }
            }
        }
    }
    let inheriting_styles = flex_media::hashmap_iteration_order(&insertion)
        .into_iter()
        .map(|index| insertion[index].clone())
        .collect();
    FlexInitHarvest {
        effect_triggers: triggers.into_iter().collect(),
        inheriting_styles,
    }
}
