//! Synthetic-package blend-mode tests: a folder package whose
//! main timeline places a `DOMSymbolInstance` with an authored
//! `blendMode`, parsed by `flex-xfl` and lowered by `flex-media`.
//! Values with a SWF byte (`BlendMode.java:26-45`) emit a
//! PlaceObject3 carrying that byte; values without one gate the
//! document (no tags).

const RECT_SHAPE: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;

fn synth_package(
    mode: &str,
) -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
) {
    let dir = std::env::temp_dir()
        .join(format!(
            "flex-media-blend-pkg-{}-{mode}",
            std::process::id()
        ))
        .join("BlendPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <symbols><Include href="LIBRARY/Inner.xml"/></symbols>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMSymbolInstance libraryItemName="Inner" name="inst" blendMode="{mode}"/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    let inner_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Inner">
  <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements>{RECT_SHAPE}</elements></DOMFrame></frames></DOMLayer></layers></timeline>
 </DOMSymbolItem>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Inner.xml"), inner_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

fn blended_places<'a>(tags: &'a [swf::Tag<'a>]) -> Vec<&'a swf::PlaceObject<'a>> {
    tags.iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(place) => Some(place.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn package_blend_modes_emit_placeobject3_bytes() {
    // multiply/erase/hardlight previously gated the whole
    // document; their SWF bytes are 3/12/14 (`BlendMode.java:26-45`).
    for (mode, want, byte) in [
        ("multiply", swf::BlendMode::Multiply, 3u8),
        ("erase", swf::BlendMode::Erase, 12u8),
        ("hardlight", swf::BlendMode::HardLight, 14u8),
    ] {
        let (dir, package, doc, symbols) = synth_package(mode);
        // flex-xfl preserves the authored attr on the instance.
        let instance = &doc.timelines[0].layers[0].frames[0].elements[0];
        assert_eq!(
            instance.raw_attrs.get("blendMode").map(String::as_str),
            Some(mode),
            "{mode} parsed"
        );
        let tags = flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package)
            .unwrap_or_else(|| panic!("{mode} lowers"));
        let places = blended_places(&tags);
        assert_eq!(places.len(), 1, "{mode}");
        assert_eq!(places[0].version, 3, "{mode}");
        assert_eq!(places[0].blend_mode, Some(want), "{mode}");
        assert_eq!(places[0].blend_mode.map(|b| b as u8), Some(byte), "{mode}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// 2x2 RGBA PNG (same bytes as the xfl_bitmap/xfl_timeline_pkg fixtures).
const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];

#[test]
fn package_bitmap_blend_emits_placeobject3() {
    // DOMBitmapInstance with authored blendMode: the bitmap
    // placement shares the sprite PlaceObject route (PO3 byte 3
    // for multiply) instead of gating the document.
    let dir = std::env::temp_dir()
        .join(format!(
            "flex-media-blend-pkg-{}-bitmap",
            std::process::id()
        ))
        .join("BitmapBlendPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
 <DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
  <media><DOMBitmapItem name="pic.png" href="pic.png" originalCompressionType="lossless" quality="50"/></media>
  <timelines><DOMTimeline name="Main Timeline"><layers>
   <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1"><elements>
    <DOMBitmapInstance libraryItemName="pic.png" blendMode="multiply"/>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("pic.png"), PNG_2X2).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package)
        .expect("bitmap blend lowers");
    let places = blended_places(&tags);
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].blend_mode, Some(swf::BlendMode::Multiply));
    assert_eq!(places[0].blend_mode.map(|b| b as u8), Some(3u8));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn package_blend_without_swf_byte_gates() {
    // PixelBender-only FXG 2.0 mode: no PlaceObject3 byte.
    let (dir, package, doc, symbols) = synth_package("colordodge");
    assert!(
        flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package).is_none(),
        "colordodge gates the document"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
