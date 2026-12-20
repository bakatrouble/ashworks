//! `CompcPreLink` root digest fixtures: retained reference SWC
//! catalogs (AS-window probe + libfont probe) reduced to
//! name/checksum/defs/deps lines. Both digests must reproduce
//! bit-exact from the closure rule over these catalogs.

use flex_compiler::compc::library::digest;
use flex_swc::CatalogScript;

fn parse_fixture(text: &str) -> Vec<CatalogScript> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut parts = line.split('\t');
            let name = parts.next().unwrap_or_default().to_string();
            let checksum = parts.next().unwrap_or_default().parse::<i64>().ok();
            let def_ids = parts
                .next()
                .unwrap_or_default()
                .split(';')
                .filter(|d| !d.is_empty())
                .map(str::to_string)
                .collect();
            let dep_pairs = parts
                .next()
                .unwrap_or_default()
                .split(',')
                .filter(|d| !d.is_empty())
                .map(|pair| {
                    let (id, kind) = pair.rsplit_once(':').unwrap_or((pair, ""));
                    (id.to_string(), kind.to_string())
                })
                .collect();
            CatalogScript {
                name,
                modtime: 0,
                signature_checksum: checksum,
                defs: def_ids,
                deps: dep_pairs,
            }
        })
        .collect()
}

#[test]
fn aswindow_closure_digest_matches_reference() {
    let catalogs = parse_fixture(include_str!("../fixtures/aswindow-catalog.txt"));
    let digest = digest::closure_digest(&["com.acme:MyMod".to_string()], &catalogs);
    assert_eq!(
        digest,
        "676c4bc95472ddccf785c9b9d8a86efe727d266536db83316398f52fc4952b5a"
    );
}

#[test]
fn libfont_closure_digest_matches_reference() {
    let catalogs = parse_fixture(include_str!("../fixtures/libfont-catalog.txt"));
    let digest = digest::closure_digest(&["Main".to_string()], &catalogs);
    assert_eq!(
        digest,
        "bfd95014315f055ac21d28977b3861acefffa1fb60d6f2872258577f096a8eb8"
    );
}

/// Slice 29: a multi-library SWC loads its scripts in
/// catalog.xml document order (never process-random map
/// order), so `closure_digest`'s first-insert-wins
/// resolution of the cross-library duplicate def is stable:
/// `dup:Same` resolves to BScript (checksum 111, dep
/// `x:DepB` undefined in the catalogs), giving the
/// single-checksum digest of "111".
#[test]
fn multi_library_flexlib_loads_in_document_order_stable_digest() {
    use std::io::Write as _;

    let dir = std::env::temp_dir().join(format!("compc-digest29-{}", std::process::id()));
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).expect("libs dir");
    let catalog_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions><swc version="1.2"/><flex version="4.16.1"/></versions>
  <libraries>
    <library path="b-second.swf">
      <script name="BScript" mod="100" signatureChecksum="111">
        <def id="dup:Same"/><def id="b:Only"/>
        <dep id="x:DepB" type="i"/>
      </script>
      <script name="BExtra" mod="101">
        <def id="b:Extra"/>
      </script>
    </library>
    <library path="a-first.swf">
      <script name="AScript" mod="200" signatureChecksum="222">
        <def id="dup:Same"/><def id="a:Only"/>
        <dep id="x:DepA" type="s"/>
      </script>
      <script name="AExtra" mod="201">
        <def id="a:Extra"/>
      </script>
    </library>
  </libraries>
</swc>
"#;
    let swc_path = libs.join("multi.swc");
    {
        let file = std::fs::File::create(&swc_path).expect("swc file");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("catalog.xml", options)
            .expect("catalog entry");
        zip.write_all(catalog_xml.as_bytes())
            .expect("catalog bytes");
        zip.start_file("b-second.swf", options).expect("b entry");
        zip.write_all(b"fake-b").expect("b bytes");
        zip.start_file("a-first.swf", options).expect("a entry");
        zip.write_all(b"fake-a").expect("a bytes");
        zip.finish().expect("zip finish");
    }

    let flexlib = dir.to_string_lossy().into_owned();
    let catalogs = digest::load_flexlib_catalogs(&flexlib);
    let names: Vec<&str> = catalogs.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        ["BScript", "BExtra", "AScript", "AExtra"],
        "document order across libraries"
    );
    let expected = flex_swc::compute_sha256_hex(b"111");
    for _ in 0..3 {
        let again = digest::load_flexlib_catalogs(&flexlib);
        assert_eq!(
            digest::closure_digest(&["dup:Same".to_string()], &again),
            expected,
            "duplicate resolves to first document script (111) on every load"
        );
    }
    // Untouched neighbors: missing dirs and non-.swc entries.
    assert!(digest::load_flexlib_catalogs("/nonexistent-flexlib-29").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fonts_detector_fires_on_font_embed_only() {
    let font_src = "package { public class M { \
        [Embed(source=\"f.ttf\", fontName=\"F\", mimeType=\"application/x-font-truetype\")] \
        public static var C:Class; } }";
    assert!(digest::fonts_present_in_source(font_src));
    let png_src = "package { public class M { \
        [Embed(source=\"p.png\")] public static var C:Class; } }";
    assert!(!digest::fonts_present_in_source(png_src));
    assert!(!digest::fonts_present_in_source(
        "package { public class M {} }"
    ));
}

#[test]
fn root_selection_follows_java_fonts_rule() {
    let sprite = "_deadbeef_flash_display_Sprite".to_string();
    // `CompcPreLink.java:367-393`: no font assets -> RSL Sprite root.
    assert_eq!(
        digest::select_root_name(sprite.clone(), "cafef00d", false),
        sprite
    );
    // Font assets -> generated FlexModuleFactory root with the same digest.
    assert_eq!(
        digest::select_root_name(sprite, "cafef00d", true),
        "_cafef00d_mx_core_FlexModuleFactory"
    );
}
