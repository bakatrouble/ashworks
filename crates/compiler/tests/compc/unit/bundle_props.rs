//! Resource-bundle directive validation (`PropertyText.load`):
//! `ClassReference(...)` / `Embed(...)` forms, error shapes,
//! and closure seeds.

use std::path::Path;

use ash_compiler::compc::library::bundle_props;

fn validate(text: &str) -> bundle_props::Directives {
    bundle_props::validate_directives(text, "bundles/en_US/controls.properties", Path::new("."))
}

#[test]
fn class_reference_valid_forms_seed_imports() {
    let d = validate("sample=ClassReference(\"mx.controls.Alert\")\n");
    assert!(d.errors.is_empty(), "{}", d.errors);
    assert_eq!(d.class_refs, vec!["mx.controls.Alert".to_string()]);
    assert_eq!(
        bundle_props::to_def("mx.controls.Alert"),
        "mx.controls:Alert"
    );

    let null = validate("sample=ClassReference(null)\n");
    assert!(null.errors.is_empty(), "{}", null.errors);
    assert!(null.class_refs.is_empty());

    let spaced = validate("sample=ClassReference( \"mx.controls.Button\" )\n");
    assert!(spaced.errors.is_empty(), "{}", spaced.errors);
    assert_eq!(spaced.class_refs, vec!["mx.controls.Button".to_string()]);
}

#[test]
fn class_reference_invalid_forms_error_with_source_line() {
    let single = validate("sample=ClassReference('mx.controls.Alert')\n");
    assert_eq!(
        single.errors,
        "bundles/en_US/controls.properties(1): Error: Invalid ClassReference directive in resource bundle.  It must contain a single String parameter.\n\nsample=ClassReference('mx.controls.Alert')\n\n"
    );
    assert!(single.class_refs.is_empty());

    let bare = validate("sample=ClassReference(mx.controls.Alert)\n");
    assert!(
        bare.errors.contains("Invalid ClassReference"),
        "{}",
        bare.errors
    );

    let empty = validate("sample=ClassReference()\n");
    assert_eq!(
        empty.errors,
        "Error: Index 0 out of bounds for length 0\n\n"
    );
}

#[test]
fn embed_unresolvable_errors_twice_and_missing_source_once() {
    let missing = validate("sample=Embed(\"assets/icon.png\")\n");
    let row = "bundles/en_US/controls.properties(1): Error: Invalid Embed directive in stylesheet - can't resolve source 'Embed(\"assets/icon.png\")'.\n\nsample=Embed(\"assets/icon.png\")\n\n";
    assert_eq!(missing.errors, format!("{row}{row}"));

    let no_source = validate("sample=Embed()\n");
    assert_eq!(
        no_source.errors.matches("Invalid Embed").count(),
        1,
        "{}",
        no_source.errors
    );

    // Resolvable source (relative to the bundle dir) is valid.
    let dir = std::env::temp_dir().join("compc-bundle-props-test");
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::write(dir.join("icon.png"), b"x").expect("asset");
    let ok = bundle_props::validate_directives(
        "sample=Embed(\"icon.png\")\n",
        "bundles/en_US/controls.properties",
        &dir,
    );
    assert!(ok.errors.is_empty(), "{}", ok.errors);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn embed_sources_are_harvested_in_file_order() {
    let dir = std::env::temp_dir().join("compc-bundle-props-embed-test");
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::write(dir.join("icon.png"), b"x").expect("asset");
    std::fs::write(dir.join("other.png"), b"x").expect("asset");
    let d = bundle_props::validate_directives(
        "a=Embed(source=\"icon.png\")\nb=Embed(\"icon.png#frag\")\nc=Embed(source='other.png', mimeType=\"image/png\")\n",
        "bundles/en_US/controls.properties",
        &dir,
    );
    assert!(d.errors.is_empty(), "{}", d.errors);
    assert_eq!(
        d.embeds,
        vec![
            "icon.png".to_string(),
            "icon.png#frag".to_string(),
            "other.png".to_string()
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Resolvable `Embed(...)` assets archive into the SWC at
/// `locale/<locale>/<original>` (`I18nCompiler.java:219-241`
/// archive mode), deduped across directives/fragments.
#[test]
fn resolvable_embed_assets_archive_into_swc() {
    use std::io::Read as _;

    use ash_compiler::compc::args::CompcInvocation;
    use ash_compiler::compc::config::Config;
    use ash_compiler::compc::library;
    use ash_compiler::compc::roots::{RootSource, Roots};

    let dir = std::env::temp_dir().join(format!("compc-bundle-embed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    std::fs::create_dir_all(dir.join("bundles/en_US/assets")).unwrap();
    std::fs::create_dir_all(dir.join("com")).unwrap();
    std::fs::write(
        dir.join("com/Helper.as"),
        "package com { public class Helper {} }\n",
    )
    .unwrap();
    std::fs::write(dir.join("bundles/en_US/assets/icon.png"), b"PNGDATA").unwrap();
    std::fs::write(
        dir.join("bundles/en_US/test.properties"),
        "title=Hello\nicon=Embed(source=\"assets/icon.png\")\nicon2=Embed(\"assets/icon.png\")\nicon3=Embed(source=\"assets/icon.png#frag\")\n",
    )
    .unwrap();
    let out = dir.join("out.swc");
    let cli = vec![
        format!("-output={}", out.display()),
        format!("-source-path={}", dir.join("bundles/en_US").display()),
        "-include-resource-bundles=test".to_string(),
        "-locale=en_US".to_string(),
    ];
    let args = CompcInvocation::parse(&cli).expect("parse");
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: vec!["en_US".to_string()],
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
            path: dir.join("com/Helper.as"),
            qname: "com:Helper".to_string(),
            source_name: "com/Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).expect("build");

    let file = std::fs::File::open(&out).expect("open swc");
    let mut zip = zip::ZipArchive::new(file).expect("zip");
    let mut icon_count = 0;
    let mut icon_bytes = Vec::new();
    let mut catalog = String::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().expect("name").into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read entry");
        if name == "locale/en_US/assets/icon.png" {
            icon_count += 1;
            icon_bytes = bytes.clone();
        }
        if name == "catalog.xml" {
            catalog = String::from_utf8_lossy(&bytes).into_owned();
        }
    }
    assert_eq!(icon_count, 1, "asset archived exactly once");
    assert_eq!(icon_bytes, b"PNGDATA");
    assert_eq!(
        catalog.matches("locale/en_US/assets/icon.png").count(),
        1,
        "{catalog}"
    );
    assert!(
        catalog.contains("locale/en_US/test.properties"),
        "{catalog}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plain_values_and_escapes_are_not_directives() {
    let d = validate("greeting=Hello\\nWorld\ntitle: My App\n");
    assert!(d.errors.is_empty(), "{}", d.errors);
    assert!(d.class_refs.is_empty());
    let entries =
        bundle_props::parse_properties("a=one\nb: two\nc three\n# comment\nd=four\\\n  five\n");
    let values: Vec<&str> = entries.iter().map(|(_, e)| e.value.as_str()).collect();
    assert_eq!(values, vec!["one", "two", "three", "fourfive"]);
}
