//! Assembly half of the SWC compile-input context: [`SwcContext::build`]
//! plus the per-step folds (script collection, name mappings, files,
//! def merge, resource-bundle index), so no single function nests the
//! whole six-step pipeline.

use std::collections::HashSet;

use super::{DefHit, FileRef, Linkage, MappingConflict, SwcContext};
use crate::cache::SwcCache;

/// One script row collected in assignment order (stable tiebreak input).
struct ScriptRow {
    order: usize,
    modtime: i64,
    rsl: bool,
    assignment: usize,
    lib_path: String,
    script: usize,
}

impl SwcContext {
    /// Build the context from cache locations with per-SWC linkages.
    ///
    /// `assignments` order is the insertion order (stable tiebreak);
    /// pass [`SwcCache`] load order (sorted paths) for
    /// deterministic results.
    #[must_use]
    pub fn build(cache: &SwcCache, assignments: &[(String, Linkage)]) -> Self {
        let mut ctx = SwcContext::default();

        let (scripts, loaded) = collect_scripts(cache, assignments);
        ctx.loaded = loaded;
        ctx.fold_name_mappings(cache, assignments);
        ctx.fold_files(cache, assignments);
        ctx.merge_defs(cache, assignments, scripts);
        ctx.index_resource_bundles();

        ctx
    }

    /// Fold name mappings (`uri`, `name`) → class name over assignments.
    /// Mirrors SwcGroup.updateNameMappings (first wins; Java throws
    /// ComponentDefinedTwice — here conflicts are recorded).
    fn fold_name_mappings(&mut self, cache: &SwcCache, assignments: &[(String, Linkage)]) {
        for (loc, _) in assignments {
            let Some(swc) = cache.get(loc) else {
                continue;
            };
            // Sorted by class name: `components` is a HashMap, and
            // first-wins mapping order (hence conflict order) must
            // not leak HashMap iteration order into outputs.
            let mut comps: Vec<_> = swc.catalog.components.values().collect();
            comps.sort_by(|a, b| a.class_name.cmp(&b.class_name));
            for comp in comps {
                let Some(uri) = comp.uri.clone() else {
                    continue;
                };
                if uri.is_empty() {
                    continue;
                }
                let name = comp.name.clone().unwrap_or_else(|| {
                    // NameFormatter.retrieveClassName: last segment.
                    comp.class_name
                        .rsplit(['.', ':'])
                        .next()
                        .unwrap_or(&comp.class_name)
                        .to_string()
                });
                let key = (uri.clone(), name.clone());
                if let Some(first) = self.name_mappings.get(&key) {
                    if *first != comp.class_name {
                        self.mapping_conflicts.push(MappingConflict {
                            uri,
                            name,
                            first_class: first.clone(),
                            second_class: comp.class_name.clone(),
                            second_swc: loc.clone(),
                        });
                    }
                } else {
                    self.name_mappings.insert(key, comp.class_name.clone());
                }
            }
        }
    }

    /// Fold `<files>` entries (newest mtime wins, like
    /// SwcGroup.updateFiles).
    fn fold_files(&mut self, cache: &SwcCache, assignments: &[(String, Linkage)]) {
        for (loc, _) in assignments {
            let Some(swc) = cache.get(loc) else {
                continue;
            };
            for (file_path, entry) in &swc.catalog.files {
                let replace = match self.files.get(file_path) {
                    // Newest copy wins; on a tie the later SWC wins (Java's
                    // map overwrite: the reference's locale bundle owners).
                    Some(current) => entry.modtime >= current.modtime,
                    None => true,
                };
                if replace {
                    self.files.insert(
                        file_path.clone(),
                        FileRef {
                            swc_location: loc.clone(),
                            file_path: file_path.clone(),
                            modtime: entry.modtime,
                        },
                    );
                }
            }
        }
    }

    /// Sort scripts (newest modtime first, RSL first on ties, then
    /// assignment order) and merge defs (first wins) plus the
    /// extern/include sets.
    fn merge_defs(
        &mut self,
        cache: &SwcCache,
        assignments: &[(String, Linkage)],
        mut scripts: Vec<ScriptRow>,
    ) {
        scripts.sort_by(|left, right| {
            right
                .modtime
                .cmp(&left.modtime)
                .then_with(|| right.rsl.cmp(&left.rsl))
                .then_with(|| left.order.cmp(&right.order))
        });

        let mut externs_all: HashSet<String> = HashSet::new();
        let mut includes_all: HashSet<String> = HashSet::new();
        for row in &scripts {
            let (loc, linkage) = &assignments[row.assignment];
            let Some(swc) = cache.get(loc) else {
                continue;
            };
            let Some(lib) = swc.catalog.libraries.get(&row.lib_path) else {
                continue;
            };
            let Some(script) = lib.scripts.get(row.script) else {
                continue;
            };
            match linkage {
                Linkage::External | Linkage::Rsl => {
                    externs_all.extend(script.defs.iter().cloned());
                }
                Linkage::Include => {
                    includes_all.extend(script.defs.iter().cloned());
                }
                Linkage::Library => {}
            }
            for def in &script.defs {
                let key = flex_ids::QName::parse_any(def).dotted().to_string();
                if self.merged.contains_key(&key) {
                    continue;
                }
                self.merged.insert(
                    key,
                    DefHit {
                        swc_location: loc.clone(),
                        library_path: row.lib_path.clone(),
                        script_name: script.name.clone(),
                        modtime: script.modtime,
                        signature_checksum: script.signature_checksum,
                        linkage: *linkage,
                        defs: script.defs.clone(),
                        deps: script
                            .deps
                            .iter()
                            .map(|d| (d.id.clone(), d.dep_type.clone()))
                            .collect(),
                    },
                );
                self.packages.insert(
                    flex_ids::QName::parse_any(def)
                        .package()
                        .as_str()
                        .to_string(),
                );
            }
        }
        self.externs = externs_all;
        self.includes = includes_all;
    }

    /// Index resource bundles (`locale/<locale>/<path>.<ext>`, extension
    /// form) over the merged files. Mirrors
    /// `CompilerSwcContext.updateResourceBundles`.
    fn index_resource_bundles(&mut self) {
        for (name, file) in &self.files.clone() {
            if !name.starts_with("locale/") {
                continue;
            }
            let rest = &name["locale/".len()..];
            let Some(slash) = rest.find('/') else {
                continue;
            };
            let locale = rest[..slash].to_string();
            let rb_path = &rest[slash + 1..];
            // Strip one extension (".properties", ".css", …).
            let stem = match rb_path.rfind('.') {
                Some(i) => &rb_path[..i],
                None => rb_path,
            };
            let dotted = stem.replace('/', ".");
            let qname = flex_ids::QName::parse_any(&dotted);
            let (ns, local) = (qname.package().as_str(), qname.local().as_str());
            self.rb_index
                .entry((ns.to_string(), local.to_string()))
                .or_default()
                .insert(locale, (file.swc_location.clone(), file.file_path.clone()));
        }
    }
}

/// Collect every script in assignment order plus the count of assignments
/// that resolved in the cache.
fn collect_scripts(cache: &SwcCache, assignments: &[(String, Linkage)]) -> (Vec<ScriptRow>, usize) {
    let mut scripts: Vec<ScriptRow> = Vec::new();
    let mut loaded = 0;
    for (assignment, (loc, linkage)) in assignments.iter().enumerate() {
        let Some(swc) = cache.get(loc) else {
            continue;
        };
        loaded += 1;
        let mut libs: Vec<_> = swc.catalog.libraries.iter().collect();
        libs.sort_by(|left, right| left.0.cmp(right.0));
        for (lib_path, lib) in libs {
            for (script, s) in lib.scripts.iter().enumerate() {
                scripts.push(ScriptRow {
                    order: scripts.len(),
                    modtime: s.modtime,
                    rsl: *linkage == Linkage::Rsl,
                    assignment,
                    lib_path: lib_path.clone(),
                    script,
                });
            }
        }
    }
    (scripts, loaded)
}
