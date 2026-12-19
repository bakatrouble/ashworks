//! SWC-side reachability and manifest lookups for the styles body.
//!
//! [`reachable`] walks the linked SWCs' catalog dependencies from the compiled
//! units' references (every dependency kind, like the linker's traverse); the
//! styles body keeps only the type selectors whose class it reaches.
//! [`manifest`] maps `(namespace uri, name)` to the qualified class, as the
//! SWC catalogs' component entries do.

use std::collections::{HashMap, HashSet};

use crate::{CompilationUnit, SwcLibpath};

/// Reachability roots from compiled units: dependency edges to *used*
/// names only — kinds containing `i` (inheritance), `s` (types), or
/// `e` (expressions), mirroring the reference pull graph (an unused
/// import lands in no category and never pulls its unit, so e.g. an
/// unused `mx.controls.Alert` import must not seed the closure).
/// Namespace-only (`n`) and unclassified (`""`) edges pull nothing.
pub(super) fn root_deps(units: &[CompilationUnit]) -> Vec<String> {
    units
        .iter()
        .flat_map(|unit| {
            unit.deps
                .list
                .iter()
                .filter(|dep| {
                    dep.kind.contains(
                        flex_ids::DepKinds::INHERITANCE
                            | flex_ids::DepKinds::SIGNATURE
                            | flex_ids::DepKinds::EXPRESSION,
                    )
                })
                .map(|dep| dep.name.dotted().to_string())
        })
        .collect()
}

/// `(namespace uri, local name)` → dotted qualified class, over every loaded
/// SWC. First entry wins, with SWCs and entries sorted for determinism.
pub(super) fn manifest(swc: &SwcLibpath) -> HashMap<(String, String), String> {
    let mut map = HashMap::new();
    for location in swc.locations() {
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        let mut components: Vec<_> = cached.catalog.components.values().collect();
        components.sort_by(|a, b| a.class_name.cmp(&b.class_name));
        for component in components {
            if let (Some(uri), Some(name)) = (&component.uri, &component.name) {
                map.entry((uri.clone(), name.clone()))
                    .or_insert_with(|| component.class_name.replace(':', "."));
            }
        }
    }
    map
}

/// Whether the SWC at `location` defines at least one reachable name: an
/// unlinked library contributes no stylesheet blocks.
pub(super) fn swc_linked(swc: &SwcLibpath, location: &str, reachable: &HashSet<String>) -> bool {
    let Some(cached) = swc.cache_location(location) else {
        return false;
    };
    cached
        .catalog
        .libraries
        .values()
        .flat_map(|library| library.scripts.iter())
        .flat_map(|script| script.defs.iter())
        .any(|def| reachable.contains(&def.replace(':', ".")))
}

/// Dotted names of every definition the walk reaches from `roots`.
pub(super) fn reachable(swc: &SwcLibpath, roots: impl Iterator<Item = String>) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut visited_scripts: HashSet<(String, String, String)> = HashSet::new();
    let mut queue: Vec<String> = roots.collect();
    while let Some(def) = queue.pop() {
        let dotted = def.replace(':', ".");
        if seen.contains(&dotted) {
            continue;
        }
        // Local or unknown names have no SWC owner: nothing to walk.
        let Some(owner) = swc.lookup_def(&def) else {
            continue;
        };
        seen.insert(dotted);
        let script_key = (
            owner.swc_location.clone(),
            owner.library_path.clone(),
            owner.script_name.clone(),
        );
        if !visited_scripts.insert(script_key) {
            continue;
        }
        let Some(cached) = swc.cache_location(&owner.swc_location) else {
            continue;
        };
        let Some(library) = cached.catalog.libraries.get(&owner.library_path) else {
            continue;
        };
        let Some(script) = library.scripts.iter().find(|s| s.name == owner.script_name) else {
            continue;
        };
        for def in &script.defs {
            seen.insert(def.replace(':', "."));
        }
        queue.extend(script.deps.iter().map(|dep| dep.id.clone()));
    }
    seen
}

/// `skinClass` targets by qualified component class, from the linked
/// SWCs' `defaults.css` (`ClassReference` values on type selectors).
/// The reference walker reaches skins through style declarations, so a
/// component's skin (and everything it references, e.g. `Label` under
/// `ButtonSkin`) joins the closure.
pub(super) fn skin_map(swc: &SwcLibpath) -> HashMap<String, Vec<String>> {
    use flex_css::model::{CssValue, Rule};
    let manifest = manifest(swc);
    let resolve =
        |uri: &str, name: &str| manifest.get(&(uri.to_string(), name.to_string())).cloned();
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for location in swc.locations() {
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        let Some(bytes) = cached.archive.entries.get("defaults.css") else {
            continue;
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        let mut sheet = flex_css::parse_stylesheet(&text);
        flex_css::r#gen::qualify_sheet(&mut sheet, &resolve);
        for rule in &sheet.rules {
            let Rule::Style(style) = rule else { continue };
            for decl in &style.declarations {
                if flex_css::r#gen::dehyphenize(&decl.name) != "skinClass" {
                    continue;
                }
                let CssValue::Function { name, args } = &decl.value else {
                    continue;
                };
                if name != "ClassReference" {
                    continue;
                }
                let Some(skin) = args.first().map(|a| a.trim().trim_matches('"').to_string())
                else {
                    continue;
                };
                if skin == "null" || skin.is_empty() {
                    continue;
                }
                for selector in &style.selectors {
                    let subject = selector
                        .ast
                        .parts
                        .iter()
                        .rev()
                        .find(|part| part.type_name.is_some())
                        .or_else(|| selector.ast.parts.last());
                    if let Some(part) = subject
                        && let Some(class) = &part.type_name
                        && class.contains('.')
                    {
                        let entry = map.entry(class.clone()).or_default();
                        if !entry.contains(&skin) {
                            entry.push(skin.clone());
                        }
                    }
                }
            }
        }
    }
    map
}

/// `ClassReference` skins on legacy class subjects: bare `.class` and
/// `Type.class` single-compound selectors. Java's legacy conditional
/// selector path files those blocks under the bare class name, so
/// they are emitted even before the owning component is reachable;
/// the skins they name pull that component in on the next PreLink
/// round (`Button.emphasized` → `DefaultButtonSkin` → `Button`).
pub(super) fn legacy_class_subject_skins(
    swc: &SwcLibpath,
    locations: &HashSet<String>,
) -> Vec<String> {
    use flex_css::model::{CssValue, Rule};

    let manifest = manifest(swc);
    let resolve =
        |uri: &str, name: &str| manifest.get(&(uri.to_string(), name.to_string())).cloned();
    let mut skins = Vec::new();
    for location in swc.locations() {
        if !locations.contains(location.as_str()) {
            continue;
        }
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        let Some(bytes) = cached.archive.entries.get("defaults.css") else {
            continue;
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        let mut sheet = flex_css::parse_stylesheet(&text);
        flex_css::r#gen::qualify_sheet(&mut sheet, &resolve);
        for rule in &sheet.rules {
            let Rule::Style(style) = rule else { continue };
            let class_subject = style.selectors.iter().any(|selector| {
                let [part] = selector.ast.parts.as_slice() else {
                    return false;
                };
                part.id.is_none() && part.pseudo_classes.is_empty() && part.classes.len() == 1
            });
            if !class_subject {
                continue;
            }
            for decl in &style.declarations {
                if flex_css::r#gen::dehyphenize(&decl.name) != "skinClass" {
                    continue;
                }
                let CssValue::Function { name, args } = &decl.value else {
                    continue;
                };
                if name != "ClassReference" {
                    continue;
                }
                if let Some(skin) = args
                    .first()
                    .map(|arg| arg.trim().trim_matches('"').to_string())
                    && skin != "null"
                    && !skin.is_empty()
                {
                    skins.push(skin);
                }
            }
        }
    }
    skins.sort();
    skins.dedup();
    skins
}

/// [`reachable`] seeded to a fixpoint through `skinClass` targets: a
/// reached component pulls its skins, whose references pull more.
pub(super) fn reachable_with_skins(swc: &SwcLibpath, roots: Vec<String>) -> HashSet<String> {
    let skins = skin_map(swc);
    let mut roots = roots;
    let mut reached = reachable(swc, roots.iter().cloned());
    loop {
        let extra: Vec<String> = reached
            .iter()
            .flat_map(|class| skins.get(class).cloned().unwrap_or_default())
            .filter(|skin| !reached.contains(skin))
            .collect();
        if extra.is_empty() {
            break;
        }
        roots.extend(extra);
        reached = reachable(swc, roots.iter().cloned());
    }
    reached
}
