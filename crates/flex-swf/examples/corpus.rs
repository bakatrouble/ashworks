//! Real-binary corpus spike runner: decompress → parse → re-encode every
//! standalone `*.swf` plus every `*.swf` entry embedded in `*.swc` files
//! (`library.swf`, `Assets.swf`, …) under the given roots, and report the
//! byte-identical rate.
//!
//! SWC entries are read from the zip in memory — nothing is written to disk.
//!
//! Parse/write only — no player. Run with:
//! `cargo run -p flex-swf --example corpus [--recompress=zlib|none|lzma] [<root>...]`
//!
//! With no roots, the real binary SDK (shared locator: `$FLEX_HOME`,
//! else `$HOME/Applications/apache-flex-sdk-4.16.1-bin`) is used when
//! present, falling back to the in-repo source trees.

use flex_swf::roundtrip::{RoundTripOptions, compression_name, roundtrip_bytes, tag_name};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One SWF payload: either a standalone file or a zip entry held in memory.
struct Payload {
    label: String,
    bytes: Vec<u8>,
}

/// Recursively collect `*.swf` and `*.swc` files (case-insensitive) under
/// each root, sorted for deterministic reports.
fn collect_files(roots: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut standalone = Vec::new();
    let mut archives = Vec::new();
    let mut stack: Vec<PathBuf> = roots.to_vec();
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map(|rd| rd.filter_map(Result::ok).collect::<Vec<_>>());
        let Ok(mut entries) = entries else {
            continue; // Missing/unreadable root: skip.
        };
        entries.sort_by_key(std::fs::DirEntry::path);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("swf") {
                    standalone.push(path);
                } else if ext.eq_ignore_ascii_case("swc") {
                    archives.push(path);
                }
            }
        }
    }
    standalone.sort();
    archives.sort();
    (standalone, archives)
}

/// Read every `*.swf` entry of a `.swc` zip into memory (no disk writes).
fn read_swc_payloads(swc: &Path) -> Result<Vec<Payload>, String> {
    let file = fs::File::open(swc).map_err(|e| format!("open: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("zip: {e}"))?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("entry {i}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("entry {i} name: {e}"))?
            .to_string();
        if Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("swf"))
        {
            // `u64` → `usize` is exact on 64-bit targets; on 32-bit a
            // huge entry falls back to a growing buffer instead of
            // truncating the reservation.
            let mut bytes = Vec::with_capacity(usize::try_from(entry.size()).unwrap_or(0));
            std::io::copy(&mut entry, &mut bytes).map_err(|e| format!("read {name}: {e}"))?;
            out.push(Payload {
                label: format!("{}!/{}", swc.display(), name),
                bytes,
            });
        }
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(out)
}

fn default_roots() -> Vec<PathBuf> {
    if let Some(bin) = golden_harness::reference_sdk::reference_sdk_home() {
        return vec![bin];
    }
    // Fallback: the in-repo source trees (expected to hold zero SWFs).
    let manifest = manifest_dir();
    let workspace = manifest
        .parent()
        .and_then(|p| p.parent())
        .map_or_else(|| PathBuf::from("."), std::path::Path::to_path_buf);
    let sdk = workspace.join("apache-flex-sdk-4.16.1-src");
    vec![sdk.join("frameworks"), sdk.join("samples")]
}

/// Round-trip tally over every payload.
#[derive(Default)]
struct Tally {
    parsed: usize,
    identical: usize,
    tag_stream_equal: usize, // of the non-identical ones
    tag_stream_different: usize,
    total_tags: usize,
    histogram: HashMap<String, usize>,
    nonidentical_tag_hits: HashMap<String, usize>,
    compression_counts: HashMap<&'static str, usize>,
    errors: Vec<(String, String)>,
    nonidentical: Vec<(String, usize, usize, Vec<String>)>,
}

impl Tally {
    fn roundtrip_all(&mut self, payloads: &[Payload], options: RoundTripOptions) {
        for payload in payloads {
            // `let` binding keeps the 2021 temporary scope (drop order).
            let result = roundtrip_bytes(&payload.bytes, &options);
            match result {
                Ok(mem) => self.tally_ok(payload, &mem),
                Err(e) => self.errors.push((payload.label.clone(), e.to_string())),
            }
        }
    }

    fn tally_ok(&mut self, payload: &Payload, mem: &flex_swf::roundtrip::RoundTripMemory) {
        self.parsed += 1;
        self.total_tags += mem.num_tags;
        *self
            .compression_counts
            .entry(compression_name(mem.source_compression))
            .or_insert(0) += 1;
        for name in &mem.tag_names {
            *self.histogram.entry(name.clone()).or_insert(0) += 1;
        }
        let diff = payload
            .bytes
            .iter()
            .zip(mem.reencoded.iter())
            .position(|(x, y)| x != y)
            .or_else(|| {
                (payload.bytes.len() != mem.reencoded.len())
                    .then(|| payload.bytes.len().min(mem.reencoded.len()))
            });
        match diff {
            None => self.identical += 1,
            Some(off) => self.tally_nonidentical(payload, mem, off),
        }
    }

    fn tally_nonidentical(
        &mut self,
        payload: &Payload,
        mem: &flex_swf::roundtrip::RoundTripMemory,
        off: usize,
    ) {
        let mut seen = std::collections::HashSet::new();
        for name in &mem.tag_names {
            if seen.insert(name) {
                *self.nonidentical_tag_hits.entry(name.clone()).or_insert(0) += 1;
            }
        }
        // Tag-stream check: same tags, different container
        // bytes (e.g. zlib level) vs genuinely different tags.
        let reparsed_equal: bool = (|| {
            let buf = swf::decompress_swf(&mem.reencoded[..]).ok()?;
            let movie = swf::parse_swf(&buf).ok()?;
            let names: Vec<String> = movie.tags.iter().map(tag_name).collect();
            Some(names == mem.tag_names)
        })() == Some(true);
        if reparsed_equal {
            self.tag_stream_equal += 1;
        } else {
            self.tag_stream_different += 1;
        }
        if self.nonidentical.len() < 25 {
            self.nonidentical.push((
                payload.label.clone(),
                off,
                mem.reencoded.len(),
                mem.tag_names.clone(),
            ));
        }
    }
}

/// Gather payloads: standalone files plus in-zip entries (bytes only).
fn gather_payloads(
    standalone_files: &[PathBuf],
    archive_files: &[PathBuf],
) -> (Vec<Payload>, Vec<(PathBuf, String)>, usize) {
    let mut payloads: Vec<Payload> = Vec::new();
    let mut read_errors: Vec<(PathBuf, String)> = Vec::new();
    for path in standalone_files {
        match fs::read(path) {
            Ok(bytes) => payloads.push(Payload {
                label: path.display().to_string(),
                bytes,
            }),
            Err(e) => read_errors.push((path.clone(), format!("read: {e}"))),
        }
    }
    let mut swc_entry_count = 0usize;
    for swc in archive_files {
        match read_swc_payloads(swc) {
            Ok(mut entries) => {
                swc_entry_count += entries.len();
                payloads.append(&mut entries);
            }
            Err(e) => read_errors.push((swc.clone(), e)),
        }
    }
    payloads.sort_by(|a, b| a.label.cmp(&b.label));
    (payloads, read_errors, swc_entry_count)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "report percentages over payload counts, far below 2^52 and exactly representable in f64"
)]
fn print_report(
    roots: &[PathBuf],
    standalone_files: &[PathBuf],
    archive_files: &[PathBuf],
    payloads: &[Payload],
    read_errors: &[(PathBuf, String)],
    swc_entry_count: usize,
    tally: &Tally,
) {
    let mut hist: Vec<(&str, usize)> = tally
        .histogram
        .iter()
        .map(|(k, &v)| (k.as_str(), v))
        .collect();
    hist.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut nonid: Vec<(&str, usize)> = tally
        .nonidentical_tag_hits
        .iter()
        .map(|(k, &v)| (k.as_str(), v))
        .collect();
    nonid.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));

    println!("swf corpus round-trip (flex-swf over ruffle swf 0.4)");
    for root in roots {
        println!("  root: {}", root.display());
    }
    println!("  standalone .swf files: {}", standalone_files.len());
    println!("  .swc files: {}", archive_files.len());
    println!("  .swf entries in .swc: {swc_entry_count}");
    println!("  payloads total: {}", payloads.len());
    println!("  parsed ok: {}/{}", tally.parsed, payloads.len());
    println!("  parse fail: {}", tally.errors.len() + read_errors.len());
    if tally.parsed > 0 {
        println!(
            "  byte-identical: {}/{} ({:.1}%)",
            tally.identical,
            tally.parsed,
            100.0 * tally.identical as f64 / tally.parsed as f64
        );
        let nonid_total = tally.parsed - tally.identical;
        println!(
            "  non-identical with equal tag stream: {}/{nonid_total}",
            tally.tag_stream_equal
        );
        println!(
            "  non-identical with DIFFERENT tag stream: {}/{nonid_total}",
            tally.tag_stream_different
        );
    } else {
        println!("  byte-identical: n/a (0 files parsed)");
    }
    println!("  by source compression: {:?}", tally.compression_counts);
    println!("  total tags: {}", tally.total_tags);
    println!("  tag histogram:");
    for (name, count) in &hist {
        println!("    {name}: {count}");
    }
    if !nonid.is_empty() {
        println!("  tags present in non-identical files:");
        for (name, count) in &nonid {
            println!("    {name}: in {count} files");
        }
    }
    if !tally.nonidentical.is_empty() {
        println!("  first-diff sample (up to 25):");
        for (label, off, relen, tags) in &tally.nonidentical {
            println!(
                "    {label}: first diff at byte {off} (re-encoded len {relen}, {} tags)",
                tags.len()
            );
        }
    }
    for (path, err) in read_errors {
        println!("  ZIP/READ ERROR {}: {err}", path.display());
    }
    if !tally.errors.is_empty() {
        println!("  parse/re-encode errors:");
        for (label, err) in &tally.errors {
            println!("    {label}: {err}");
        }
    }
}

fn parse_cli_args() -> (Option<swf::Compression>, Vec<PathBuf>) {
    let mut recompress: Option<swf::Compression> = None;
    let mut roots: Vec<PathBuf> = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(value) = arg.strip_prefix("--recompress=") {
            recompress = Some(match value {
                "none" => swf::Compression::None,
                "zlib" => swf::Compression::Zlib,
                "lzma" => swf::Compression::Lzma,
                other => {
                    eprintln!("unknown --recompress={other} (want none|zlib|lzma)");
                    std::process::exit(2);
                }
            });
        } else {
            roots.push(PathBuf::from(arg));
        }
    }
    if roots.is_empty() {
        roots = default_roots();
    }
    (recompress, roots)
}

fn main() {
    let (recompress, roots) = parse_cli_args();
    let options = RoundTripOptions { recompress };

    let (standalone_files, archive_files) = collect_files(&roots);
    let (payloads, read_errors, swc_entry_count) =
        gather_payloads(&standalone_files, &archive_files);

    let mut tally = Tally::default();
    tally.roundtrip_all(&payloads, options);

    print_report(
        &roots,
        &standalone_files,
        &archive_files,
        &payloads,
        &read_errors,
        swc_entry_count,
        &tally,
    );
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
