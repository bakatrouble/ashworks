//! Slice-1 parallel SWC loading (FLEX-1): directory loads under
//! `jobs = 1` (serial baseline) and `jobs = 4` must leave identical
//! cache state (locations, evictions, catalogs), identical merged
//! [`flex_swc::SwcContext`] projections, and identical first-error
//! reporting — reads may finish in any order, insertion is in
//! input order. No timing assertions (wall clock is reported by
//! the manual runs in `docs/workflow/parallelize.md`, never gated).

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use std::time::Instant;

use flex_swc::{Linkage, SwcCache, SwcContext};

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

fn context_projection(cache: &SwcCache, locs: &[String]) -> String {
    let assignments: Vec<(String, Linkage)> = locs
        .iter()
        .enumerate()
        .map(|(i, loc)| {
            let linkage = if i % 5 == 0 {
                Linkage::External
            } else if i % 3 == 0 {
                Linkage::Include
            } else {
                Linkage::Library
            };
            (loc.clone(), linkage)
        })
        .collect();
    let ctx = SwcContext::build(cache, &assignments);
    let mut externs: Vec<&String> = ctx.externs().iter().collect();
    externs.sort();
    let mut includes: Vec<&String> = ctx.includes().iter().collect();
    includes.sort();
    let mut mappings: Vec<((String, String), String)> = ctx
        .name_mappings()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    mappings.sort();
    let mut files: Vec<(String, String, i64)> = ctx
        .files()
        .iter()
        .map(|(path, f)| (path.clone(), f.swc_location.clone(), f.modtime))
        .collect();
    files.sort();
    let shared = ctx.lookup_def("shared:Def").expect("shared def");
    format!(
        "loaded={} defs={} externs={externs:?} includes={includes:?} \
         mappings={mappings:?} files={files:?} conflicts={} \
         shared_winner={} shared_mod={}",
        ctx.loaded(),
        ctx.def_count(),
        ctx.mapping_conflicts().len(),
        shared.swc_location,
        shared.modtime,
    )
}

#[test]
fn load_path_jobs1_and_jobs4_are_identical() {
    let dir = scratch("bulk");
    let paths = write_swcs(&dir, 48);

    let mut serial = SwcCache::new();
    serial.max_entries = None;
    let t0 = Instant::now();
    let locs1 = serial.load_path(&dir).expect("serial load");
    let serial_elapsed = t0.elapsed();

    let mut parallel = SwcCache::new();
    parallel.max_entries = None;
    parallel.set_jobs(4);
    let t0 = Instant::now();
    let locs4 = parallel.load_path(&dir).expect("parallel load");
    let parallel_elapsed = t0.elapsed();
    eprintln!(
        "parallel_load timing: 48 synthetic SWCs jobs=1 {serial_elapsed:?} jobs=4 {parallel_elapsed:?}"
    );

    assert_eq!(locs1, locs4, "returned locations differ");
    let expected: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(locs1, expected, "locations must be in sorted input order");
    assert_eq!(serial.len(), 48);
    assert_eq!(serial.evictions(), parallel.evictions());
    for loc in &locs1 {
        assert_eq!(
            catalog_projection(&serial, loc),
            catalog_projection(&parallel, loc),
            "catalog projection differs for {loc}"
        );
        assert_eq!(
            serial.get(loc).expect("serial entry").archive.entries,
            parallel.get(loc).expect("parallel entry").archive.entries,
            "archive bytes differ for {loc}"
        );
    }
    assert_eq!(
        context_projection(&serial, &locs1),
        context_projection(&parallel, &locs4),
        "merged SwcContext projections differ"
    );
}

#[test]
fn load_path_eviction_is_input_ordered_under_jobs() {
    let dir = scratch("evict");
    write_swcs(&dir, 20);
    let mut serial = SwcCache::new();
    serial.max_entries = Some(7);
    let locs1 = serial.load_path(&dir).expect("serial load");
    let mut parallel = SwcCache::new();
    parallel.max_entries = Some(7);
    parallel.set_jobs(4);
    let locs4 = parallel.load_path(&dir).expect("parallel load");
    assert_eq!(locs1, locs4);
    assert_eq!(serial.evictions(), 13);
    assert_eq!(serial.evictions(), parallel.evictions());
    for loc in &locs1 {
        assert_eq!(
            serial.contains(loc),
            parallel.contains(loc),
            "eviction survivor differs for {loc}"
        );
    }
    // FIFO on insertion order: the last 7 survive.
    assert!(serial.contains(&locs1[19]));
    assert!(!serial.contains(&locs1[0]));
}

#[test]
fn load_path_reports_first_error_in_input_order() {
    let dir = scratch("corrupt");
    write_swcs(&dir, 8);
    std::fs::write(dir.join("swc03.swc"), b"not a zip at all").expect("corrupt swc");

    let mut serial = SwcCache::new();
    let err1 = serial.load_path(&dir).expect_err("serial must fail");
    let mut parallel = SwcCache::new();
    parallel.set_jobs(4);
    let err4 = parallel.load_path(&dir).expect_err("parallel must fail");

    assert_eq!(err1.to_string(), err4.to_string());
    assert_eq!(serial.len(), 3, "serial keeps pre-error insertions");
    assert_eq!(parallel.len(), 3, "parallel keeps pre-error insertions");
    for i in 0..3 {
        let loc = dir.join(format!("swc{i:02}.swc"));
        let loc = loc.to_string_lossy().into_owned();
        assert!(parallel.contains(&loc), "missing pre-error entry {loc}");
    }
    assert!(!parallel.contains(&dir.join("swc04.swc").to_string_lossy()));
}

#[test]
fn load_recursive_jobs4_matches_jobs1() {
    let dir = scratch("recursive");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).expect("subdir");
    write_swcs(&dir, 6);
    write_swcs(&sub, 6);
    let mut serial = SwcCache::new();
    let locs1 = serial.load_recursive(&dir).expect("serial load");
    let mut parallel = SwcCache::new();
    parallel.set_jobs(4);
    let locs4 = parallel.load_recursive(&dir).expect("parallel load");
    assert_eq!(locs1, locs4);
    assert_eq!(locs1.len(), 12);
    let mut sorted = locs1.clone();
    sorted.sort();
    assert_eq!(locs1, sorted, "recursive locations are sorted");
}

/// Slice-3a bulk loader: per-path results continue past a corrupt
/// entry, hits/duplicates stay `Ok`, and insertion (eviction,
/// survivors) is input-ordered identically at `jobs=1` vs `4`.
#[test]
fn load_many_jobs1_and_jobs4_are_identical() {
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

    let serial = run(1);
    let parallel = run(4);
    assert_eq!(serial, parallel, "load_many jobs=1 vs jobs=4 differ");
    let (results, evictions, len, survivors) = &serial;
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
    assert_eq!(*evictions, 1);
    assert_eq!(*len, 4);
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
