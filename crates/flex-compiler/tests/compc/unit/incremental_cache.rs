//! `--incremental-cache-dir` equivalence tests (slice 2, Gap 6):
//! the port-only flag shares `mxmlc-cli`'s spelling/semantics and
//! the shared core hook. A one-class library built clean,
//! cold-cached, and warm must carry identical ABC payloads and
//! catalogs (volatile `mod`/digest stamps masked, the same masking
//! the parity comparators apply); omitting the flag must leave the
//! pipeline byte-identical and never touch a cache directory. See
//! `docs/workflow/incremental.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flex_compiler::compc::args::CompcArgs;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("compc-inc-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write_helper(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir.join("src/com/dir")).expect("src/com/dir");
    std::fs::create_dir_all(dir.join("flexlib/libs")).expect("flexlib/libs");
    std::fs::write(
        dir.join("src/com/dir/Helper.as"),
        format!(
            "package com.dir {{ public class Helper {{ \
             public function greet():String {{ return \"{body}\"; }} }} }}\n"
        ),
    )
    .expect("write Helper.as");
}

/// Mask the volatile catalog stamps: origin/generation `mod` millis
/// and the `library.swf` SHA-256 digest (the SWF carries a
/// `compilation_date`, so the digest moves between any two builds).
fn normalize_catalog(catalog: &str) -> String {
    let mask = |text: &str, marker: &str| -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find(marker) {
            out.push_str(&rest[..at + marker.len()]);
            rest = &rest[at + marker.len()..];
            let end = rest.find('"').unwrap_or(rest.len());
            out.push('M');
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    };
    mask(&mask(catalog, "mod=\""), "value=\"")
}

fn entry_files(cache: &Path) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(cache.join("entries")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

struct Outcome {
    payloads: Vec<(String, Vec<u8>)>,
    catalog: String,
    stderr: String,
}

fn write_helper_trace(dir: &Path) {
    std::fs::create_dir_all(dir.join("src/com/dir")).expect("src/com/dir");
    std::fs::create_dir_all(dir.join("flexlib/libs")).expect("flexlib/libs");
    std::fs::write(
        dir.join("src/com/dir/Helper.as"),
        "package com.dir { public class Helper { \
         public function greet():String { trace(\"traced-marker\"); return \"hi\"; } } }\n",
    )
    .expect("write Helper.as");
}

/// Build the library in directory mode through the public runner.
fn build(dir: &Path, out_name: &str, cache: Option<&Path>) -> Outcome {
    build_with(dir, out_name, cache, &[])
}

fn build_with(dir: &Path, out_name: &str, cache: Option<&Path>, extra: &[&str]) -> Outcome {
    let out = dir.join(out_name);
    let mut args: Vec<String> = vec![
        format!("-output={}", out.display()),
        "-directory=true".to_string(),
        format!("-flexlib={}", dir.join("flexlib").display()),
        format!("-source-path={}", dir.join("src").display()),
        "-include-classes=com.dir.Helper".to_string(),
    ];
    if let Some(cache) = cache {
        args.push(format!("--incremental-cache-dir={}", cache.display()));
    }
    args.extend(extra.iter().map(|s| (*s).to_string()));
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = flex_compiler::compc::run(&args, &mut stdout, &mut stderr);
    assert_eq!(code, ExitCode::SUCCESS, "compc stderr: {stderr}");
    let swf = std::fs::read(out.join("library.swf")).expect("read library.swf");
    let mut payloads = flex_swc::library_script_payloads(&swf);
    payloads.sort();
    assert!(
        payloads.iter().any(|(_, abc)| !abc.is_empty()),
        "compiled ABC payloads present"
    );
    let catalog = normalize_catalog(
        &std::fs::read_to_string(out.join("catalog.xml")).expect("read catalog.xml"),
    );
    Outcome {
        payloads,
        catalog,
        stderr,
    }
}

#[test]
fn flag_spelling_matches_mxmlc() {
    // Same port-only spelling as `mxmlc-cli`: double-dash, the
    // single-dash Java form, and the space-separated form all land
    // on the one field; absent stays `None` (cache disabled).
    for raw in [
        &["--incremental-cache-dir=/tmp/cache"][..],
        &["-incremental-cache-dir=/tmp/cache"][..],
        &["--incremental-cache-dir", "/tmp/cache"][..],
    ] {
        let owned: Vec<String> = raw.iter().map(|s| (*s).to_string()).collect();
        let parsed = CompcArgs::parse(&owned).expect("parse cache flag");
        assert_eq!(
            parsed.incremental_cache_dir.as_deref(),
            Some("/tmp/cache"),
            "raw: {raw:?}"
        );
    }
    assert_eq!(CompcArgs::default().incremental_cache_dir, None);
}

#[test]
fn clean_cold_and_warm_library_outputs_are_identical() {
    let dir = scratch("equiv");
    let cache = dir.join("cache");
    write_helper(&dir, "hello-v1");

    let clean = build(&dir, "clean", None);
    assert!(
        clean
            .payloads
            .iter()
            .any(|(_, abc)| abc.windows(8).any(|w| w == b"hello-v1")),
        "clean build carries the compiled body"
    );

    let cold = build(&dir, "cold", Some(&cache));
    assert!(
        entry_files(&cache).len() >= 2,
        "per-unit entries persisted (helper + generated root)"
    );
    assert_eq!(
        cold.payloads, clean.payloads,
        "cold-cached == clean payloads"
    );
    assert_eq!(cold.catalog, clean.catalog, "cold-cached == clean catalog");
    assert_eq!(cold.stderr, clean.stderr, "stderr parity");

    let seeded = entry_files(&cache);
    let warm = build(&dir, "warm", Some(&cache));
    assert_eq!(entry_files(&cache), seeded, "warm run stores nothing new");
    assert_eq!(
        warm.payloads, clean.payloads,
        "warm-cached == clean payloads"
    );
    assert_eq!(warm.catalog, clean.catalog, "warm-cached == clean catalog");
    assert_eq!(warm.stderr, clean.stderr, "cached run stderr identical");

    // Default-off is byte-identical and never creates a cache dir.
    let off_cache = dir.join("never-created");
    let again = build(&dir, "again", None);
    assert_eq!(
        again.payloads, clean.payloads,
        "cache-off payloads unchanged"
    );
    assert_eq!(again.catalog, clean.catalog, "cache-off catalog unchanged");
    assert!(!off_cache.exists(), "no cache dir while the flag is absent");
}

#[test]
fn body_edit_invalidates_through_the_cache() {
    let dir = scratch("edit");
    let cache = dir.join("cache");
    write_helper(&dir, "hello-v1");
    let v1 = build(&dir, "v1", Some(&cache));
    let seeded = entry_files(&cache);

    write_helper(&dir, "hello-v2");
    let cached_v2 = build(&dir, "v2-cached", Some(&cache));
    let clean_v2 = build(&dir, "v2-clean", None);
    assert_eq!(
        cached_v2.payloads, clean_v2.payloads,
        "body edit: cached == clean payloads"
    );
    assert_eq!(
        cached_v2.catalog, clean_v2.catalog,
        "body edit: catalogs match"
    );
    assert_ne!(cached_v2.payloads, v1.payloads, "body edit changes the ABC");
    assert!(
        entry_files(&cache).len() > seeded.len(),
        "edited unit persisted under a new key"
    );
}

#[test]
fn omit_trace_flip_invalidates_through_the_cache() {
    // FLEX-4 inc4: `AscAdapter.omit_trace_statements` changes
    // `generate` output, so the compc options fingerprint must
    // carry it (mxmlc's already does). Cold-cache with traces
    // kept, then flip to the default (stripped): the warm run
    // must miss and equal a clean stripped compile.
    let dir = scratch("omit-trace");
    let cache = dir.join("cache");
    write_helper_trace(&dir);
    // Debug off in both runs: trace stripping is gated on
    // `omit && !debug` (`adapters/asc/generate.rs`), and compc's
    // debug default is on — this isolates the omit flip alone.
    let keep = ["-debug=false", "-omit-trace-statements=false"];
    let strip = ["-debug=false", "-omit-trace-statements=true"];

    let clean_keep = build_with(&dir, "clean-keep", None, &keep);
    let clean_strip = build_with(&dir, "clean-strip", None, &strip);
    assert_ne!(
        clean_keep.payloads, clean_strip.payloads,
        "sensitivity: omit-trace changes the ABC"
    );

    let cold = build_with(&dir, "cold-keep", Some(&cache), &keep);
    assert_eq!(
        cold.payloads, clean_keep.payloads,
        "cold-cached == clean (keep)"
    );

    let cached = build_with(&dir, "warm-strip", Some(&cache), &strip);
    assert_eq!(
        cached.payloads, clean_strip.payloads,
        "omit-trace flip: cached == clean (strip)"
    );
    assert_eq!(
        cached.catalog, clean_strip.catalog,
        "omit-trace flip: catalogs match"
    );

    // And the reverse direction re-warms to the kept-trace entries.
    let back = build_with(&dir, "warm-keep", Some(&cache), &keep);
    assert_eq!(
        back.payloads, clean_keep.payloads,
        "flip back: cached == clean (keep)"
    );
}
