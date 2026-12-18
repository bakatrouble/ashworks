//! Whole-tree deep parse: every `*.swf` payload inside the real binary SDK
//! `.../apache-flex-sdk-4.16.1-bin/frameworks/**/*.swc` must decompress and
//! tag-parse via Ruffle `swf` (same full load as
//! `flex_swc::SwcArchive::verify_library_swf`).
//!
//! Run: `cargo test -p flex-swf --test real_library_swfs -- --nocapture`.
//! Root defaults to the shared locator's install path, overridable
//! with `FLEX_SDK_BIN`. Skips (visibly) when the tree is absent so
//! plain `cargo test` stays hermetic.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut e: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|x| x.ok().map(|x| x.path()))
        .collect();
    e.sort();
    for p in e {
        if p.is_dir() {
            collect(&p, out);
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("swc"))
        {
            out.push(p);
        }
    }
}

#[test]
fn deep_parse_real_library_swfs() {
    let root: PathBuf = std::env::var("FLEX_SDK_BIN").map_or_else(
        |_| golden_harness::reference_sdk::reference_sdk_home_lossy().join("frameworks"),
        PathBuf::from,
    );
    if !root.exists() {
        golden_harness::reference_sdk::log_reference_skip("flex-swf real_library_swfs");
        return;
    }
    let mut files = Vec::new();
    collect(&root, &mut files);

    // Stage payloads out of the ZIPs first (keeps borrows simple).
    let mut payloads: Vec<(String, Vec<u8>)> = Vec::new();
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let names: Vec<String> = (0..zip.len())
            .map(|i| zip.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        for name in names {
            if !Path::new(&name)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("swf"))
            {
                continue;
            }
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut zip.by_name(&name).unwrap(), &mut buf).unwrap();
            payloads.push((format!("{}!{name}", f.display()), buf));
        }
    }

    let mut ok = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut tags_total = 0usize;
    for (label, buf) in &payloads {
        let result = (|| -> Result<usize, String> {
            let d = swf::decompress_swf(&buf[..]).map_err(|e| e.to_string())?;
            let movie = swf::parse_swf(&d).map_err(|e| e.to_string())?;
            Ok(movie.tags.len())
        })();
        match result {
            Ok(n) => {
                ok += 1;
                tags_total += n;
            }
            Err(e) => failures.push(format!("{label}: {e}")),
        }
    }
    println!(
        "real-swfs: payloads={} ok={ok} fail={} tags_total={tags_total}",
        payloads.len(),
        failures.len()
    );
    for f in failures.iter().take(20) {
        println!("real-swfs FAIL: {f}");
    }
    assert!(failures.is_empty());
}
