//! Dependency computation: a port of
//! `SwcDependencyUtil.getSwcDependencyInfo` plus
//! `SwcDependencyInfoImpl`/`DependencyGraph`/
//! `Algorithms.topologicalSort`, with the Java hash-collection
//! iteration orders simulated by [`crate::swcdepends::javahash`].

use std::collections::{HashMap, HashSet, VecDeque};

use crate::swcdepends::javahash::{JavaHashMap, java_string_cmp};
use crate::swcdepends::swc_load::{LoadedLibrary, LoadedSwc};

/// One external script's record (`SwcExternalScriptInfoImpl`):
/// dependency types (a Java `HashSet`, `null` type allowed) and
/// resolving SWCs (a Java `HashSet`).
struct ExternalInfo {
    /// dep name -> types present (set semantics via map keys)
    types: HashMap<String, JavaHashMap>,
    /// dep name -> resolving locations, insertion order kept
    /// in the value set; the outer map's iteration is the
    /// Java `HashMap` order.
    resolving: JavaHashMap,
    resolving_sets: HashMap<String, JavaHashMap>,
    /// TreeMap key order (Java `String` order).
    sorted_deps: Vec<String>,
}

impl ExternalInfo {
    fn new() -> Self {
        ExternalInfo {
            types: HashMap::new(),
            resolving: JavaHashMap::new(),
            resolving_sets: HashMap::new(),
            sorted_deps: Vec::new(),
        }
    }

    fn add_script_dependency_type(&mut self, script: &str, dep_type: Option<&str>) {
        if !self.types.contains_key(script) {
            self.types.insert(script.to_string(), JavaHashMap::new());
            let pos = self
                .sorted_deps
                .binary_search_by(|a| java_string_cmp(a, script))
                .unwrap_or_else(|i| i);
            self.sorted_deps.insert(pos, script.to_string());
        }
        let key = dep_type.unwrap_or("\0null");
        if let Some(set) = self.types.get_mut(script) {
            set.put(key);
        }
    }

    fn add_resolving_swc(&mut self, script: &str, location: &str) {
        self.resolving.put(script);
        self.resolving_sets
            .entry(script.to_string())
            .or_default()
            .put(location);
    }

    /// `getExternalScripts(resolvedSwc)`: a fresh Java
    /// `HashSet` built by walking `scriptToSwcs` in map order.
    fn external_scripts_for(&self, resolved: &str) -> Vec<String> {
        let mut out = JavaHashMap::new();
        for script in self.resolving.iteration_order() {
            if self
                .resolving_sets
                .get(&script)
                .is_some_and(|s| s.contains(resolved))
            {
                out.put(&script);
            }
        }
        out.iteration_order()
    }

    /// `getExternalScripts()` (TreeMap key set, Java order).
    fn all_externals(&self) -> &[String] {
        &self.sorted_deps
    }

    fn types_of(&self, script: &str) -> Vec<String> {
        self.types
            .get(script)
            .map_or_else(Vec::new, super::javahash::JavaHashMap::iteration_order)
    }
}

/// Reference to one script for `getOriginalSwc` rule checks.
#[derive(Clone, Copy)]
struct ScriptRef {
    swc: usize,
    modtime: i64,
    has_signed_digest: bool,
    swc_creation: i64,
}

struct Graph {
    /// Vertex ids are group indices (insertion order).
    successors: Vec<Vec<usize>>,
    /// Per-vertex predecessor sets (`HashSet<Vertex>(5)`
    /// order), keyed by the tail's location string (the
    /// `Vertex.hashCode` is its weight's hash).
    predecessors: Vec<JavaHashMap>,
    locations: Vec<String>,
}

impl Graph {
    fn add_dependency(&mut self, head: usize, tail: usize) {
        if head == tail {
            return;
        }
        let tail_loc = self.locations[tail].clone();
        if self.predecessors[head].contains(&tail_loc) {
            return;
        }
        self.predecessors[head].put(&tail_loc);
        self.successors[tail].push(head);
    }

    fn topological_order(&self) -> Vec<usize> {
        let n = self.successors.len();
        let mut indegree: Vec<usize> = self.predecessors.iter().map(JavaHashMap::len).collect();
        let mut queue: VecDeque<usize> = VecDeque::new();
        for (i, &deg) in indegree.iter().enumerate() {
            if deg == 0 {
                queue.push_back(i);
            }
        }
        let mut order = Vec::with_capacity(n);
        while let Some(v) = queue.pop_front() {
            order.push(v);
            for &succ in &self.successors[v] {
                indegree[succ] -= 1;
                if indegree[succ] == 0 {
                    queue.push_back(succ);
                }
            }
        }
        order
    }

    /// `getDependencies(name)`: `LinkedHashSet` over the
    /// predecessors set iteration, as group indices.
    fn dependencies_of(&self, v: usize) -> Vec<usize> {
        self.predecessors[v]
            .iteration_order()
            .iter()
            .filter_map(|k| self.locations.iter().position(|l| l == k))
            .collect()
    }
}

/// Dependency order within one script's set (`depTypeMap`
/// iteration): distinct types in Java `HashMap` order of
/// first appearance, each type's deps in its `HashSet` order.
fn typed_deps(script_deps: &[(Option<String>, String)]) -> Vec<(Option<String>, Vec<String>)> {
    let mut type_keys: Vec<Option<String>> = Vec::new();
    let mut seen: HashSet<Option<String>> = HashSet::new();
    for (t, _) in script_deps {
        if seen.insert(t.clone()) {
            type_keys.push(t.clone());
        }
    }
    let mut order_map = JavaHashMap::new();
    for t in &type_keys {
        order_map.put(t.as_deref().unwrap_or("\0null"));
    }
    let ordered_types = order_map.iteration_order();
    let mut out: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for key in ordered_types {
        let ty = if key == "\0null" { None } else { Some(key) };
        let mut set = JavaHashMap::new();
        for (t, id) in script_deps {
            if *t == ty {
                set.put(id);
            }
        }
        out.push((ty, set.iteration_order()));
    }
    out
}

fn def_map_of(swc: &LoadedSwc, swc_index: usize) -> HashMap<String, ScriptRef> {
    let mut map: HashMap<String, ScriptRef> = HashMap::new();
    for lib in libraries_in_order(&swc.libraries) {
        for script in &lib.scripts {
            for def in &script.defs {
                map.insert(
                    def.clone(),
                    ScriptRef {
                        swc: swc_index,
                        modtime: script.modtime,
                        has_signed_digest: lib.has_signed_sha256,
                        swc_creation: swc.last_modified,
                    },
                );
            }
        }
    }
    map
}

/// Libraries arrive pre-ordered from the loader (Java
/// `HashMap` order); this identity helper keeps the port
/// readable against the Java loops.
fn libraries_in_order(libs: &[LoadedLibrary]) -> &[LoadedLibrary] {
    libs
}

/// `getOriginalSwc` (`SwcDependencyUtil.java:298-344`).
fn get_original_swcs(resolving: &[ScriptRef]) -> Option<ScriptRef> {
    let mut original: Option<ScriptRef> = None;
    let mut newest: Option<ScriptRef> = None;
    let mut oldest_creation = i64::MAX;
    let mut newest_time = i64::MAX;
    let mut all_equal = true;
    for script in resolving {
        if newest.is_none() {
            newest = Some(*script);
            newest_time = script.modtime;
        } else if script.modtime != newest_time {
            all_equal = false;
            if script.modtime > newest_time {
                newest = Some(*script);
                newest_time = script.modtime;
            }
        }
        if all_equal {
            if script.has_signed_digest {
                original = Some(*script);
            } else if original.is_none() && script.swc_creation < oldest_creation {
                oldest_creation = script.swc_creation;
                original = Some(*script);
            }
        }
    }
    if all_equal { original } else { newest }
}

/// The computed dependency dump model: topo order plus, per
/// SWC index, its externals record.
pub struct DepInfo {
    pub order: Vec<usize>,
    graph: Graph,
    externals: Vec<ExternalInfo>,
}

impl DepInfo {
    #[must_use]
    pub fn dependencies_of(&self, v: usize) -> Vec<usize> {
        self.graph.dependencies_of(v)
    }
    #[must_use]
    pub fn external_scripts_for(&self, v: usize, dep: usize, location: &str) -> Vec<String> {
        let _ = dep;
        self.externals[v].external_scripts_for(location)
    }
    #[must_use]
    pub fn types_of(&self, v: usize, script: &str) -> Vec<String> {
        self.externals[v].types_of(script)
    }
}

/// `SwcDependencyUtil.getSwcDependencyInfo`.
#[must_use]
#[expect(
    clippy::cognitive_complexity,
    reason = "literal port of the single-pass resolution in SwcDependencyUtil.java:74-279"
)]
pub fn compute(group: &[LoadedSwc], desired_types: Option<&[String]>, minimize: bool) -> DepInfo {
    let n = group.len();
    let type_filter: Option<HashSet<&str>> =
        desired_types.map(|ts| ts.iter().map(String::as_str).collect());

    // swcDefMap / swcExternMap: HashMap(numberLoaded) order.
    let mut def_maps: Vec<HashMap<String, ScriptRef>> = Vec::with_capacity(n);
    let mut externals: Vec<ExternalInfo> = Vec::with_capacity(n);
    let mut extern_map = JavaHashMap::with_capacity(n);
    let mut def_map_order = JavaHashMap::with_capacity(n);
    for (idx, swc) in group.iter().enumerate() {
        def_map_order.put(&swc.location);
        extern_map.put(&swc.location);
        def_maps.push(def_map_of(swc, idx));
    }
    let loc_index: HashMap<&str, usize> = group
        .iter()
        .enumerate()
        .map(|(i, s)| (s.location.as_str(), i))
        .collect();

    for (idx, swc) in group.iter().enumerate() {
        let mut info = ExternalInfo::new();
        for lib in libraries_in_order(&swc.libraries) {
            for script in &lib.scripts {
                for (ty, deps) in typed_deps(&script.deps) {
                    if let Some(filter) = &type_filter
                        && !ty.as_deref().is_some_and(|t| filter.contains(t))
                    {
                        continue;
                    }
                    for dep in &deps {
                        if !def_maps[idx].contains_key(dep) {
                            info.add_script_dependency_type(dep, ty.as_deref());
                        }
                    }
                }
            }
        }
        externals.push(info);
    }

    let mut graph = Graph {
        successors: vec![Vec::new(); n],
        predecessors: (0..n).map(|_| JavaHashMap::with_capacity(5)).collect(),
        locations: group.iter().map(|s| s.location.clone()).collect(),
    };

    // Resolve externals in swcExternMap order.
    let mut dependency_map: Vec<JavaHashMap> = (0..n).map(|_| JavaHashMap::new()).collect();
    for loc in extern_map.iteration_order() {
        let Some(&idx) = loc_index.get(loc.as_str()) else {
            continue;
        };
        let extern_names: Vec<String> = externals[idx].all_externals().to_vec();
        for extern_name in &extern_names {
            let mut resolving: Vec<ScriptRef> = Vec::new();
            for loc2 in def_map_order.iteration_order() {
                let Some(&idx2) = loc_index.get(loc2.as_str()) else {
                    continue;
                };
                if idx2 == idx {
                    continue;
                }
                if let Some(script) = def_maps[idx2].get(extern_name) {
                    if minimize {
                        resolving.push(*script);
                    } else {
                        graph.add_dependency(idx, idx2);
                        externals[idx].add_resolving_swc(extern_name, &loc2);
                    }
                }
            }
            if minimize && let Some(chosen) = get_original_swcs(&resolving) {
                dependency_map[idx].put(&group[chosen.swc].location);
                externals[idx].add_resolving_swc(extern_name, &group[chosen.swc].location.clone());
            }
        }
    }

    if minimize {
        for loc in extern_map.iteration_order() {
            let Some(&idx) = loc_index.get(loc.as_str()) else {
                continue;
            };
            remove_dependency_subsets(&externals[idx], &mut dependency_map[idx]);
            for dep_loc in dependency_map[idx].iteration_order() {
                if let Some(&dep_idx) = loc_index.get(dep_loc.as_str()) {
                    graph.add_dependency(idx, dep_idx);
                }
            }
        }
    }

    let order = graph.topological_order();
    DepInfo {
        order,
        graph,
        externals,
    }
}

fn remove_dependency_subsets(info: &ExternalInfo, dependency_set: &mut JavaHashMap) {
    let deps = dependency_set.iteration_order();
    let mut cache: HashMap<String, HashSet<String>> = HashMap::new();
    let mut remove: Vec<String> = Vec::new();
    for dep1 in &deps {
        for dep2 in &deps {
            if dep1 == dep2 {
                continue;
            }
            let e1 = cache
                .entry(dep1.clone())
                .or_insert_with(|| info.external_scripts_for(dep1).into_iter().collect())
                .clone();
            let e2 = cache
                .entry(dep2.clone())
                .or_insert_with(|| info.external_scripts_for(dep2).into_iter().collect())
                .clone();
            if e2.len() > e1.len() && e1.iter().all(|x| e2.contains(x)) {
                remove.push(dep1.clone());
                break;
            }
        }
    }
    for loc in remove {
        dependency_set.remove(&loc);
    }
}
