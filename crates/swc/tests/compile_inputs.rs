//! SWC compile-input verification over real binaries:
//!
//! * the curated 142-SWC corpus (`$FLEX_SAMPLES_SWC`, else
//!   `$HOME/tmp/flex-samples/swc`),
//! * the full binary SDK `frameworks/` tree (430 SWCs, default
//!   `flex-config.xml` roles).
//!
//! For every SWC: `catalog.xml` parses, every embedded `*.swf` builds a
//! [`LibrarySwfIndex`](ash_swc::LibrarySwfIndex) (DoABC2↔script join +
//! SymbolClass), and every catalog script resolves to ABC bytes through
//! [`SwcContext`](ash_swc::SwcContext). Roles mirror the default
//! `flex-config.xml`: `playerglobal`/`airglobal` are `External`
//! (type-check only), the ten `runtime-shared-library-path` SWCs are `Rsl`
//! (with `static-link-runtime-shared-libraries=true` noted but *not*
//! applied, so RSL linkage is actually exercised), everything else is
//! `Library`.
//!
//! Run: `cargo test -p ash-swc --test compile_inputs -- --nocapture`.
//! Skips gracefully when a root is absent so plain `cargo test` stays
//! hermetic.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

#[path = "support/probes.rs"]
mod probes;
#[path = "support/scan.rs"]
mod scan;

use ash_swc::{SwcCache, SwcContext};
use probes::{
    build_assignments, check_merged_probes, check_stale_digests, default_rsl_config,
    print_inputs_report,
};
use scan::{CorpusStats, samples_root, scan_corpus, sdk_frameworks_root};

#[test]
fn compile_inputs_over_real_binaries() {
    let mut cache = SwcCache::new();
    // Retain the whole tree: the default FIFO cap (66, mirroring Java's
    // CACHE_MAX_SIZE) would evict early loads mid-scan.
    cache.max_entries = None;
    let mut stats = CorpusStats::default();

    let samples = samples_root();
    if samples.exists() {
        scan_corpus("samples", &samples, &mut stats, &mut cache);
    } else {
        eprintln!("SKIP: samples corpus not found at {}", samples.display());
    }
    let sdk = sdk_frameworks_root();
    let sdk_scanned = if sdk.exists() {
        let before = stats.swcs;
        scan_corpus("sdk-frameworks", &sdk, &mut stats, &mut cache);
        stats.swcs - before
    } else {
        golden_harness::reference_sdk::log_reference_skip("flex-swc compile_inputs");
        0
    };
    if stats.swcs == 0 {
        eprintln!("SKIP: no SWC roots present");
        return;
    }

    // --- Merged context with default-config roles.
    let assignments = build_assignments(&samples, &sdk, &cache);
    let ctx = SwcContext::build(&cache, &assignments);

    // --- RSL config mirroring flex-config.xml defaults.
    let rsl = default_rsl_config();
    assert_eq!(rsl.excluded_swc_paths().len(), 10);

    // --- Probe defs end to end: merged lookup → ABC bytes → symbols.
    let probe_fail = check_merged_probes(&ctx, &cache);
    // Checksum + package surface used by incremental + hasPackage.
    assert!(ctx.has_package("mx.controls"));
    assert!(ctx.has_package("flash.display"));
    assert!(ctx.checksum_of("mx.controls:Button").is_some());

    // --- Report.
    print_inputs_report(&stats, &ctx, &cache, sdk_scanned);

    assert!(stats.catalog_fail.is_empty(), "catalog failures");
    assert!(stats.swf_fail.is_empty(), "swf index failures");
    assert!(stats.strict_fail.is_empty(), "strict-feature failures");
    assert!(probe_fail.is_empty(), "probe failures: {probe_fail:?}");
    assert_eq!(stats.catalogs_ok, stats.swcs);
    assert_eq!(stats.swf_indexed, stats.swf_entries);
    // Every catalog script joins to a DoABC2 across both corpora.
    assert!(
        stats.scripts_missing_abc.is_empty(),
        "scripts without ABC: {:?}",
        &stats.scripts_missing_abc[..stats.scripts_missing_abc.len().min(10)]
    );
    let roots_present = usize::from(samples.exists()) + usize::from(sdk.exists());
    check_stale_digests(&stats, roots_present);
}
