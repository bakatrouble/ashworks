//! Slice-1 parallel SWC loading (FLEX-1) at `jobs = 4`: directory
//! loads leave input-ordered cache state (locations, evictions,
//! catalogs) and first-error reporting — reads may finish in any
//! order, insertion is in input order. (The jobs=1-vs-jobs=4
//! equality asserts were cut by FLEX-261.) No timing assertions
//! (wall clock is reported by the manual runs in
//! `docs/workflow/parallelize.md`, never gated).

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

use flex_swc::{SwcCache, SwcContext};

use super::support::fixture_swf_bytes;

fn catalog(i: usize) -> String {
    format!(
        "<swc><versions><swc version=\"1.2\" /></versions>\
         <components><component className=\"pkg{i}.C{i}\" name=\"C{i}\" \
         uri=\"library://ns.adobe.com/flex/pkg{i}\" /></components>\
         <libraries><library path=\"library.swf\">\
         <script name=\"pkg{i}/C{i}\" mod=\"{}\" signatureChecksum=\"{i}\">\
         <def id=\"pkg{i}.C{i}\" /><dep id=\"shared.Def\" type=\"i\" /></script>\
         <script name=\"shared/S\" mod=\"{i}\"><def id=\"shared.Def\" /></script>\
         </library></libraries>\
         <files><file path=\"docs/common.txt\" mod=\"{i}\" />\
         <file path=\"docs/file{i}.txt\" mod=\"{i}\" /></files></swc>",
        1000 + i
    )
}

fn swc_bytes(i: usize) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        writer
            .start_file(flex_swc::CATALOG_XML, opts)
            .expect("catalog entry");
        writer
            .write_all(catalog(i).as_bytes())
            .expect("catalog bytes");
        writer
            .start_file(flex_swc::LIBRARY_SWF, opts)
            .expect("library entry");
        writer
            .write_all(&fixture_swf_bytes(10, swf::Compression::Zlib))
            .expect("library bytes");
        writer.finish().expect("finish zip");
    }
    buf.into_inner()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_swc_parallel_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// `count` SWCs named so sorted order is `swc00..swcNN`.
fn write_swcs(dir: &Path, count: usize) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for i in 0..count {
        let path = dir.join(format!("swc{i:02}.swc"));
        std::fs::write(&path, swc_bytes(i)).expect("write swc");
        paths.push(path);
    }
    paths
}

/// Order-insensitive catalog projection (never `Debug` of a
/// `HashMap`, whose iteration order is unspecified).
fn catalog_projection(
    cache: &SwcCache,
    loc: &str,
) -> (Vec<String>, Vec<String>, Vec<(String, i64)>) {
    let cached = cache.get(loc).expect("cached swc");
    let mut defs = Vec::new();
    let mut scripts = Vec::new();
    for lib in cached.catalog.libraries.values() {
        for script in &lib.scripts {
            scripts.push(script.name.clone());
            defs.extend(script.defs.iter().cloned());
        }
    }
    defs.sort();
    scripts.sort();
    let mut files: Vec<(String, i64)> = cached
        .catalog
        .files
        .iter()
        .map(|(path, entry)| (path.clone(), entry.modtime))
        .collect();
    files.sort();
    (defs, scripts, files)
}
#[test]
fn load_path_jobs4_locations_in_input_order() {
    let dir = scratch("bulk");
    let paths = write_swcs(&dir, 48);

    let mut parallel = SwcCache::new();
    parallel.max_entries = None;
    parallel.set_jobs(4);
    let locs = parallel.load_path(&dir).expect("parallel load");

    let expected: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(locs, expected, "locations must be in sorted input order");
    assert_eq!(parallel.len(), 48);
    assert_eq!(parallel.evictions(), 0);
    for (i, loc) in locs.iter().enumerate() {
        let (defs, _scripts, _files) = catalog_projection(&parallel, loc);
        assert!(
            defs.contains(&format!("pkg{i}.C{i}")),
            "catalog for {loc} must define pkg{i}.C{i}: {defs:?}"
        );
        assert!(
            defs.contains(&"shared.Def".to_string()),
            "catalog for {loc} must define shared.Def: {defs:?}"
        );
        assert!(
            !parallel.get(loc).expect("entry").archive.entries.is_empty(),
            "archive bytes present for {loc}"
        );
    }
}
#[test]
fn load_path_eviction_is_input_ordered_under_jobs() {
    let dir = scratch("evict");
    write_swcs(&dir, 20);
    let mut parallel = SwcCache::new();
    parallel.max_entries = Some(7);
    parallel.set_jobs(4);
    let locs = parallel.load_path(&dir).expect("parallel load");
    assert_eq!(locs.len(), 20);
    assert_eq!(parallel.evictions(), 13);
    // FIFO on insertion order: the last 7 survive.
    assert!(parallel.contains(&locs[19]));
    assert!(!parallel.contains(&locs[0]));
}
#[test]
fn load_path_reports_first_error_in_input_order() {
    let dir = scratch("corrupt");
    write_swcs(&dir, 8);
    std::fs::write(dir.join("swc03.swc"), b"not a zip at all").expect("corrupt swc");

    let mut parallel = SwcCache::new();
    parallel.set_jobs(4);
    let err = parallel.load_path(&dir).expect_err("parallel must fail");
    assert!(
        err.to_string().contains("unable to read files"),
        "corrupt zip surfaces as a read failure: {err}"
    );
    assert_eq!(parallel.len(), 3, "parallel keeps pre-error insertions");
    for i in 0..3 {
        let loc = dir.join(format!("swc{i:02}.swc"));
        let loc = loc.to_string_lossy().into_owned();
        assert!(parallel.contains(&loc), "missing pre-error entry {loc}");
    }
    assert!(!parallel.contains(&dir.join("swc04.swc").to_string_lossy()));
}
#[test]
fn load_recursive_jobs4_sorted_locations() {
    let dir = scratch("recursive");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).expect("subdir");
    write_swcs(&dir, 6);
    write_swcs(&sub, 6);
    let mut parallel = SwcCache::new();
    parallel.set_jobs(4);
    let locs = parallel.load_recursive(&dir).expect("parallel load");
    assert_eq!(locs.len(), 12);
    let mut sorted = locs.clone();
    sorted.sort();
    assert_eq!(locs, sorted, "recursive locations are sorted");
}

/// Slice-3a bulk loader at jobs=4: per-path results continue past
/// a corrupt entry, hits/duplicates stay `Ok`, and insertion
/// (eviction, survivors) is input-ordered.
#[test]
fn load_many_jobs4_continues_past_corrupt() {
    let dir = scratch("many");
    write_swcs(&dir, 10);
    std::fs::write(dir.join("swc05.swc"), b"not a zip at all").expect("corrupt swc");
    let generated = dir.join("gen-generated.swc");
    std::fs::write(&generated, swc_bytes(99)).expect("generated swc");
    let loc = |name: &str| dir.join(name).to_string_lossy().into_owned();
    // Deliberately unsorted, with the corrupt entry mid-list, an
    // explicitly-listed `*-generated.swc`, and a duplicate.
    let names = [
        "swc09.swc",
        "swc00.swc",
        "swc05.swc",
        "swc03.swc",
        "gen-generated.swc",
        "swc03.swc",
        "swc01.swc",
    ];
    let paths: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();

    let run = |jobs: usize| {
        let mut cache = SwcCache::new();
        cache.max_entries = Some(4);
        cache.set_jobs(jobs);
        let results: Vec<String> = cache
            .load_many(&paths)
            .iter()
            .map(|r| match r {
                Ok(loc) => format!("Ok({loc})"),
                Err(e) => format!("Err({e})"),
            })
            .collect();
        let unique: std::collections::BTreeSet<&str> = names.iter().copied().collect();
        let survivors: Vec<String> = unique
            .into_iter()
            .filter(|name| cache.contains(&loc(name)))
            .map(|name| format!("{name}:{:?}", catalog_projection(&cache, &loc(name))))
            .collect();
        (results, cache.evictions(), cache.len(), survivors)
    };

    let (results, evictions, len, survivors) = run(4);
    assert_eq!(results.len(), 7);
    assert!(
        results[2].starts_with("Err("),
        "corrupt entry must be per-path Err: {results:?}"
    );
    assert!(results[3].starts_with("Ok("), "load continues past corrupt");
    assert_eq!(results[3], results[5], "duplicate is a hit Ok");
    assert!(
        results[4].contains("gen-generated.swc"),
        "explicit generated path loads"
    );
    // Distinct successful insertions in input order: 09, 00, 03,
    // gen, 01 (duplicate 03 overwrites) -> one FIFO eviction at
    // cap 4, oldest (swc09) gone.
    assert_eq!(evictions, 1);
    assert_eq!(len, 4);
    assert!(
        survivors.iter().any(|s| s.starts_with("swc01.swc:")),
        "{survivors:?}"
    );
    assert!(
        !survivors.iter().any(|s| s.starts_with("swc09.swc:")),
        "oldest evicted: {survivors:?}"
    );
}

#[test]
fn jobs_zero_normalizes_to_serial_and_context_is_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<SwcContext>();
    assert_send_sync::<SwcCache>();
    assert_send_sync::<flex_swc::SwcGroup>();
    let mut cache = SwcCache::new();
    assert_eq!(cache.jobs(), 1);
    cache.set_jobs(0);
    assert_eq!(cache.jobs(), 1);
    cache.set_jobs(8);
    assert_eq!(cache.jobs(), 8);
}
