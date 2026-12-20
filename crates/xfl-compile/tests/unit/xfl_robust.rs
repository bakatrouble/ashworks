//! Malformed-package robustness matrix (Slice A): mutated
//! folder packages through parse + `lower_document_with_package`
//! variants must end in a clean outcome class — lowered, gated
//! `None`, or clean `Err` — never panic/hang. Pinned sane
//! behaviors: stage size defaults (V1), unknown compression /
//! invalid quality degrade to lossless (V2), duplicate item
//! names resolve first-wins (V3), ghost bitmap reference gates
//! on resolver miss (V4), over-cap nesting is a parse `Err`
//! (V5), empty script content is scriptless (V6a), malformed
//! symbol XML surfaces as `Xml` error (V6b, flex-xfl), and a
//! whitespace-only script still counts as scripted (V6c).

const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];
const RECT: &str = r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;
const WIDGET: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>{script}</DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;

fn pkg(
    tag: &str,
    media: &str,
    elements: &str,
    widget_script: &str,
    dims: bool,
) -> std::path::PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-robust-{}", std::process::id()))
        .join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    for f in ["pic.png", "dup1.png", "dup2.png"] {
        std::fs::write(dir.join(f), PNG_2X2).unwrap();
    }
    let stage = if dims {
        r#" width="550" height="400""#
    } else {
        ""
    };
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008"{stage}>
 <media>{media}</media>
 <symbols><Include href="LIBRARY/Widget.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements>{elements}</elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc).unwrap();
    std::fs::write(
        dir.join("LIBRARY/Widget.xml"),
        WIDGET.replace("{script}", widget_script),
    )
    .unwrap();
    dir
}

fn bmp(r: &str) -> String {
    format!(r#"<DOMBitmapInstance libraryItemName="{r}"/>"#)
}

fn open_parse(dir: &std::path::Path) -> (flex_xfl::XflPackage, flex_xfl::DomDocument) {
    let package = flex_xfl::XflPackage::open(dir).unwrap();
    let doc = package.parse_document().unwrap();
    (package, doc)
}

fn tag_kinds(tags: &[swf::Tag<'_>]) -> (usize, usize) {
    (
        tags.iter()
            .filter(|t| matches!(t, swf::Tag::DefineBitsJpeg3(_)))
            .count(),
        tags.iter()
            .filter(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
            .count(),
    )
}

#[test]
fn matrix_v1_missing_stage_dims_defaults_and_lowers() {
    let dir = pkg(
        "v1.xfl",
        r#"<DOMBitmapItem name="pic.png" href="pic.png" originalCompressionType="lossless" quality="50"/>"#,
        &bmp("pic.png"),
        "",
        false,
    );
    let (package, doc) = open_parse(&dir);
    assert_eq!(doc.stage.width, 550.0);
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert_eq!(tag_kinds(&tags), (0, 1));
}

#[test]
fn matrix_v2_unknown_compression_and_bad_quality_degrade_lossless() {
    let dir = pkg(
        "v2.xfl",
        r#"<DOMBitmapItem name="pic.png" href="pic.png" compressionType="webp2000" quality="banana"/>"#,
        &bmp("pic.png"),
        "",
        true,
    );
    let (package, doc) = open_parse(&dir);
    assert_eq!(doc.media[0].compression_type.as_deref(), Some("webp2000"));
    assert_eq!(doc.media[0].quality, None);
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert_eq!(tag_kinds(&tags), (0, 1), "unknown compression -> lossless");
}

#[test]
fn matrix_v3_duplicate_item_names_first_wins() {
    let dir = pkg(
        "v3.xfl",
        r#"<DOMBitmapItem name="dup.png" href="dup1.png" originalCompressionType="lossless" quality="50"/><DOMBitmapItem name="dup.png" href="dup2.png" compressionType="jpeg" quality="50"/>"#,
        &bmp("dup.png"),
        "",
        true,
    );
    let (package, doc) = open_parse(&dir);
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert_eq!(
        tag_kinds(&tags),
        (0, 1),
        "first registration (lossless/dup1) wins"
    );
}

#[test]
fn matrix_v4_ghost_bitmap_reference_gates() {
    let dir = pkg("v4.xfl", "", &bmp("ghost.png"), "", true);
    let (package, doc) = open_parse(&dir);
    assert!(flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none());
    let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let seen = calls.clone();
    let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(move |_| {
        seen.set(seen.get() + 1);
        Some(vec![1])
    });
    assert!(
        flex_xfl_compile::lower_document_with_package_and_generator(&doc, &[], &package, generator)
            .is_none()
    );
    assert_eq!(calls.get(), 0, "scriptless document never invokes");
}

#[test]
fn matrix_v5_over_cap_group_nesting_is_clean_parse_err() {
    let mut deep = String::new();
    for _ in 0..140 {
        deep.push_str("<DOMGroup><members>");
    }
    deep.push_str(RECT);
    for _ in 0..140 {
        deep.push_str("</members></DOMGroup>");
    }
    let dir = pkg("v5.xfl", "", &deep, "", true);
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let err = package
        .parse_document()
        .expect_err("over-cap nesting must error");
    assert!(err.to_string().contains("element nesting"), "{err}");
}

#[test]
fn matrix_v6_symbol_script_content_variants() {
    // V6a: empty Actionscript -> scriptless -> symbol lowers.
    let dir = pkg(
        "v6a.xfl",
        "",
        r#"<DOMSymbolInstance libraryItemName="Widget"/>"#,
        "<Actionscript/>",
        true,
    );
    let (package, doc) = open_parse(&dir);
    let symbols = package.resolve_symbols(&doc).unwrap();
    assert!(flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package).is_some());

    // V6c: whitespace-only script still counts as scripted:
    // gates without a generator, invokes once with one.
    let dir = pkg(
        "v6c.xfl",
        "",
        r#"<DOMSymbolInstance libraryItemName="Widget"/>"#,
        "<Actionscript><script>   </script></Actionscript>",
        true,
    );
    let (package, doc) = open_parse(&dir);
    let symbols = package.resolve_symbols(&doc).unwrap();
    assert!(flex_xfl_compile::lower_document_with_package(&doc, &symbols, &package).is_none());
    let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let seen = calls.clone();
    let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(move |_| {
        seen.set(seen.get() + 1);
        Some(vec![1])
    });
    let lowered = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc, &symbols, &package, generator,
    )
    .expect("lowered");
    assert_eq!(calls.get(), 1);
    assert_eq!(lowered.1.len(), 1, "one symbol class recorded");
}
