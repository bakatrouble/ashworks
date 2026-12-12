//! Merged-context probes, reports and staleness pins for `compile_inputs`.
//! Included via `#[path]` from `tests/compile_inputs.rs`; assertions and
//! golden pins are unchanged.

use std::path::{Path, PathBuf};

use flex_swc::{Linkage, RslConfig, RslEntry, SwcCache, SwcContext};

use super::scan::{CorpusStats, collect_swcs, default_role};

/// Probe defs checked end to end: merged lookup → ABC bytes → symbols.
const PROBES: &[(&str, Linkage)] = &[
    ("mx.controls:Button", Linkage::Rsl),
    ("spark.components:Button", Linkage::Rsl),
    ("flash.display:Sprite", Linkage::External),
];

/// Merged-context assignments in deterministic order for both roots.
pub(crate) fn build_assignments(
    samples: &Path,
    sdk: &Path,
    cache: &SwcCache,
) -> Vec<(String, Linkage)> {
    let mut all: Vec<PathBuf> = Vec::new();
    if samples.exists() {
        collect_swcs(samples, &mut all);
    }
    if sdk.exists() {
        collect_swcs(sdk, &mut all);
    }
    all.sort();
    let mut assignments: Vec<(String, Linkage)> = Vec::new();
    for f in &all {
        let loc = f.to_string_lossy().into_owned();
        if cache.get(&loc).is_some() {
            assignments.push((loc, default_role(f)));
        }
    }
    assignments
}

/// RSL config mirroring flex-config.xml defaults (ten RSL SWCs).
pub(crate) fn default_rsl_config() -> RslConfig {
    let mut rsl = RslConfig::new();
    for (swc, url) in [
        ("libs/framework.swc", "framework_4.16.1.20171115.swf"),
        ("libs/textLayout.swc", "textLayout_4.16.1.20171115.swf"),
        ("libs/spark.swc", "spark_4.16.1.20171115.swf"),
        ("libs/sparkskins.swc", "sparkskins_4.16.1.20171115.swf"),
        ("libs/rpc.swc", "rpc_4.16.1.20171115.swf"),
        ("libs/charts.swc", "charts_4.16.1.20171115.swf"),
        ("libs/spark_dmv.swc", "spark_dmv_4.16.1.20171115.swf"),
        ("libs/osmf.swc", "osmf_4.16.1.20171115.swf"),
        ("libs/mx/mx.swc", "mx_4.16.1.20171115.swf"),
        (
            "libs/advancedgrids.swc",
            "advancedgrids_4.16.1.20171115.swf",
        ),
    ] {
        let mut e = RslEntry::new(swc);
        e.add_pair(url, "");
        rsl.entries.push(e);
    }
    rsl
}

/// Probe defs end to end: merged lookup → ABC bytes → symbols.
pub(crate) fn check_merged_probes(ctx: &SwcContext, cache: &SwcCache) -> Vec<String> {
    let mut probe_fail: Vec<String> = Vec::new();
    for (def, linkage) in PROBES {
        match ctx.lookup_def(def) {
            Some(hit) if hit.linkage == *linkage => {}
            Some(hit) => probe_fail.push(format!(
                "{def}: linkage {:?}, expected {linkage:?} ({})",
                hit.linkage, hit.swc_location
            )),
            None => probe_fail.push(format!("{def}: not found in merged index")),
        }
        match ctx.abc_for_def(cache, def) {
            Ok(bytes) if !bytes.is_empty() => {}
            Ok(_) => probe_fail.push(format!("{def}: empty ABC")),
            Err(e) => probe_fail.push(format!("{def}: abc: {e}")),
        }
        match ctx.symbol_closure_for_def(cache, def) {
            Ok(syms) if !syms.is_empty() => {}
            Ok(_) => probe_fail.push(format!("{def}: empty symbol closure")),
            Err(e) => probe_fail.push(format!("{def}: symbols: {e}")),
        }
    }
    // Extern-ness: player classes type-check but never link.
    if !ctx.is_extern("flash.display:Sprite") {
        probe_fail.push("flash.display:Sprite should be extern".to_string());
    }
    probe_fail
}

pub(crate) fn probe_names() -> Vec<&'static str> {
    PROBES.iter().map(|(def, _)| *def).collect()
}

/// Human-readable corpus/context report (same lines as before).
pub(crate) fn print_inputs_report(
    stats: &CorpusStats,
    ctx: &SwcContext,
    cache: &SwcCache,
    sdk_scanned: usize,
) {
    println!("inputs: swcs scanned                : {}", stats.swcs);
    println!(
        "inputs: catalogs parsed             : {}/{}",
        stats.catalogs_ok, stats.swcs
    );
    println!(
        "inputs: swf payloads indexed        : {}/{}",
        stats.swf_indexed, stats.swf_entries
    );
    println!(
        "inputs: DoABC2 scripts / unnamed    : {} / {}",
        stats.doabc2_scripts, stats.unnamed_doabc
    );
    println!(
        "inputs: SymbolClass links / labels  : {} / {}",
        stats.symbol_classes, stats.labels
    );
    println!(
        "inputs: catalog scripts with ABC    : {}/{}",
        stats.scripts_with_abc, stats.catalog_scripts
    );
    println!(
        "inputs: digests match/mismatch/abs : {}/{}/{}",
        stats.digests_match,
        stats.digests_mismatch.len(),
        stats.digests_absent
    );
    println!(
        "inputs: swc-1.0 / libs with metadata: {}/{}",
        stats.swc_1_0, stats.backfilled_meta
    );
    println!(
        "inputs: merged defs / externs / incl : {} / {} / {}",
        ctx.def_count(),
        ctx.externs().len(),
        ctx.includes().len()
    );
    println!(
        "inputs: name mappings / conflicts    : {} / {}",
        ctx.name_mappings().len(),
        ctx.mapping_conflicts().len()
    );
    println!("inputs: sdk-frameworks swcs          : {sdk_scanned}");
    for def in probe_names() {
        if let Some(hit) = ctx.lookup_def(def) {
            let abc_len = ctx.abc_for_def(cache, def).map_or(0, |b| b.len());
            let syms = ctx
                .symbol_closure_for_def(cache, def)
                .map_or(0, |s| s.len());
            println!(
                "inputs: probe {def} -> {} ({:?}, abc {abc_len}B, symbols {syms})",
                hit.swc_location, hit.linkage
            );
        }
    }
    for m in stats.catalog_fail.iter().take(10) {
        println!("inputs: CATALOG FAIL: {m}");
    }
    for m in stats.swf_fail.iter().take(10) {
        println!("inputs: SWF FAIL: {m}");
    }
    for m in &stats.digests_mismatch {
        println!("inputs: DIGEST MISMATCH: {m}");
    }
    for m in stats.scripts_missing_abc.iter().take(10) {
        println!("inputs: NO ABC: {m}");
    }
    for m in stats.strict_fail.iter().take(10) {
        println!("inputs: STRICT FAIL: {m}");
    }
}

/// Digest staleness is pinned: exactly these 12 framework SWCs ship
/// catalog digests that do not match the entry bytes (in both roots, so
/// 24 entries). Java never verifies on load either — digests are
/// advisory (RSL/runtime path) — so staleness must not fail the build,
/// but any *change* in the set must be investigated.
pub(crate) fn check_stale_digests(stats: &CorpusStats) {
    let mut stale: Vec<String> = stats
        .digests_mismatch
        .iter()
        .map(|m| {
            m.replace("/home/user/tmp/flex-samples/swc/sdk-libs/", "")
                .replace(
                    "/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs/",
                    "",
                )
                .replace("!library.swf", "")
        })
        .collect();
    stale.sort();
    stale.dedup();
    let expected = [
        "advancedgrids.swc",
        "apache.swc",
        "charts.swc",
        "experimental.swc",
        "experimental_mobile.swc",
        "framework.swc",
        "mx/mx.swc",
        "rpc.swc",
        "spark.swc",
        "spark_dmv.swc",
        "sparkskins.swc",
        "textLayout.swc",
    ];
    assert_eq!(stale, expected, "stale-digest set changed — investigate");
}
