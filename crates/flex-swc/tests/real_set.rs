#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]
//! Whole-tree verification over the real binary SDK:
//! `.../apache-flex-sdk-4.16.1-bin/frameworks/**/*.swc` (~430 files).
//!
//! Run: `cargo test -p flex-swc --test real_set -- --nocapture`.
//! Root defaults to the shared locator's install path, overridable
//! with `FLEX_SDK_BIN`. Skips (visibly) when the tree is absent so
//! plain `cargo test` stays hermetic.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use flex_swc::{SwcArchive, SwcCache, SwcCatalog, SwcGroup};

fn sdk_root() -> PathBuf {
    // `FLEX_SDK_BIN` override, else the shared locator (FLEX-268).
    std::env::var("FLEX_SDK_BIN").map_or_else(
        |_| golden_harness::reference_sdk::reference_sdk_home_lossy().join("frameworks"),
        PathBuf::from,
    )
}

/// Collect `.swc` files under `dir` in sorted-entry DFS order.
/// Cycle policy mirrors `support/scan.rs::collect_swcs`: symlinked
/// directories are followed, but each canonical directory is
/// visited at most once per top-level call, so a stray cyclic link
/// in the installed SDK terminates instead of descending forever.
fn collect_swc_files(dir: &Path, out: &mut Vec<PathBuf>) {
    collect_swc_files_seen(dir, out, &mut HashSet::new());
}

fn collect_swc_files_seen(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    let canonical = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if !seen.insert(canonical) {
        return;
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("read frameworks dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_swc_files_seen(&p, out, seen);
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("swc"))
            && !p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with("-generated.swc"))
        {
            out.push(p);
        }
    }
}

/// Spot-check defs for the cache/group lookup stage.
const GROUP_PROBES: &[&str] = &[
    "mx.controls:Button",
    "spark.components:Button",
    "flash.display:Sprite",
];

/// Running tallies over the whole tree (field names, not locals, so the
/// `scripts`/`defs`/`deps` triple never trips `similar_names`).
#[derive(Default)]
struct TreeStats {
    catalog_ok: usize,
    catalog_fail: Vec<String>,
    swf_entries: usize,
    swf_ok: usize,
    swf_fail: Vec<String>,
    scripts: usize,
    definitions: usize,
    dependencies: usize,
    with_components: usize,
    components: usize,
    with_digests: usize,
    with_metadata: usize,
    with_files: usize,
    file_entries: usize,
    swc_versions: HashMap<String, usize>,
    flex_versions: HashMap<String, usize>,
    feature_present: HashMap<&'static str, usize>,
}

impl TreeStats {
    /// Open one SWC and parse its catalog, recording failures.
    fn verify_entry(&mut self, path: &Path) -> Option<(SwcArchive, SwcCatalog)> {
        let archive = match SwcArchive::open(path) {
            Ok(a) => a,
            Err(e) => {
                self.catalog_fail
                    .push(format!("{}: open: {e}", path.display()));
                return None;
            }
        };
        let catalog = match archive.parse_catalog() {
            Ok(c) => c,
            Err(e) => {
                self.catalog_fail
                    .push(format!("{}: catalog: {e}", path.display()));
                return None;
            }
        };
        self.catalog_ok += 1;
        Some((archive, catalog))
    }

    /// Tally one parsed catalog (versions, features, defs, digests).
    fn tally_catalog(&mut self, catalog: &SwcCatalog) {
        *self
            .swc_versions
            .entry(catalog.versions.lib_version.clone().unwrap_or_default())
            .or_insert(0) += 1;
        *self
            .flex_versions
            .entry(format!(
                "{}/{}",
                catalog.versions.flex_version.as_deref().unwrap_or("?"),
                catalog.versions.flex_build.as_deref().unwrap_or("?")
            ))
            .or_insert(0) += 1;
        for (flag, key) in [
            (catalog.features.script_deps, "script-deps"),
            (catalog.features.external_deps, "external-deps"),
            (catalog.features.debug, "debug"),
            (catalog.features.components, "components"),
            (catalog.features.files, "files"),
        ] {
            if flag {
                *self.feature_present.entry(key).or_insert(0) += 1;
            }
        }

        self.scripts += catalog.script_count();
        self.definitions += catalog.def_count();
        self.dependencies += catalog
            .libraries
            .values()
            .flat_map(|l| l.scripts.iter())
            .map(|s| s.deps.len())
            .sum::<usize>();
        if !catalog.components.is_empty() {
            self.with_components += 1;
            self.components += catalog.components.len();
        }
        if catalog.libraries.values().any(|l| !l.digests.is_empty()) {
            self.with_digests += 1;
        }
        if catalog.libraries.values().any(|l| !l.metadata.is_empty()) {
            self.with_metadata += 1;
        }
        if !catalog.files.is_empty() {
            self.with_files += 1;
            self.file_entries += catalog.files.len();
        }
    }

    /// Verify every embedded `*.swf` header through a full Ruffle load.
    fn verify_payloads(&mut self, path: &Path, archive: &SwcArchive) {
        let mut swf_names: Vec<String> = archive
            .entry_names()
            .into_iter()
            .filter(|n| {
                Path::new(n)
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("swf"))
            })
            .map(str::to_string)
            .collect();
        swf_names.sort();
        assert!(
            !swf_names.is_empty(),
            "{}: swc without any .swf entry",
            path.display()
        );
        for name in swf_names {
            self.swf_entries += 1;
            match archive.verify_library_swf(&name) {
                Ok(_) => self.swf_ok += 1,
                Err(e) => self
                    .swf_fail
                    .push(format!("{}!{name}: {e}", path.display())),
            }
        }
    }
}

/// Load the whole tree into the cache (retaining everything: the default
/// FIFO cap is 66, like Java's `CACHE_MAX_SIZE`) and build the group; the
/// second pass must be a pure mtime-hit.
fn load_tree_group(root: &Path, total: usize) -> (SwcCache, SwcGroup, Vec<String>) {
    let mut cache = SwcCache::new();
    cache.max_entries = None;
    let locs = cache
        .load_recursive(root)
        .expect("load_recursive over real tree");
    assert_eq!(locs.len(), total, "cache skipped files");
    let locs2 = cache.load_recursive(root).expect("reload");
    assert_eq!(locs2.len(), total);
    let group = SwcGroup::from_cache(&cache, &locs);
    assert_eq!(group.swc_count(), total);
    (cache, group, locs)
}

fn print_tree_report(stats: &TreeStats, total: usize, group: &SwcGroup) {
    println!("real-set: swc files enumerated : {total}");
    println!(
        "real-set: catalogs parsed       : {}/{}",
        stats.catalog_ok, total
    );
    println!(
        "real-set: library.swf verified  : {}/{}",
        stats.swf_ok, stats.swf_entries
    );
    println!(
        "real-set: scripts/defs/deps     : {}/{}/{}",
        stats.scripts, stats.definitions, stats.dependencies
    );
    println!("real-set: swc versions          : {:?}", stats.swc_versions);
    println!(
        "real-set: flex versions(build)  : {:?}",
        stats.flex_versions
    );
    println!(
        "real-set: features present      : {:?}",
        stats.feature_present
    );
    println!(
        "real-set: components            : {} defs in {} swcs",
        stats.components, stats.with_components
    );
    println!(
        "real-set: swcs with digests     : {}/{}",
        stats.with_digests, total
    );
    println!(
        "real-set: swcs with keep-meta   : {}/{}",
        stats.with_metadata, total
    );
    println!(
        "real-set: file entries          : {} in {} swcs",
        stats.file_entries, stats.with_files
    );
    for probe in GROUP_PROBES {
        let owner = group.lookup_def(probe).unwrap();
        println!(
            "real-set: lookup {probe} -> {} ({})",
            owner.swc_location, owner.script_name
        );
    }
    if !stats.catalog_fail.is_empty() {
        println!("real-set FAILURES (catalog):");
        for f in &stats.catalog_fail {
            println!("  {f}");
        }
    }
    if !stats.swf_fail.is_empty() {
        println!("real-set FAILURES (swf):");
        for f in &stats.swf_fail {
            println!("  {f}");
        }
    }
}

#[test]
fn real_frameworks_tree_parses_end_to_end() {
    let root = sdk_root();
    if !root.exists() {
        golden_harness::reference_sdk::log_reference_skip("flex-swc real_set");
        return;
    }

    // --- 1. Enumerate (recursive: libs/air, libs/player/*, locale/*, ...).
    let mut files = Vec::new();
    collect_swc_files(&root, &mut files);
    let total = files.len();
    assert!(total > 400, "expected ~430 swcs, found {total}");

    // --- 2. Per-SWC: open ZIP, parse catalog.xml, verify every *.swf header.
    let mut stats = TreeStats::default();
    for f in &files {
        let Some((archive, catalog)) = stats.verify_entry(f) else {
            continue;
        };
        stats.tally_catalog(&catalog);
        stats.verify_payloads(f, &archive);
    }

    // --- 3. Cache + group layers over the whole tree.
    let (_cache, group, _locs) = load_tree_group(&root, total);

    // Spot-check first-SWC-wins lookup against known real defs.
    for probe in GROUP_PROBES {
        assert!(
            group.lookup_def(probe).is_some(),
            "group lookup missed {probe}"
        );
    }

    // --- 4. Report.
    print_tree_report(&stats, total, &group);

    assert!(
        stats.catalog_fail.is_empty(),
        "{} catalog failures",
        stats.catalog_fail.len()
    );
    assert!(
        stats.swf_fail.is_empty(),
        "{} swf failures",
        stats.swf_fail.len()
    );
    assert_eq!(stats.catalog_ok, total);
    assert_eq!(stats.swf_ok, stats.swf_entries);
}

#[cfg(unix)]
#[test]
fn collect_swc_files_cyclic_symlink_terminates_once() {
    let root = std::env::temp_dir().join(format!("flex_swc_realset_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let libs = root.join("libs");
    std::fs::create_dir_all(libs.join("nested")).expect("scratch dirs");
    for rel in ["libs/a.swc", "libs/nested/b.SWC", "libs/x-generated.swc"] {
        std::fs::write(root.join(rel), b"").expect("touch");
    }
    // Incident shape: libs/libs -> libs.
    std::os::unix::fs::symlink(&libs, libs.join("libs")).expect("cyclic symlink");

    let mut out = Vec::new();
    collect_swc_files(&root, &mut out);
    let canonical: std::collections::HashSet<PathBuf> = out
        .iter()
        .map(|p| p.canonicalize().expect("canonical"))
        .collect();
    assert_eq!(out.len(), 2, "each real swc exactly once: {out:?}");
    assert!(canonical.contains(&libs.join("a.swc").canonicalize().expect("canonical")));
    assert!(canonical.contains(&libs.join("nested/b.SWC").canonicalize().expect("canonical")));
    let _ = std::fs::remove_dir_all(&root);
}
