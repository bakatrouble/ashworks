//! Catalog `mod` stamps: the reproducible epoch
//! (`SOURCE_DATE_EPOCH` or `0`) for on-disk scripts, extra files and
//! the generated root class — origin mtimes / generation
//! instants (`LocalFile.java:129-132`, `TextFile.java:30-33`) are
//! checkout/run artifacts, so identical inputs would not stay
//! byte-identical.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::config::Config;
use ash_compiler::compc::library;
use ash_compiler::compc::roots::{RootSource, Roots};
use ash_swc::write::dostime::repro_epoch_millis;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-catalog-mod-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("com/dir")).unwrap();
    dir
}

fn set_mtime(path: &Path, secs: u64) {
    let time = UNIX_EPOCH + Duration::from_secs(secs);
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
}

/// The `mod="…"` value following `marker` in `catalog`.
fn mod_after(catalog: &str, marker: &str) -> i64 {
    let at = catalog
        .find(marker)
        .unwrap_or_else(|| panic!("{marker:?} not in catalog"));
    let rest = &catalog[at + marker.len()..];
    let end = rest.find('"').unwrap();
    rest[..end].parse().unwrap()
}

#[test]
fn catalog_mod_stamps_disk_and_generated_sources() {
    let dir = scratch("main");
    let helper = dir.join("com/dir/Helper.as");
    std::fs::write(&helper, "package com.dir { public class Helper {} }\n").unwrap();
    set_mtime(&helper, 1_700_000_000);
    let greeting = dir.join("greeting.txt");
    std::fs::write(&greeting, "hi\n").unwrap();
    set_mtime(&greeting, 1_600_000_000);

    let out = dir.join("out");
    let args = CompcInvocation {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        include_files: vec![format!("GREETING,{}", greeting.display())],
        ..CompcInvocation::default()
    };
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug: true,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: false,
        benchmark: false,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: helper.clone(),
            qname: "com.dir:Helper".to_string(),
            source_name: "com/dir/Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();

    let catalog = std::fs::read_to_string(out.join("catalog.xml")).unwrap();
    // Every stamp is the reproducible epoch, whatever the origin
    // mtimes (set above to 1.7e9/1.6e9 secs) or the wall clock.
    let epoch = repro_epoch_millis();
    assert_eq!(
        mod_after(&catalog, "name=\"com/dir/Helper\" mod=\""),
        epoch,
        "on-disk script mod"
    );
    assert_eq!(
        mod_after(&catalog, "path=\"GREETING\" mod=\""),
        epoch,
        "extra file mod"
    );
    assert_eq!(
        mod_after(&catalog, "_flash_display_Sprite\" mod=\""),
        epoch,
        "generated root mod"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
