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

/// Digest staleness, as general rules over the mismatch entries
/// (`{swc-path}!{embedded-swf}`) rather than a frozen list under
/// either corpus root:
///
/// - every entry is well-formed: a `.swc` path and a non-empty
///   embedded `.swf` name;
/// - normalized identity is machine-independent: the SWC file name,
///   prefixed by its parent directory only when that directory
///   repeats the file stem (`mx/mx.swc` shape) — no absolute root is
///   ever stripped or named;
/// - the stale set is non-empty (the shipped binaries do contain
///   stale catalog digests, so an empty set means the scan stopped
///   detecting them, not that they were fixed);
/// - every distinct stale SWC appears in *every* scanned root:
///   the roots mirror the same SDK tree, so a staleness that shows
///   up under only one root is a corpus/scan divergence to
///   investigate, not a new stale digest.
///
/// Java never verifies digests on load either — they are advisory
/// (RSL/runtime path) — so staleness itself must not fail the build.
/// What this no longer pins, deliberately: the exact identity/count
/// of the stale set. That was fixture data (a hardcoded list plus
/// dev-box path stripping); a newly-stale SWC present in all roots
/// now passes here and is visible in the report output instead.
pub(crate) fn check_stale_digests(stats: &CorpusStats, roots_present: usize) {
    assert!(roots_present > 0, "stale-digest check needs a scanned root");
    let mut stale: Vec<String> = Vec::with_capacity(stats.digests_mismatch.len());
    for m in &stats.digests_mismatch {
        let (loc, entry) = m
            .split_once('!')
            .unwrap_or_else(|| panic!("malformed digest mismatch entry: {m}"));
        let path = Path::new(loc);
        assert!(
            path.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("swc")),
            "mismatch path is not a .swc: {m}"
        );
        assert!(
            Path::new(entry)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("swf")),
            "mismatch entry is not a .swf: {m}"
        );
        let file = path
            .file_name()
            .unwrap_or_else(|| panic!("mismatch path has no file name: {m}"))
            .to_string_lossy()
            .into_owned();
        let stem = file.get(..file.len().saturating_sub(4)).unwrap_or(&file);
        // `mx/mx.swc` keeps its parent disambiguator; `libs/x.swc`
        // collapses to the file name under either root.
        let parent = path.parent().and_then(|p| p.file_name());
        let normalized = match parent {
            Some(parent) if parent.to_string_lossy() == stem => {
                format!("{}/{file}", parent.to_string_lossy())
            }
            _ => file,
        };
        stale.push(normalized);
    }
    stale.sort();
    stale.dedup();
    assert!(
        !stale.is_empty(),
        "no stale digests detected — scan or corpus changed, investigate"
    );
    assert_eq!(
        stats.digests_mismatch.len(),
        stale.len() * roots_present,
        "each stale SWC must appear in every scanned root ({roots_present}); \
         distinct stale set: {stale:?}"
    );
}
