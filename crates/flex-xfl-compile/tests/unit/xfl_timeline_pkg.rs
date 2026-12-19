//! Synthetic-package timeline seam tests (Slice A): a real
//! folder package (DOMDocument.xml + LIBRARY symbol) through
//! `lower_document_with_package_and_generator` — document and
//! symbol invoked exactly once each, nested instance slots
//! flattened/deduped, symbol decline gates cleanly.

use flex_xfl_compile::{TimelineGenerator, TimelineIdentity};
use std::{cell::RefCell, rc::Rc};

type Calls = Rc<RefCell<Vec<(String, Vec<(u32, String)>, Vec<(String, String)>)>>>;

const RECT_SHAPE: &str = r##"<DOMShape name="{name}"><fills><FillStyle index="1"><SolidColor color="#FF0000"/></FillStyle></fills><edges><Edge fillStyle0="1" edges="!0 0|100 0|100 100|0 100!0 0"/></edges></DOMShape>"##;

fn synth_package() -> (
    std::path::PathBuf,
    flex_xfl::XflPackage,
    flex_xfl::DomDocument,
    Vec<flex_xfl::SymbolItem>,
) {
    let dir = std::env::temp_dir()
        .join(format!("flex-media-doc-timeline-{}", std::process::id()))
        .join("SynthPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    let rect = |name: &str| RECT_SHAPE.replace("{name}", name);
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <symbols><Include href="LIBRARY/Widget.xml"/></symbols>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Main"><frames><DOMFrame index="0" duration="1">
   <elements>
    <DOMSymbolInstance libraryItemName="Widget" name="hero"/>
    <DOMGroup><members>{inner}</members></DOMGroup>
   </elements>
   <Actionscript><script><![CDATA[stop();]]></script></Actionscript>
  </DOMFrame></frames></DOMLayer>
  <DOMLayer name="Fold" layerType="folder"><layers>
   <DOMLayer name="Sub"><frames><DOMFrame index="0" duration="1"><elements>{dup}</elements></DOMFrame></frames></DOMLayer>
  </layers></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#,
        inner = rect("inner"),
        dup = rect("hero"),
    );
    let widget_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMSymbolItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Widget">
 <timeline><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements/>
  <Actionscript><script><![CDATA[trace(1);]]></script></Actionscript>
 </DOMFrame></frames></DOMLayer></layers></timeline>
</DOMSymbolItem>"#;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    std::fs::write(dir.join("LIBRARY/Widget.xml"), widget_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let symbols = package.resolve_symbols(&doc).unwrap();
    (dir, package, doc, symbols)
}

fn recording_generator(calls: Calls, decline_symbol: bool) -> TimelineGenerator<'static> {
    Box::new(move |request| {
        let (identity, abc) = match request.identity {
            TimelineIdentity::Symbol(name) => (format!("Symbol:{name}"), Some(b"SYM".to_vec())),
            TimelineIdentity::Document(p) => (format!("Document:{p}"), Some(b"DOC".to_vec())),
        };
        calls.borrow_mut().push((
            identity,
            request
                .frames
                .iter()
                .map(|f| (f.frame_index, f.source.clone()))
                .collect(),
            request
                .instance_slots
                .iter()
                .map(|s| (s.name.clone(), s.type_qname.clone()))
                .collect(),
        ));
        if decline_symbol && matches!(request.identity, TimelineIdentity::Symbol(_)) {
            None
        } else {
            abc
        }
    })
}

#[test]
fn combined_symbol_and_document_each_invoked_once() {
    let (dir, package, doc, symbols) = synth_package();
    assert_eq!(symbols.len(), 1, "Widget resolved from package");
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let (tags, classes) = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &symbols,
        &package,
        recording_generator(calls.clone(), false),
    )
    .expect("lowered");
    assert!(!tags.is_empty());
    let calls = calls.borrow();
    assert_eq!(calls.len(), 2, "document prepares first, then symbol");
    assert_eq!(calls[0].0, "Document:SynthPkg_fla");
    assert_eq!(calls[0].1, vec![(0, "stop();".to_string())]);
    // Nested slots flatten through group+folder in document
    // order, deduped first-wins (folder "hero" dropped).
    assert_eq!(
        calls[0].2,
        vec![
            ("hero".to_string(), "flash.display.MovieClip".to_string()),
            ("inner".to_string(), String::new()),
        ]
    );
    assert_eq!(calls[1].0, "Symbol:Widget");
    assert_eq!(calls[1].1, vec![(0, "trace(1);".to_string())]);
    assert!(calls[1].2.is_empty(), "symbol requests carry no slots");
    assert!(
        classes
            .iter()
            .any(|(n, id, abc)| n == "SynthPkg_fla.MainTimeline" && *id == 0 && abc == b"DOC")
    );
    assert!(
        classes
            .iter()
            .any(|(n, id, abc)| n == "Widget" && *id > 0 && abc == b"SYM")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn symbol_decline_gates_without_panic() {
    let (dir, package, doc, symbols) = synth_package();
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let result = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &symbols,
        &package,
        recording_generator(calls.clone(), true),
    );
    assert!(result.is_none(), "declined symbol gates the document");
    let calls = calls.borrow();
    assert_eq!(calls.len(), 2, "document + symbol each invoked once");
    assert_eq!(calls[0].0, "Document:SynthPkg_fla");
    assert_eq!(calls[1].0, "Symbol:Widget");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn untyped_bitmap_group_shape_slots_reach_generator() {
    // Writer-side pin of the untyped-slot contract (no paired
    // corpus evidence exists for these kinds — slotcensus):
    // named BitmapInstance/Group/Shape placements reach the
    // generator with empty type_qname, document order,
    // first-wins dedup; the payload variant accepts untyped
    // slots (empty = untyped) and the document class records.
    const PNG_2X2: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6,
        0, 0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 12, 129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78,
        68, 174, 66, 96, 130,
    ];
    let dir = std::env::temp_dir()
        .join(format!("flex-media-doc-timeline-{}", std::process::id()))
        .join("SlotPkg.xfl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pic.png"), PNG_2X2).unwrap();
    let group_shape = RECT_SHAPE.replace(r#"name="{name}""#, "");
    let layer = |name: &str, inner: &str| {
        format!(
            r#"<DOMLayer name="{name}"><frames><DOMFrame index="0" duration="1"><elements>{inner}</elements></DOMFrame></frames></DOMLayer>"#
        )
    };
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media><DOMBitmapItem name="pic.png" href="pic.png" originalCompressionType="lossless" quality="50"/></media>
 <timelines><DOMTimeline name="Main Timeline"><layers>
 {} {} {} {}
 </layers></DOMTimeline></timelines>
</DOMDocument>"#,
        layer(
            "L1",
            r#"<DOMBitmapInstance libraryItemName="pic.png" name="bitmapName"/>"#
        ),
        layer(
            "L2",
            &format!(r#"<DOMGroup name="groupName"><members>{group_shape}</members></DOMGroup>"#)
        ),
        layer("L3", &RECT_SHAPE.replace("{name}", "shapeName")),
        layer("L4", &RECT_SHAPE.replace("{name}", "shapeName")),
    );
    // Script on the first layer's frame (document is scripted).
    let doc_xml = doc_xml.replace(
        "</elements></DOMFrame>",
        "</elements><Actionscript><script><![CDATA[stop();]]></script></Actionscript></DOMFrame>",
    );
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let (tags, classes) = flex_xfl_compile::lower_document_with_package_and_generator(
        &doc,
        &[],
        &package,
        recording_generator(calls.clone(), false),
    )
    .expect("lowered");
    assert!(!tags.is_empty());
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1, "document prepared exactly once");
    assert_eq!(calls[0].0, "Document:SlotPkg_fla");
    assert_eq!(
        calls[0].2,
        vec![
            ("bitmapName".to_string(), String::new()),
            ("groupName".to_string(), String::new()),
            ("shapeName".to_string(), String::new()),
        ]
    );
    assert_eq!(
        classes,
        vec![("SlotPkg_fla.MainTimeline".to_string(), 0, b"DOC".to_vec())]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
