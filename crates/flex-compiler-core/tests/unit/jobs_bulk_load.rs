//! Slice-3a locale bulk load (FLEX-1): `SwcLibpath::load_many`
//! under `jobs=1` vs `jobs=4` must leave identical locations
//! (deduped, input order), counts (hits count, corrupt skipped),
//! first-wins def owners, and symbol seeds.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flex_compiler_core::{SwcLibpath, SymbolTable};

fn catalog(def: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <libraries><library path="library.swf">
    <script name="rb/{def}" mod="1" signatureChecksum="2">
      <def id="rb:{def}" /><def id="rb:Shared" />
    </script>
  </library></libraries>
</swc>"#
    )
}

fn write_swc(dir: &Path, name: &str, def: &str) -> PathBuf {
    let path = dir.join(name);
    let file = std::fs::File::create(&path).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).expect("catalog");
    zip.write_all(catalog(def).as_bytes())
        .expect("catalog bytes");
    zip.finish().expect("finish");
    path
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex_core_jobs_bulk_{}_{tag}_{}",
        std::process::id(),
        tag
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn project(
    libpath: &SwcLibpath,
    symbols: &SymbolTable,
) -> (usize, Vec<String>, Option<String>, HashMap<String, String>) {
    (
        libpath.swc_count(),
        libpath.locations().to_vec(),
        libpath
            .lookup_def("rb:Shared")
            .map(|owner| owner.swc_location.clone()),
        symbols.definitions.clone(),
    )
}

#[test]
fn load_many_jobs1_vs_jobs4_identical() {
    let dir = scratch("many");
    let a = write_swc(&dir, "a_rb.swc", "A");
    let corrupt = dir.join("bad_rb.swc");
    std::fs::write(&corrupt, b"not a zip at all").expect("corrupt swc");
    let gen_swc = write_swc(&dir, "gen-generated.swc", "Gen");
    let upper = write_swc(&dir, "upper.SWC", "Upper");
    let z = write_swc(&dir, "z_rb.swc", "Z");
    // A plain directory segment loads through the serial scan path.
    let plain = dir.join("plain");
    std::fs::create_dir_all(&plain).expect("plain dir");
    let inner = write_swc(&plain, "inner_rb.swc", "Inner");

    // Sorted-file order with the corrupt entry second, a duplicate
    // of `a`, and the plain dir last.
    let paths: Vec<PathBuf> = vec![
        a.clone(),
        corrupt,
        gen_swc.clone(),
        upper.clone(),
        z.clone(),
        a.clone(),
        plain.clone(),
    ];

    let run = |jobs: usize| {
        let mut libpath = SwcLibpath::default().with_jobs(jobs);
        let count = libpath.load_many(&paths);
        let mut symbols = SymbolTable::default();
        libpath.seed_symbols(&mut symbols);
        let (swc_count, locations, owner, defs) = project(&libpath, &symbols);
        (count, swc_count, locations, owner, defs)
    };

    let serial = run(1);
    let parallel = run(4);
    assert_eq!(serial, parallel, "load_many jobs=1 vs jobs=4 differ");

    let (count, swc_count, locations, owner, _defs) = &serial;
    // a, gen, upper, z, duplicate-a (hit), plain-dir inner = 6;
    // the corrupt entry is skipped without stopping later loads.
    assert_eq!(*count, 6, "hits count, corrupt skipped");
    assert_eq!(*swc_count, 5, "duplicate location deduped");
    let loc = |p: &Path| p.to_string_lossy().into_owned();
    assert_eq!(
        *locations,
        vec![loc(&a), loc(&gen_swc), loc(&upper), loc(&z), loc(&inner)],
        "locations deduped in input order"
    );
    // First-SWC-wins for the contended def follows input order.
    assert_eq!(owner.as_deref(), Some(loc(&a).as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}
