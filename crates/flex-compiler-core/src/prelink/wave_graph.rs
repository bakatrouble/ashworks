//! Wave-graph adapter: port compilation units + SWC catalogs ->
//! [`super::wave_order::WaveUnit`] graph -> unit groups in Java
//! `sources` append order (see [`super::wave_order`] module docs).

use std::collections::{HashMap, HashSet};

use crate::CompilationUnit;

use super::wave_order::{WaveDep, WaveSim, WaveUnit};

fn dotted(name: &str) -> String {
    name.replace(':', ".")
}

/// One catalog script in wave-graph build order.
#[derive(Debug)]
pub(super) struct ScriptInfo {
    pub(super) defs: Vec<String>,
    pub(super) deps: Vec<(String, Option<String>)>,
}

fn is_player(location: &str) -> bool {
    std::path::Path::new(location)
        .file_name()
        .is_some_and(|name| name == "playerglobal.swc")
}

/// Catalog scripts in location/library/script order; player scripts
/// contribute pre-completed builtin defs only. The player scripts
/// (with deps) and the catalog component class names ride along for
/// the ticket simulation (`super::tickets`), which needs the full
/// playerglobal graph and the component exclusions.
pub(super) fn catalog_scripts(
    swc: &crate::resolve::SwcLibpath,
) -> (
    Vec<ScriptInfo>,
    HashSet<String>,
    Vec<ScriptInfo>,
    HashSet<String>,
) {
    let mut scripts: Vec<ScriptInfo> = Vec::new();
    let mut player_scripts: Vec<ScriptInfo> = Vec::new();
    let mut player_defs: HashSet<String> = HashSet::new();
    let mut components: HashSet<String> = HashSet::new();
    for location in swc.locations() {
        let Some(cached) = swc.cache_location(location) else {
            continue;
        };
        if !is_player(location) {
            for component in cached.catalog.components.values() {
                let class_name = dotted(&component.class_name);
                if !class_name.is_empty() {
                    components.insert(class_name);
                }
            }
        }
        let mut lib_paths: Vec<&String> = cached.catalog.libraries.keys().collect();
        lib_paths.sort();
        for path in lib_paths {
            let Some(lib) = cached.catalog.libraries.get(path) else {
                continue;
            };
            for script in &lib.scripts {
                let def_names: Vec<String> = script.defs.iter().map(|d| dotted(d)).collect();
                let deps = script
                    .deps
                    .iter()
                    .map(|d| (dotted(&d.id), d.dep_type.clone()))
                    .collect();
                if is_player(location) {
                    player_defs.extend(def_names.iter().cloned());
                    player_scripts.push(ScriptInfo {
                        defs: def_names,
                        deps,
                    });
                } else {
                    scripts.push(ScriptInfo {
                        defs: def_names,
                        deps,
                    });
                }
            }
        }
    }
    (scripts, player_defs, player_scripts, components)
}

fn category_slot(cat: char) -> Option<usize> {
    match cat {
        'i' => Some(0),
        'n' => Some(1),
        's' => Some(2),
        'e' => Some(3),
        _ => None,
    }
}

fn push_dep(
    wu: &mut WaveUnit,
    seen: &mut [HashSet<String>; 4],
    slot: usize,
    name: &str,
    dep: WaveDep,
) {
    if seen[slot].insert(name.to_string()) {
        match slot {
            0 => wu.inheritance.push(dep),
            1 => wu.namespaces.push(dep),
            2 => wu.types.push(dep),
            _ => wu.expressions.push(dep),
        }
    }
}

/// Definition-name resolution for the wave graph (app defs first,
/// then catalog scripts, then pre-completed player builtins —
/// mirroring `findDefinition`'s source preference order,
/// `CompilerAPI.java:3230-3257`).
struct Resolver {
    app_of: HashMap<String, usize>,
    script_of: HashMap<String, usize>,
    player_defs: HashSet<String>,
    app_count: usize,
}

impl Resolver {
    fn resolve(&self, name: &str) -> WaveDep {
        let name = dotted(name);
        if let Some(&app) = self.app_of.get(&name) {
            WaveDep {
                target: Some(app),
                done: false,
            }
        } else if let Some(&script) = self.script_of.get(&name) {
            WaveDep {
                target: Some(self.app_count + script),
                done: false,
            }
        } else if self.player_defs.contains(&name) {
            WaveDep {
                target: None,
                done: true,
            }
        } else {
            WaveDep {
                target: None,
                done: false,
            }
        }
    }
}

fn build_resolver(
    units: &[CompilationUnit],
    scripts: &[ScriptInfo],
    player_defs: HashSet<String>,
) -> Resolver {
    let mut script_of: HashMap<String, usize> = HashMap::new();
    for (i, script) in scripts.iter().enumerate() {
        for def in &script.defs {
            script_of.entry(def.clone()).or_insert(i);
        }
    }
    let mut app_of: HashMap<String, usize> = HashMap::new();
    for (i, unit) in units.iter().enumerate() {
        for def in &unit.definitions {
            app_of.entry(dotted(def)).or_insert(i);
        }
    }
    Resolver {
        app_of,
        script_of,
        player_defs,
        app_count: units.len(),
    }
}

fn build_wave_units(
    units: &[CompilationUnit],
    scripts: &[ScriptInfo],
    resolver: &Resolver,
) -> Vec<WaveUnit> {
    let mut wave_units: Vec<WaveUnit> = Vec::with_capacity(units.len() + scripts.len());
    for unit in units {
        let mut wu = WaveUnit {
            typeinfo_after: 2,
            ..WaveUnit::default()
        };
        let mut seen: [HashSet<String>; 4] = Default::default();
        for (index, dep) in unit.dependencies.iter().enumerate() {
            let kinds = unit.dependency_kinds.get(index).map_or("", String::as_str);
            for cat in kinds.chars() {
                if let Some(slot) = category_slot(cat) {
                    push_dep(&mut wu, &mut seen, slot, dep, resolver.resolve(dep));
                }
            }
        }
        wave_units.push(wu);
    }
    for script in scripts {
        let mut wu = WaveUnit {
            typeinfo_after: 1,
            ..WaveUnit::default()
        };
        let mut seen: [HashSet<String>; 4] = Default::default();
        for (id, dep_type) in &script.deps {
            let slot = dep_type
                .as_deref()
                .and_then(|t| t.chars().next())
                .and_then(category_slot);
            if let Some(slot) = slot {
                push_dep(&mut wu, &mut seen, slot, id, resolver.resolve(id));
            }
        }
        wave_units.push(wu);
    }
    wave_units
}

/// Seed the file-spec units, run batch2 waves, then PreLink skin
/// rounds (`PreLink.run` discovers skin sources from style
/// declarations; `CompilerAPI` re-batches each round).
fn seed_and_run(
    sim: &mut WaveSim,
    units: &[CompilationUnit],
    scripts: &[ScriptInfo],
    skins: &HashMap<String, Vec<String>>,
    initial_sources: &[String],
    resolver: &Resolver,
) {
    let initial: HashSet<&str> = initial_sources.iter().map(String::as_str).collect();
    let mut seeded = false;
    for (i, unit) in units.iter().enumerate() {
        if initial.contains(unit.source_name.as_str()) {
            sim.append(i);
            seeded = true;
        }
    }
    if !seeded && !units.is_empty() {
        sim.append(0);
    }
    loop {
        sim.run();
        let mut added = false;
        let order_snapshot: Vec<usize> = sim.order().to_vec();
        for &node in &order_snapshot {
            let defs: &[String] = if node < units.len() {
                &units[node].definitions
            } else {
                &scripts[node - units.len()].defs
            };
            for def in defs {
                if let Some(targets) = skins.get(&dotted(def)) {
                    for skin in targets {
                        if let Some(t) = resolver.resolve(skin).target {
                            added |= sim.append(t);
                        }
                    }
                }
            }
        }
        if !added {
            break;
        }
    }
}

fn collect_groups(
    sim: &WaveSim,
    units: &[CompilationUnit],
    scripts: &[ScriptInfo],
    closure: &HashSet<String>,
) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut emitted: HashSet<String> = HashSet::new();
    for &node in sim.order() {
        let defs: Vec<String> = if node < units.len() {
            units[node]
                .definitions
                .iter()
                .map(|d| dotted(d))
                .filter(|d| closure.contains(d))
                .collect()
        } else {
            scripts[node - units.len()]
                .defs
                .iter()
                .filter(|d| closure.contains(*d))
                .cloned()
                .collect()
        };
        if !defs.is_empty() {
            emitted.extend(defs.iter().cloned());
            groups.push(defs);
        }
    }
    // Remaining closure scripts (styles-body/-includes appends Java
    // makes after the waves) in catalog order.
    for script in scripts {
        let defs: Vec<String> = script
            .defs
            .iter()
            .filter(|d| closure.contains(*d) && !emitted.contains(*d))
            .cloned()
            .collect();
        if !defs.is_empty() {
            emitted.extend(defs.iter().cloned());
            groups.push(defs);
        }
    }
    groups
}

/// Build the wave graph and return unit groups (dotted defs per Java
/// unit) in `sources` append order, restricted to `closure` defs:
/// file-spec seed units first, batch2 wave appends, PreLink skin
/// rounds, then any remaining closure scripts in catalog order.
pub(super) fn unit_groups(
    swc: &crate::resolve::SwcLibpath,
    units: &[CompilationUnit],
    initial_sources: &[String],
    closure: &HashSet<String>,
) -> Vec<Vec<String>> {
    let (scripts, player_defs, ..) = catalog_scripts(swc);
    let resolver = build_resolver(units, &scripts, player_defs);
    let wave_units = build_wave_units(units, &scripts, &resolver);
    let mut sim = WaveSim::new(wave_units);
    let skins = super::reach::skin_map(swc);
    seed_and_run(
        &mut sim,
        units,
        &scripts,
        &skins,
        initial_sources,
        &resolver,
    );
    collect_groups(&sim, units, &scripts, closure)
}
