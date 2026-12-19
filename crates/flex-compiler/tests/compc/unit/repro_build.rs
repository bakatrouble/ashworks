//! Double-build determinism (FLEX-8): the same sources staged
//! twice with different file mtimes must produce byte-identical
//! `catalog.xml` and `library.swf`. Covers the catalog `mod`
//! stamps, the library ProductInfo/Metadata stamps, and the
//! DebugFile directory segment in one sweep. (The run/cwd/TZ/jobs
//! dimensions are covered by the audit probes in
//! `docs/workflow/reproducible-builds.md` — an in-process test
//! cannot vary cwd or pid safely.)

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use flex_compiler::compc::args::CompcArgs;
use flex_compiler::compc::config::Config;
use flex_compiler::compc::library;
use flex_compiler::compc::roots::{RootSource, Roots};

fn scratch() -> PathBuf {
    // One fixed cwd-relative staging path, rebuilt in place: the
    // two builds then differ only in file mtimes (the variable
    // under test). Sources under the cwd also exercise the
    // DebugFile relativization (outside it, debug names keep
    // their absolute form by design — see `build_debug_file_name`).
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!(".compc-repro-{}", std::process::id()));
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

fn build(mtime_secs: u64) -> (Vec<u8>, Vec<u8>) {
    let dir = scratch();
    let helper = dir.join("com/dir/Helper.as");
    std::fs::write(
        &helper,
        "package com.dir { import flash.display.Sprite; \
         public class Helper extends Sprite { public function Helper() { trace(1); } } }\n",
    )
    .unwrap();
    set_mtime(&helper, mtime_secs);
    let greeting = dir.join("greeting.txt");
    std::fs::write(&greeting, "hi\n").unwrap();
    set_mtime(&greeting, mtime_secs + 7);

    let out = dir.join("out");
    let args = CompcArgs {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        include_files: vec![format!("GREETING,{}", greeting.display())],
        ..CompcArgs::default()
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
            path: helper,
            qname: "com.dir:Helper".to_string(),
            source_name: "com/dir/Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let catalog = std::fs::read(out.join("catalog.xml")).unwrap();
    let swf = std::fs::read(out.join("library.swf")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (catalog, swf)
}

#[test]
fn double_build_is_byte_identical() {
    let (catalog_a, swf_a) = build(1_600_000_000);
    let (catalog_b, swf_b) = build(1_700_000_000);
    assert_eq!(catalog_a, catalog_b, "catalog.xml diverged");
    assert_eq!(swf_a, swf_b, "library.swf diverged");
}
