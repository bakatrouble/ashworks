//! ABC corpus runner: extract every `DoAbc`/`DoAbc2` payload from real SWF
//! binaries (standalone `*.swf` + `*.swf` entries inside `*.swc` zips) and
//! decode→encode round-trip each one with the `abc` crate.
//!
//! Parse/write only — no AVM execution. Run with:
//! `cargo run -p ash-abc-core --example abc_corpus [<root>...]`
//!
//! With no roots, the real binary SDK (shared locator: `$FLEX_HOME`,
//! else `$HOME/Applications/apache-flex-sdk-4.16.1-bin`) is used when
//! present, falling back to the in-repo source trees.

use std::path::{Path, PathBuf};

/// One ABC payload: `DoAbc`/`DoAbc2` data plus where it came from.
struct Payload {
    label: String,
    tag: String,
    data: Vec<u8>,
}

fn collect_files(roots: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut swf_paths = Vec::new();
    let mut swc_archives = Vec::new();
    let mut stack: Vec<PathBuf> = roots.to_vec();
    while let Some(dir) = stack.pop() {
        let entries =
            std::fs::read_dir(&dir).map(|rd| rd.filter_map(Result::ok).collect::<Vec<_>>());
        let Ok(mut entries) = entries else {
            continue;
        };
        entries.sort_by_key(std::fs::DirEntry::path);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("swf") {
                    swf_paths.push(path);
                } else if ext.eq_ignore_ascii_case("swc") {
                    swc_archives.push(path);
                }
            }
        }
    }
    swf_paths.sort();
    swc_archives.sort();
    (swf_paths, swc_archives)
}

fn swf_payloads(path: &Path) -> Result<Vec<Payload>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read: {e}"))?;
    swf_payloads_from_bytes(&bytes, &path.display().to_string())
}

fn swf_payloads_from_bytes(bytes: &[u8], label: &str) -> Result<Vec<Payload>, String> {
    let buf = swf::decompress_swf(bytes).map_err(|e| format!("decompress: {e}"))?;
    let movie = swf::parse_swf(&buf).map_err(|e| format!("parse: {e}"))?;
    let mut out = Vec::new();
    for tag in &movie.tags {
        match tag {
            swf::Tag::DoAbc(data) => out.push(Payload {
                label: label.to_owned(),
                tag: "DoAbc".to_owned(),
                data: data.to_vec(),
            }),
            swf::Tag::DoAbc2(do_abc) => out.push(Payload {
                label: format!("{}!{:?}", label, do_abc.name),
                tag: "DoAbc2".to_owned(),
                data: do_abc.data.to_vec(),
            }),
            _ => {}
        }
    }
    Ok(out)
}

fn read_swc_payloads(swc: &Path) -> Result<Vec<Payload>, String> {
    let file = std::fs::File::open(swc).map_err(|e| format!("open: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("zip: {e}"))?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("entry {i}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("entry {i} name: {e}"))?
            .to_string();
        if !name.to_ascii_lowercase().ends_with(".swf") {
            continue;
        }
        let mut bytes =
            Vec::with_capacity(usize::try_from(entry.size()).map_err(|e| format!("size: {e}"))?);
        std::io::copy(&mut entry, &mut bytes).map_err(|e| format!("read {name}: {e}"))?;
        let label = format!("{}!{name}", swc.display());
        match swf_payloads_from_bytes(&bytes, &label) {
            Ok(mut p) => out.append(&mut p),
            Err(e) => eprintln!("  skip {name}: {e}"),
        }
    }
    Ok(out)
}

fn default_roots() -> Vec<PathBuf> {
    if let Some(bin) = golden_harness::reference_sdk::reference_sdk_home() {
        return vec![bin];
    }
    let manifest = manifest_dir();
    let workspace = manifest
        .parent()
        .and_then(|p| p.parent())
        .map_or_else(|| PathBuf::from("."), std::path::Path::to_path_buf);
    let sdk = workspace.join("apache-flex-sdk-4.16.1-src");
    vec![sdk.join("frameworks"), sdk.join("samples")]
}

/// Accumulated corpus statistics.
#[derive(Default)]
struct CorpusStats {
    ok: usize,
    fail: usize,
    ruffle_ok: usize,
    ruffle_fail: usize,
    minor_hist: std::collections::HashMap<u16, usize>,
    pool_entries: usize,
    decimal_pools: usize,
    mn_kind_hist: std::collections::HashMap<u8, usize>,
    ns_kind_hist: std::collections::HashMap<u8, usize>,
    totals: ash_abc_core::SectionCounts,
    total_abc_bytes: usize,
    first_failures: Vec<String>,
    unreadable: usize,
    swf_count: usize,
    swc_count: usize,
}

fn collect_payloads(roots: &[PathBuf]) -> (Vec<Payload>, usize, usize, usize) {
    let (swf_paths, swc_archives) = collect_files(roots);
    let mut payloads: Vec<Payload> = Vec::new();
    let mut unreadable = 0usize;
    for path in &swf_paths {
        match swf_payloads(path) {
            Ok(mut p) => payloads.append(&mut p),
            Err(e) => {
                unreadable += 1;
                eprintln!("skip {}: {e}", path.display());
            }
        }
    }
    for path in &swc_archives {
        match read_swc_payloads(path) {
            Ok(mut p) => payloads.append(&mut p),
            Err(e) => {
                unreadable += 1;
                eprintln!("skip {}: {e}", path.display());
            }
        }
    }
    (payloads, swf_paths.len(), swc_archives.len(), unreadable)
}

fn analyze_payloads(payloads: &[Payload]) -> CorpusStats {
    let mut stats = CorpusStats::default();
    for p in payloads {
        stats.total_abc_bytes += p.data.len();
        match ash_abc_core::UnifiedAbc::round_trip(&p.data) {
            Ok(file) => {
                stats.ok += 1;
                *stats.minor_hist.entry(file.minor).or_insert(0usize) += 1;
                stats.pool_entries += file.pool.entry_count();
                if file.pool.decimals.is_some() {
                    stats.decimal_pools += 1;
                }
                for mn in file.pool.multinames.iter().skip(1) {
                    *stats.mn_kind_hist.entry(mn.kind()).or_insert(0) += 1;
                }
                for (kind, _) in file.pool.namespaces.iter().skip(1) {
                    *stats.ns_kind_hist.entry(*kind).or_insert(0) += 1;
                }
                stats.totals.methods += file.counts().methods;
                stats.totals.metadata += file.counts().metadata;
                stats.totals.classes += file.counts().classes;
                stats.totals.scripts += file.counts().scripts;
                stats.totals.bodies += file.counts().bodies;
            }
            Err(e) => {
                stats.fail += 1;
                if stats.first_failures.len() < 10 {
                    stats
                        .first_failures
                        .push(format!("{} [{}]: {e}", p.label, p.tag));
                }
            }
        }
        // Cross-check: Ruffle's own ABC reader must accept the same payload.
        match swf::avm2::read::Reader::new(&p.data).read() {
            Ok(_) => stats.ruffle_ok += 1,
            Err(_) => stats.ruffle_fail += 1,
        }
    }
    stats
}

fn report_corpus(payloads: &[Payload], stats: &CorpusStats) {
    println!("ABC corpus round-trip (ours: decode pool + walk, re-encode)");
    println!(
        "  swf files: {}, swc files: {}, unreadable: {}",
        stats.swf_count, stats.swc_count, stats.unreadable
    );
    println!("  ABC payloads: {}", payloads.len());
    println!("  ours byte-exact: {}, failed: {}", stats.ok, stats.fail);
    println!(
        "  ruffle avm2 read: ok {}, failed {}",
        stats.ruffle_ok, stats.ruffle_fail
    );
    if !payloads.is_empty() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "payload counts are far below 2^52, exactly representable in f64"
        )]
        let rate = 100.0 * stats.ok as f64 / payloads.len() as f64;
        println!("  round-trip rate: {rate:.2}%");
    }
    println!("  minor versions: {:?}", stats.minor_hist);
    println!(
        "  total ABC bytes: {}, pool entries decoded: {}",
        stats.total_abc_bytes, stats.pool_entries
    );
    println!("  decimal pools (minor>=17): {}", stats.decimal_pools);
    let mut mn_kinds: Vec<(u8, usize)> = stats.mn_kind_hist.iter().map(|(k, v)| (*k, *v)).collect();
    mn_kinds.sort_unstable();
    println!("  multiname kinds (kind: count): {mn_kinds:?}");
    let mut ns_kinds: Vec<(u8, usize)> = stats.ns_kind_hist.iter().map(|(k, v)| (*k, *v)).collect();
    ns_kinds.sort_unstable();
    println!("  namespace kinds (kind: count): {ns_kinds:?}");
    println!(
        "  sections walked: methods={} metadata={} classes={} scripts={} bodies={}",
        stats.totals.methods,
        stats.totals.metadata,
        stats.totals.classes,
        stats.totals.scripts,
        stats.totals.bodies
    );
    for f in &stats.first_failures {
        println!("  FAIL: {f}");
    }
}

fn main() {
    let roots: Vec<PathBuf> = {
        let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
        if args.is_empty() {
            default_roots()
        } else {
            args
        }
    };

    let (payloads, swf_total, archive_total, unreadable) = collect_payloads(&roots);
    let mut stats = analyze_payloads(&payloads);
    stats.unreadable = unreadable;
    stats.swf_count = swf_total;
    stats.swc_count = archive_total;
    report_corpus(&payloads, &stats);
}

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest for the test binary; never bake it at compile time,
/// so reflink-copied target dirs reuse binaries without stale
/// checkout paths). Fallback for direct binary execution: nearest
/// cwd ancestor holding a `Cargo.toml`.
fn manifest_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}
