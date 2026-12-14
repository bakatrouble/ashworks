//! Locale-bundle staging derived from SWC catalog identity, not filenames.
//!
//! Java loads every SWC on the `library-path` (`CompilerSwcContext.java:92`)
//! and resolves duplicate catalog files by their `<file mod>` timestamp
//! (`SwcGroup.java:244-248`), then folds `locale/.../*.properties` entries
//! into resource bundles (`CompilerSwcContext.java:586-609`). A filename
//! never enters that decision.

use std::io::Write as _;

use mxmlc_cli::staging::locale;

/// One resource-bundle SWC: catalog `<file>` entry plus matching bytes.
fn write_rb_swc(dir: &std::path::Path, name: &str, key: &str, modtime: i64, text: &str) {
    let file = std::fs::File::create(dir.join(name)).expect("create swc");
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    let catalog = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <features><feature-files /></features>
  <libraries><library path="library.swf" /></libraries>
  <files><file path="{key}" mod="{modtime}" /></files>
</swc>"#
    );
    zip.start_file("catalog.xml", opts).expect("catalog");
    zip.write_all(catalog.as_bytes()).expect("write catalog");
    zip.start_file(key, opts).expect("properties");
    zip.write_all(text.as_bytes()).expect("write properties");
    zip.finish().expect("finish swc");
}

#[test]
fn locale_bundle_winner_comes_from_catalog_modtime_not_filename() {
    let flexlib = std::env::temp_dir().join(format!("staging_locale_rules_{}", std::process::id()));
    let en_us = flexlib.join("locale").join("en_US");
    std::fs::create_dir_all(&en_us).expect("create locale dir");
    let key = "locale/en_US/shared.properties";
    // Both SWCs occupy the locale dir. The one whose *name* contains "air"
    // carries the newer catalog `<file mod>` for the shared bundle key.
    write_rb_swc(&en_us, "airframework_rb.swc", key, 200, "NEWER");
    write_rb_swc(&en_us, "framework_rb.swc", key, 100, "OLDER");

    let mut libpath = flex_compiler_core::SwcLibpath::default();
    let loaded = locale::load_locale_swcs(
        &mut libpath,
        &flexlib.to_string_lossy(),
        &["en_US".to_string()],
    );
    // Every SWC on the library path loads; Java never filters by name
    // (CompilerSwcContext.java:92). A filename-based skip would load 1.
    assert_eq!(loaded, 2, "filename must not decide which bundles load");

    let sources = locale::locale_bundle_sources(&libpath, &["en_US".to_string()]);
    let staged = sources
        .iter()
        .find(|source| source.name == key)
        .expect("shared bundle staged once");
    // SwcGroup.java:245 keeps the file with the greater last-modified time,
    // regardless of which SWC (or name) carried it.
    assert_eq!(staged.inline_text.as_deref(), Some("NEWER"));

    std::fs::remove_dir_all(&flexlib).ok();
}

#[test]
fn locale_bundle_key_is_entry_path_not_swc_filename() {
    let flexlib = std::env::temp_dir().join(format!("staging_locale_keys_{}", std::process::id()));
    let en_us = flexlib.join("locale").join("en_US");
    std::fs::create_dir_all(&en_us).expect("create locale dir");
    // A SWC with an AIR-looking name carries a unique bundle key. Java
    // stages it (CompilerSwcContext.java:586-609) — the key is the .properties
    // entry path, not the SWC file name.
    let key = "locale/en_US/aironly.properties";
    write_rb_swc(&en_us, "tool_air_rb.swc", key, 1, "air-bundle");

    let mut libpath = flex_compiler_core::SwcLibpath::default();
    let loaded = locale::load_locale_swcs(
        &mut libpath,
        &flexlib.to_string_lossy(),
        &["en_US".to_string()],
    );
    assert_eq!(loaded, 1);
    let sources = locale::locale_bundle_sources(&libpath, &["en_US".to_string()]);
    assert!(
        sources.iter().any(|source| source.name == key),
        "bundle key comes from the archived entry, not the SWC filename"
    );
    std::fs::remove_dir_all(&flexlib).ok();
}
