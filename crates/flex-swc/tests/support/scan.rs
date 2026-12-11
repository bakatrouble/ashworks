#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]
//! Shared corpus harness for `compile_inputs`: root discovery,
//! default-config linkage roles, per-SWC tallying and the merged-context
//! probe/report/staleness checks. Included via `#[path]` from
//! `tests/compile_inputs.rs`; assertions and golden pins are unchanged.

use std::path::{Path, PathBuf};

use flex_swc::{
    parse_catalog_xml_strict, verify_library_digest, DigestVerdict, LibrarySwfIndex, Linkage,
    SwcArchive, SwcCache, SwcCatalog,
};

pub(crate) fn samples_root() -> PathBuf {
    PathBuf::from("/home/user/tmp/flex-samples/swc")
}

pub(crate) fn sdk_frameworks_root() -> PathBuf {
    PathBuf::from("/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks")
}

pub(crate) fn collect_swcs(root: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(root)
        .expect("read swc root")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_swcs(&p, out);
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

/// The ten `runtime-shared-library-path` SWCs of the default config.
const RSL_SWCS: &[&str] = &[
    "framework.swc",
    "textlayout.swc",
    "spark.swc",
    "sparkskins.swc",
    "rpc.swc",
    "charts.swc",
    "spark_dmv.swc",
    "osmf.swc",
    "mx.swc",
    "advancedgrids.swc",
];

/// Linkage roles mirroring the default `flex-config.xml`:
/// `playerglobal`/`airglobal` are external (also listed in `library-path`,
/// but the externs set keeps them out of the link); the ten
/// `runtime-shared-library-path` SWCs are RSL; the rest link.
///
/// `playerglobal_rb` resource bundles are *not* player API — they stay
/// `Library`, exactly like `locale/{locale}` in the default config.
pub(crate) fn default_role(path: &Path) -> Linkage {
    let name = path
        .file_name()
        .map_or_default(|n| n.to_string_lossy().to_lowercase());
    if name == "playerglobal.swc"
        || name == "airglobal.swc"
        || (name.starts_with("playerglobal") && !name.contains("_rb"))
        || (name.starts_with("airglobal") && !name.contains("_rb"))
    {
        return Linkage::External;
    }
    if RSL_SWCS.contains(&name.as_str()) {
        return Linkage::Rsl;
    }
    Linkage::Library
}

#[derive(Default)]
pub(crate) struct CorpusStats {
    pub(crate) swcs: usize,
    pub(crate) catalogs_ok: usize,
    pub(crate) catalog_fail: Vec<String>,
    pub(crate) strict_fail: Vec<String>,
    pub(crate) swf_entries: usize,
    pub(crate) swf_indexed: usize,
    pub(crate) swf_fail: Vec<String>,
    pub(crate) doabc2_scripts: usize,
    pub(crate) unnamed_doabc: usize,
    pub(crate) symbol_classes: usize,
    pub(crate) labels: usize,
    pub(crate) catalog_scripts: usize,
    pub(crate) scripts_with_abc: usize,
    pub(crate) scripts_missing_abc: Vec<String>,
    pub(crate) digests_match: usize,
    pub(crate) digests_mismatch: Vec<String>,
    pub(crate) digests_absent: usize,
    pub(crate) swc_1_0: usize,
    pub(crate) backfilled_meta: usize,
}

pub(crate) fn scan_corpus(label: &str, root: &Path, stats: &mut CorpusStats, cache: &mut SwcCache) {
    let mut files = Vec::new();
    collect_swcs(root, &mut files);
    println!(
        "{label}: {} swc files under {}",
        files.len(),
        root.display()
    );

    for f in &files {
        stats.swcs += 1;
        let Some((archive, catalog)) = open_catalog(stats, f) else {
            continue;
        };
        tally_catalog(stats, &archive, &catalog, f);
        // Cache load (by path; corpus paths may collide with SDK tree
        // paths by name only — locations are full paths, so no clash).
        let loc = match cache.load(f) {
            Ok(l) => l,
            Err(e) => {
                stats
                    .catalog_fail
                    .push(format!("{}: cache: {e}", f.display()));
                continue;
            }
        };
        let _ = loc;
        index_swf_payloads(stats, &archive, &catalog, f);
    }
}

/// Open one SWC and parse its catalog, recording failures in `stats`.
fn open_catalog(stats: &mut CorpusStats, f: &Path) -> Option<(SwcArchive, SwcCatalog)> {
    let archive = match SwcArchive::open(f) {
        Ok(a) => a,
        Err(e) => {
            stats
                .catalog_fail
                .push(format!("{}: open: {e}", f.display()));
            return None;
        }
    };
    let catalog = match archive.parse_catalog() {
        Ok(c) => c,
        Err(e) => {
            stats
                .catalog_fail
                .push(format!("{}: catalog: {e}", f.display()));
            return None;
        }
    };
    stats.catalogs_ok += 1;
    Some((archive, catalog))
}

/// Tally versions, strict-parse acceptance and metadata backfill state.
fn tally_catalog(stats: &mut CorpusStats, archive: &SwcArchive, catalog: &SwcCatalog, f: &Path) {
    // Strict parse must accept every real SWC (no required unknown
    // features exist in the wild).
    let bytes = archive.catalog_bytes().unwrap();
    if let Err(e) = parse_catalog_xml_strict(&String::from_utf8_lossy(bytes)) {
        stats.strict_fail.push(format!("{}: {e}", f.display()));
    }

    if catalog.versions.lib_version.as_deref() == Some("1.0") {
        stats.swc_1_0 += 1;
    }
    if catalog.libraries.values().any(|l| !l.metadata.is_empty()) {
        stats.backfilled_meta += 1;
    }
}

/// Index every embedded SWF payload and join catalog scripts to DoABC2.
fn index_swf_payloads(
    stats: &mut CorpusStats,
    archive: &SwcArchive,
    catalog: &SwcCatalog,
    f: &Path,
) {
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
    for name in swf_names {
        stats.swf_entries += 1;
        let Some(payload) = archive.library_bytes(&name) else {
            continue;
        };
        match LibrarySwfIndex::parse(payload) {
            Ok(index) => {
                stats.swf_indexed += 1;
                stats.doabc2_scripts += index.script_count();
                stats.unnamed_doabc += index.unnamed_abcs.len();
                stats.symbol_classes += index.symbol_classes.len();
                stats.labels += index.labels.len();
                // Join coverage: every catalog script of this library
                // should name a DoABC2 tag.
                if name == flex_swc::LIBRARY_SWF {
                    if let Some(lib) = catalog.libraries.get(&name) {
                        for script in &lib.scripts {
                            stats.catalog_scripts += 1;
                            if index.abc_for_script(&script.name).is_some() {
                                stats.scripts_with_abc += 1;
                            } else {
                                stats.scripts_missing_abc.push(format!(
                                    "{}!{}: script {}",
                                    f.display(),
                                    name,
                                    script.name
                                ));
                            }
                        }
                    }
                }
                // Digest check over the raw entry bytes.
                match verify_library_digest(catalog, &name, payload, false) {
                    DigestVerdict::Match => stats.digests_match += 1,
                    DigestVerdict::Mismatch => stats
                        .digests_mismatch
                        .push(format!("{}!{name}", f.display())),
                    DigestVerdict::Absent => stats.digests_absent += 1,
                }
            }
            Err(e) => stats.swf_fail.push(format!("{}!{name}: {e}", f.display())),
        }
    }
}
