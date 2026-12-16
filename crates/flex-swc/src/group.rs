//! `SwcGroup` definition index — port of `SwcGroup.updateMaps`.
//!
//! Java semantics (`SwcGroup.updateMaps`): all scripts of all SWCs are
//! collected in SWC-insertion order, **stably sorted by `modtime`
//! descending**, and the first script claiming a def wins
//! (`def2script`). Newest SWC wins — not first-on-the-classpath. On equal
//! modtimes insertion order decides, so builds stay deterministic.
//!
//! The `CompilationUnit`-based tiebreak and the RSL-first tiebreak live in
//! [`crate::context::SwcContext`] (which knows linkages); this index keeps
//! the plain newest-wins rule. Shadowed (older) definitions are reported
//! via [`SwcGroup::superseded`]; Java only records them when cached
//! compilation units disagree (`getObsoleted`), which needs ASC output.

use std::collections::HashMap;

/// Where one `<def id>` came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefOwner {
    /// SWC location (path) owning the definition.
    pub swc_location: String,
    /// Library path inside the SWC (usually `library.swf`).
    pub library_path: String,
    /// `<script name>` holding the definition.
    pub script_name: String,
    /// Script `<mod>` time; the winner is the newest claimant.
    pub modtime: i64,
}

/// Definition index over a set of loaded SWCs.
#[derive(Debug, Default, Clone)]
pub struct SwcGroup {
    swcs: Vec<String>,
    def_index: HashMap<String, DefOwner>,
    /// Older claimants shadowed by the winner, per def
    /// (diagnostic; Java's `obsoleted` map needs ASC type info).
    superseded: HashMap<String, Vec<DefOwner>>,
    pub script_count: usize,
    pub def_count: usize,
}

impl SwcGroup {
    /// Build the group from already-loaded cache locations.
    ///
    /// `locations` order is the insertion order (stable tiebreak);
    /// [`crate::cache::SwcCache::load_recursive`] yields sorted paths.
    #[must_use]
    pub fn from_cache(cache: &crate::cache::SwcCache, locations: &[String]) -> Self {
        // (insertion order, modtime, location, library path, script index)
        let mut scripts: Vec<(usize, i64, String, String, usize)> = Vec::new();
        let mut order = 0usize;
        for loc in locations {
            let Some(swc) = cache.get(loc) else {
                continue;
            };
            // Library iteration in sorted path order for determinism
            // (HashMap order would make tiebreaks nondeterministic).
            let mut libs: Vec<_> = swc.catalog.libraries.iter().collect();
            libs.sort_by(|a, b| a.0.cmp(b.0));
            for (lib_path, lib) in libs {
                for (idx, script) in lib.scripts.iter().enumerate() {
                    scripts.push((order, script.modtime, loc.clone(), lib_path.clone(), idx));
                    order += 1;
                }
            }
        }
        // Stable sort: newest modtime first (mirrors the Java comparator,
        // which returns 1 when script1 is older).
        scripts.sort_by_key(|a| std::cmp::Reverse(a.1));

        let mut group = SwcGroup::default();
        for loc in locations {
            if cache.get(loc).is_some() && !group.swcs.contains(loc) {
                group.swcs.push(loc.clone());
            }
        }
        for (_, modtime, loc, lib_path, script_idx) in &scripts {
            let Some(swc) = cache.get(loc) else {
                continue;
            };
            let Some(lib) = swc.catalog.libraries.get(lib_path) else {
                continue;
            };
            let Some(script) = lib.scripts.get(*script_idx) else {
                continue;
            };
            group.script_count += 1;
            group.def_count += script.defs.len();
            for def in &script.defs {
                let owner = DefOwner {
                    swc_location: loc.clone(),
                    library_path: lib_path.clone(),
                    script_name: script.name.clone(),
                    modtime: *modtime,
                };
                if let Some(winner) = group.def_index.get(def) {
                    // An older (or equally old but earlier) claimant is
                    // shadowed; record it for diagnostics.
                    if winner.modtime >= *modtime {
                        group.superseded.entry(def.clone()).or_default().push(owner);
                    }
                } else {
                    group.def_index.insert(def.clone(), owner);
                }
            }
        }
        group
    }

    #[must_use]
    pub fn swc_count(&self) -> usize {
        self.swcs.len()
    }

    #[must_use]
    pub fn swcs(&self) -> &[String] {
        &self.swcs
    }

    /// Older claimants shadowed by the index winner, per def id.
    #[must_use]
    pub fn superseded(&self) -> &HashMap<String, Vec<DefOwner>> {
        &self.superseded
    }

    /// Look up a definition id (colon form, e.g. `mx.controls:Button`).
    #[must_use]
    pub fn lookup_def(&self, id: &str) -> Option<&DefOwner> {
        // `SwcLibrary.getSymbol` normalizes `:` → `.`; accept both.
        if let Some(hit) = self.def_index.get(id) {
            return Some(hit);
        }
        let dotted = id.replace(':', ".");
        self.def_index.get(&dotted)
    }

    /// First-wins iteration handle over the merged definition index.
    ///
    /// Yields `(def id, owner)` for every winning definition in sorted-def
    /// order (deterministic; the underlying map has no order). Lets callers
    /// such as `mxmlc-cli` link seeding walk the winners without re-walking
    /// `CachedSwc.catalog.libraries` — the same fields [`SwcGroup::from_cache`]
    /// already merged.
    pub fn iter_defs(&self) -> impl Iterator<Item = (&String, &DefOwner)> {
        // The index holds thousands of entries at most; collect + sort per
        // call keeps the handle allocation-free at the type level and the
        // order stable across runs.
        let mut defs: Vec<(&String, &DefOwner)> = self.def_index.iter().collect();
        defs.sort_by(|a, b| a.0.cmp(b.0));
        defs.into_iter()
    }

    /// Number of winning definitions in the merged index (shadowed claimants
    /// in [`SwcGroup::superseded`] excluded).
    #[must_use]
    pub fn def_total(&self) -> usize {
        self.def_index.len()
    }
}
