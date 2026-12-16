//! Catalog `mod` stamps (`CatalogWriter.java:191,263`): on-disk scripts
//! and extra files carry their origin mtime (`LocalFile.java:129-132`
//! via `Swc.java:210-212`); the generated root class carries its
//! generation instant (`TextFile.java:30-33`, `CompcPreLink.java:396-401`).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use compc_cli::args::CompcArgs;
use compc_cli::config::Config;
use compc_cli::library;
use compc_cli::roots::{RootSource, Roots};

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

fn now_ms() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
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
    let start_ms = now_ms();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let end_ms = now_ms();

    let catalog = std::fs::read_to_string(out.join("catalog.xml")).unwrap();
    // On-disk script: origin file mtime (`Swc.java:211`).
    assert_eq!(
        mod_after(&catalog, "name=\"com/dir/Helper\" mod=\""),
        1_700_000_000_000
    );
    // Extra file: origin file mtime (`CatalogWriter.java:263`).
    assert_eq!(
        mod_after(&catalog, "path=\"GREETING\" mod=\""),
        1_600_000_000_000
    );
    // Generated root: generation instant (`TextFile.java:32`), never 0.
    let root_mod = mod_after(&catalog, "_flash_display_Sprite\" mod=\"");
    assert_eq!(root_mod.to_string().len(), 13, "root mod: {root_mod}");
    assert!(
        (start_ms..=end_ms).contains(&root_mod),
        "root mod {root_mod} outside [{start_ms}, {end_ms}]"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
