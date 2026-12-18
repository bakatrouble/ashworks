//! SWC archive tests: catalog parse, entry listing, library summary,
//! SWC diff (equal/different), malformed archives, CLI paths, and a
//! real SDK SWC when present.

use std::io::{Cursor, Write as _};

use swf_inspect::swc::{
    LibraryDiff, LibraryDiffKind, diff_swc_bytes, parse_swc_bytes, parse_swc_file,
};
use swf_inspect::swc_json::render_dump_json;
use swf_inspect::swc_render::{render_diff_text, render_dump_text};

use crate::fixture::{Variant, rich_abc, rich_swf, temp_path};

const CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions>
    <swc version="1.2" />
    <flex version="4.16.1" build="20171115" minimumSupportedVersion="3.0.0" />
  </versions>
  <features>
    <feature-script-deps />
    <feature-files />
  </features>
  <components>
    <component className="mx.controls:Button" name="Button" uri="mx/controls/Button" />
  </components>
  <libraries>
    <library path="library.swf">
      <script name="mx/controls/Button" mod="1510700000000" signatureChecksum="42">
        <def id="mx.controls:Button" />
        <dep id="mx.core:UIComponent" type="i" />
      </script>
      <keep-as3-metadata>
        <metadata name="Bindable" />
      </keep-as3-metadata>
      <digests>
        <digest type="SHA-256" signed="false" value="abc123" />
      </digests>
    </library>
  </libraries>
  <files>
    <file path="docs/readme.txt" mod="1510700000000" />
  </files>
</swc>"#;

#[allow(
    clippy::unwrap_used,
    reason = "fixture builder: constructed entries always write"
)]
fn synthetic_swc(catalog: &str, library_swf: &[u8]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("catalog.xml", opts).unwrap();
        writer.write_all(catalog.as_bytes()).unwrap();
        writer.start_file("docs/readme.txt", opts).unwrap();
        writer.write_all(b"readme").unwrap();
        writer.start_file("library.swf", opts).unwrap();
        writer.write_all(library_swf).unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

fn default_swc() -> Vec<u8> {
    synthetic_swc(CATALOG, &rich_swf(&Variant::default()))
}

#[test]
fn catalog_parse_and_entry_listing() {
    let parsed = parse_swc_bytes(&default_swc(), "fixture.swc").unwrap();
    assert_eq!(parsed.file_length, default_swc().len());
    let names: Vec<&str> = parsed.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["catalog.xml", "docs/readme.txt", "library.swf"]);
    let catalog_entry = parsed.entry("catalog.xml").unwrap();
    assert_eq!(catalog_entry.size, CATALOG.len());
    assert!(catalog_entry.compressed_size.is_some());
    assert!(
        catalog_entry.compression.contains("Deflat"),
        "compression method reported: {}",
        catalog_entry.compression
    );
    let catalog = parsed.catalog.as_ref().expect("catalog parses");
    assert_eq!(catalog.versions.lib_version.as_deref(), Some("1.2"));
    assert_eq!(catalog.versions.flex_version.as_deref(), Some("4.16.1"));
    assert_eq!(catalog.versions.flex_build.as_deref(), Some("20171115"));
    assert!(catalog.features.script_deps);
    assert!(catalog.features.files);
}

#[test]
fn catalog_components_libraries_and_files() {
    let parsed = parse_swc_bytes(&default_swc(), "fixture.swc").unwrap();
    let catalog = parsed.catalog.as_ref().expect("catalog parses");
    let component = catalog.components.get("mx.controls:Button").unwrap();
    assert_eq!(component.name.as_deref(), Some("Button"));
    assert_eq!(component.uri.as_deref(), Some("mx/controls/Button"));
    let library = catalog.libraries.get("library.swf").unwrap();
    assert_eq!(library.scripts.len(), 1);
    assert_eq!(
        library.scripts[0].defs,
        vec!["mx.controls:Button".to_owned()]
    );
    assert_eq!(library.scripts[0].signature_checksum, Some(42));
    assert_eq!(library.metadata, vec!["Bindable".to_owned()]);
    assert_eq!(library.digests.len(), 1);
    assert_eq!(library.digests[0].value, "abc123");
    assert!(!library.digests[0].signed);
    assert!(catalog.files.contains_key("docs/readme.txt"));
}

#[test]
fn library_summary_in_dump() {
    let parsed = parse_swc_bytes(&default_swc(), "fixture.swc").unwrap();
    assert_eq!(parsed.libraries.len(), 1);
    let library = &parsed.libraries[0];
    assert_eq!(library.path, "library.swf");
    let swf = library.swf.as_ref().expect("library parses");
    assert_eq!(swf.abc_units().len(), 1);
    assert!(swf.tags.len() > 5);
    let text = render_dump_text(&parsed);
    assert!(text.contains("catalog: ok"), "{text}");
    assert!(text.contains("mx.controls:Button"), "{text}");
    assert!(
        text.contains("digest SHA-256 signed=false value=abc123"),
        "{text}"
    );
    assert!(text.contains("library library.swf:"), "{text}");
    assert!(text.contains("abc0 tag_name=frame1"), "{text}");
    let json = render_dump_json(&parsed);
    assert!(
        json.contains("\"class_name\": \"mx.controls:Button\""),
        "{json}"
    );
    assert!(json.contains("\"compression\": \"Deflated\""), "{json}");
    assert!(json.contains("\"tag_count\""), "{json}");
}

#[test]
fn swc_diff_equal_and_modtime_volatile() {
    let a = default_swc();
    let report = diff_swc_bytes(&a, &a).unwrap();
    assert!(report.equal, "{report:?}");
    assert!(report.catalog_divergence.is_none());
    assert!(report.entry_divergence.is_none());
    assert!(report.libraries.iter().all(LibraryDiff::is_equal));
    // Only script/file mod times differ: volatile, still equal.
    let restamped = CATALOG.replace("1510700000000", "1799999999999");
    let b = synthetic_swc(&restamped, &rich_swf(&Variant::default()));
    let report = diff_swc_bytes(&a, &b).unwrap();
    assert!(report.equal, "mod times canonicalized: {report:?}");
}

#[test]
fn swc_diff_catalog_divergence() {
    let a = default_swc();
    let changed = CATALOG.replace("mx.controls:Button", "mx.controls:CheckBox");
    let b = synthetic_swc(&changed, &rich_swf(&Variant::default()));
    let report = diff_swc_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    let div = report
        .catalog_divergence
        .as_ref()
        .expect("catalog divergence");
    assert!(
        div.contains("components[mx.controls:Button] missing_in_b"),
        "{div}"
    );
    let text = render_diff_text(&report);
    assert!(text.contains("catalog: DIFFERS"), "{text}");
}

#[test]
fn swc_diff_library_divergence() {
    let a = default_swc();
    let variant = Variant {
        abc: rich_abc(&[0x29, 0x00, 0x49]),
        ..Variant::default()
    };
    let b = synthetic_swc(CATALOG, &rich_swf(&variant));
    let report = diff_swc_bytes(&a, &b).unwrap();
    assert!(!report.equal, "{report:?}");
    assert!(report.catalog_divergence.is_none(), "{report:?}");
    assert_eq!(report.libraries.len(), 1);
    match &report.libraries[0].kind {
        LibraryDiffKind::Different(inner) => {
            let unit = &inner.abc_diffs[0];
            assert_eq!(unit.unit, 0);
            let body = unit.first_differing_body.as_ref().expect("body diff");
            assert_eq!(body.index, 0);
            assert_eq!(body.method_a, Some(1));
            assert_eq!(body.name_a.as_deref(), Some("doInit"));
            assert_eq!(body.offset_in_code, Some(2));
            assert_eq!(body.byte_a, Some(0x47));
            assert_eq!(body.byte_b, Some(0x49));
        }
        other => panic!("expected Different, got {other:?}"),
    }
    let text = render_diff_text(&report);
    assert!(text.contains("abc0:body0:method1:doInit"), "{text}");
}

#[test]
fn malformed_archives_error_not_panic() {
    assert!(parse_swc_bytes(b"not a zip archive at all........", "x").is_err());
    assert!(parse_swc_bytes(&[], "x").is_err());
    let good = default_swc();
    let truncated = &good[..40];
    assert!(parse_swc_bytes(truncated, "x").is_err());
    assert!(diff_swc_bytes(b"junkjunkjunkjunkjunkjunk", &good).is_err());
    // Valid ZIP without catalog.xml: entries still list, catalog
    // error recorded, library falls back to *.swf entries.
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        writer
            .start_file("library.swf", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&rich_swf(&Variant::default())).unwrap();
        writer.finish().unwrap();
    }
    let parsed = parse_swc_bytes(&buf.into_inner(), "nocat").unwrap();
    assert!(parsed.catalog.is_none());
    assert!(parsed.catalog_error.is_some());
    assert_eq!(parsed.libraries.len(), 1);
    assert!(parsed.libraries[0].swf.is_some());
}

#[test]
fn real_sdk_swc_if_present() {
    let Some(flex_home) =
        golden_harness::reference_sdk::reference_sdk_home_or_skip("swf-inspect swc_tests")
    else {
        return;
    };
    let path = flex_home.join("frameworks/libs/framework.swc");
    if !path.is_file() {
        golden_harness::reference_sdk::log_reference_skip(
            "swf-inspect swc_tests: framework.swc missing",
        );
        return;
    }
    let parsed = parse_swc_file(&path).unwrap();
    assert!(parsed.entry("catalog.xml").is_some());
    assert!(parsed.entry("library.swf").is_some());
    let catalog = parsed.catalog.as_ref().expect("SDK catalog parses");
    assert_eq!(catalog.versions.flex_version.as_deref(), Some("4.16.1"));
    assert!(!catalog.components.is_empty());
    assert!(!catalog.libraries.is_empty());
    let library = parsed.library("library.swf").expect("framework library");
    let swf = library.swf.as_ref().expect("framework library.swf parses");
    assert!(!swf.abc_units().is_empty());
}

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let owned: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = swf_inspect::cli::run(&owned, &mut out, &mut err);
    (code, out, err)
}

#[test]
fn cli_swc_dump_and_diff_exit_codes() {
    let a_path = temp_path("cli-a.swc");
    let b_path = temp_path("cli-b.swc");
    std::fs::write(&a_path, default_swc()).unwrap();
    let a_s = a_path.to_string_lossy().into_owned();
    let (code, out, err) = run_cli(&["swc", "dump", &a_s]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("catalog: ok"), "{out}");
    assert!(out.contains("compression=Deflated"), "{out}");
    let (code, out, _) = run_cli(&["swc", "dump", &a_s, "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains("\"catalog\""), "{out}");
    // Top-level dump auto-detects SWC by content.
    let (code, out, _) = run_cli(&["dump", &a_s]);
    assert_eq!(code, 0);
    assert!(out.contains("swc:"), "{out}");

    std::fs::write(&b_path, default_swc()).unwrap();
    let b_s = b_path.to_string_lossy().into_owned();
    let (code, out, _) = run_cli(&["swc", "diff", &a_s, &b_s]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("equal: true"), "{out}");
    let (code, _, _) = run_cli(&["diff", &a_s, &b_s]);
    assert_eq!(code, 0, "top-level diff auto-detects SWC pair");

    let _ = std::fs::remove_file(&a_path);
    let _ = std::fs::remove_file(&b_path);
}

#[test]
fn cli_swc_diff_different_and_errors() {
    let a_path = temp_path("cli-a2.swc");
    let b_path = temp_path("cli-b2.swc");
    std::fs::write(&a_path, default_swc()).unwrap();
    let a_s = a_path.to_string_lossy().into_owned();
    let b_s = b_path.to_string_lossy().into_owned();
    // Different library -> exit 1 via both spellings.
    let variant = Variant {
        symbol_id: 9,
        ..Variant::default()
    };
    std::fs::write(&b_path, synthetic_swc(CATALOG, &rich_swf(&variant))).unwrap();
    let (code, out, _) = run_cli(&["swc", "diff", &a_s, &b_s]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("field=symbols"), "{out}");

    // Mixed SWF/SWC pair and malformed archive -> exit 2.
    let swf_path = temp_path("cli-lib.swf");
    std::fs::write(&swf_path, rich_swf(&Variant::default())).unwrap();
    let swf_s = swf_path.to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["diff", &swf_s, &a_s]);
    assert_eq!(code, 2, "mixed pair: {err}");
    let bad_path = temp_path("cli-bad.swc");
    std::fs::write(&bad_path, b"junkjunkjunkjunkjunkjunk").unwrap();
    let bad_s = bad_path.to_string_lossy().into_owned();
    let (code, _, err) = run_cli(&["swc", "dump", &bad_s]);
    assert_eq!(code, 2, "malformed swc: {err}");
    let (code, _, _) = run_cli(&["swc"]);
    assert_eq!(code, 2, "swc without subcommand");
    let (code, out, _) = run_cli(&["swc", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("swc diff"), "{out}");
    let _ = std::fs::remove_file(&a_path);
    let _ = std::fs::remove_file(&b_path);
    let _ = std::fs::remove_file(&swf_path);
    let _ = std::fs::remove_file(&bad_path);
}
