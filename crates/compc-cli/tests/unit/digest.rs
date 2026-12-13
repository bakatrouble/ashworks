//! `CompcPreLink` root digest fixtures: retained reference SWC
//! catalogs (AS-window probe + libfont probe) reduced to
//! name/checksum/defs/deps lines. Both digests must reproduce
//! bit-exact from the closure rule over these catalogs.

use compc_cli::library::digest;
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
